//! Focused only when the user opens the input bar.
use super::*;
use std::cell::Cell;
use windows_sys::Win32::Graphics::Gdi::*;
const CLASS_NAME: *const u16 = w!("Ember.Ask");
thread_local! {
 static EDITOR:Cell<HWND>=const{Cell::new(null_mut())};
 static OWNER:Cell<HWND>=const{Cell::new(null_mut())};
 static TRANSLATE:Cell<bool>=const{Cell::new(false)};
 static HINT:std::cell::RefCell<String>=const{std::cell::RefCell::new(String::new())};
 static RATE:std::cell::RefCell<String>=const{std::cell::RefCell::new(String::new())};
}
fn get(h: HWND, id: i32) -> String {
    let mut s = [0; 1025];
    let len = unsafe { GetDlgItemTextW(h, id, s.as_mut_ptr(), 1025) };
    String::from_utf16_lossy(&s[..len as usize]).trim().into()
}
const INPUT: [i32; 4] = [6, 39, 366, 59];
const LANGUAGE: [i32; 4] = [89, 2, 126, 31];
fn paint(h: HWND, c: &ui::Canvas) {
    if TRANSLATE.get() {
        c.text("Translate to", [6, 2, 80, 31], 13, 600, c.fg, DT_LEFT);
        c.field(h, 5, LANGUAGE);
    } else {
        c.icon(0xe8bd, [5, 2, 22, 31], 16, c.accent);
        c.text("Ask Ember", [34, 2, 164, 31], 16, 600, c.fg, DT_LEFT);
    }
    c.field(h, 3, INPUT);
    let hint = HINT.with_borrow(Clone::clone);
    c.text(
        &hint,
        [8, 101, 264, 32],
        12,
        400,
        if hint == HELP || hint == DETECT {
            c.muted
        } else {
            c.accent
        },
        DT_LEFT,
    );
}
const HELP: &str = "Try (3+2)*4 = or 100 USD to EUR =";
const DETECT: &str = "Source language detected automatically.";
fn hint(h: HWND, s: &str) {
    unsafe {
        HINT.replace(s.into());
        InvalidateRect(h, null(), 0);
    }
}
fn mode(h: HWND, translate: bool) {
    TRANSLATE.set(translate);
    unsafe {
        KillTimer(h, 1);
        SetWindowTextW(
            h,
            if translate {
                w!("Translate")
            } else {
                w!("Ask Ember")
            },
        );
        ShowWindow(GetDlgItem(h, 5), if translate { SW_SHOW } else { SW_HIDE });
        SetDlgItemTextW(
            h,
            6,
            if translate {
                w!("Ask  ·  Tab")
            } else {
                w!("Translate  ·  Tab")
            },
        );
        SetDlgItemTextW(
            h,
            1,
            if translate {
                w!("Translate")
            } else {
                w!("Send")
            },
        );
        hint(h, if translate { DETECT } else { HELP });
        SetFocus(GetDlgItem(h, 3));
        ui::repaint(h);
    }
}
fn finish(h: HWND, send: bool) {
    let owner = OWNER.get();
    let input = get(h, 3);
    let lang = if TRANSLATE.get() {
        get(h, 5)
    } else {
        String::new()
    };
    let already_requested = lang.is_empty() && RATE.with_borrow(|q| !q.is_empty() && *q == input);
    if send && (input.is_empty() || TRANSLATE.get() && lang.is_empty()) {
        let missing_lang = TRANSLATE.get() && lang.is_empty();
        hint(
            h,
            if missing_lang {
                "Enter a target language."
            } else {
                "Enter a question or text first."
            },
        );
        unsafe {
            SetFocus(GetDlgItem(h, if missing_lang { 5 } else { 3 }));
        }
        return;
    }
    unsafe {
        DestroyWindow(h);
    }
    update(owner, Action::Activity(hub::Cmd::Switch(hub::Page::Ask)));
    if send && !already_requested {
        extras::submit(owner, input, lang);
        draw(owner, true);
    }
}
pub fn dialog(msg: &MSG) -> bool {
    let h = EDITOR.get();
    if !ui::owns(h, msg) {
        return false;
    }
    if msg.message == WM_KEYDOWN {
        match msg.wParam as u16 {
            VK_TAB => {
                mode(h, !TRANSLATE.get());
                return true;
            }
            VK_ESCAPE => {
                finish(h, false);
                return true;
            }
            VK_RETURN if unsafe { GetKeyState(VK_SHIFT as i32) } >= 0 => {
                match unsafe { GetDlgCtrlID(GetFocus()) } {
                    ui::CLOSE => finish(h, false),
                    6 => mode(h, !TRANSLATE.get()),
                    5 => unsafe {
                        SetFocus(GetDlgItem(h, 3));
                    },
                    _ => finish(h, true),
                }
                return true;
            }
            _ => {}
        }
    }
    false
}
unsafe extern "system" fn messages(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if let Some(result) = ui::handle(h, msg, wp, lp, |c| paint(h, c)) {
        return result;
    }
    match msg {
        WM_TIMER if wp == 1 => unsafe {
            KillTimer(h, 1);
            let q = get(h, 3);
            if !TRANSLATE.get() && q.ends_with('=') {
                if extras::busy() {
                    SetTimer(h, 1, 350, None);
                } else {
                    RATE.replace(q.clone());
                    hint(h, "Checking rate…");
                    extras::submit(OWNER.get(), q, String::new());
                }
            }
        },
        WM_LBUTTONDOWN
            if ui::focus_field(h, lp, 3, INPUT)
                || (TRANSLATE.get() && ui::focus_field(h, lp, 5, LANGUAGE)) => {}
        WM_COMMAND if wp == 1 => finish(h, true),
        WM_COMMAND if wp >> 16 == 0x300 && TRANSLATE.get() => hint(h, DETECT),
        WM_COMMAND if wp == 6 => mode(h, !TRANSLATE.get()),
        WM_COMMAND if wp & 65535 == 3 && wp >> 16 == 0x0300 && !TRANSLATE.get() => {
            let q = get(h, 3);
            unsafe {
                KillTimer(h, 1);
            }
            if q.ends_with('=') && !q.chars().any(|c| c.is_ascii_alphabetic()) {
                let result = services::math(&q).unwrap_or_else(|s| s);
                hint(h, &result);
            } else if q.ends_with('=') {
                unsafe {
                    SetTimer(h, 1, 400, None);
                }
            } else {
                hint(h, HELP);
            }
        }
        WM_CLOSE => finish(h, false),
        WM_DESTROY => {
            EDITOR.set(null_mut());
            RATE.take();
            HINT.take();
            OWNER.set(null_mut());
        }
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}
pub fn refresh() {
    let h = EDITOR.get();
    if !h.is_null() && !TRANSLATE.get() && RATE.with_borrow(|q| !q.is_empty() && get(h, 3) == *q) {
        let line = extras::read(|e| {
            if e.status.is_empty() {
                e.answer.clone()
            } else {
                e.status.clone()
            }
        });
        hint(h, &line);
    }
}
pub fn contains_pointer() -> bool {
    if !active() {
        return false;
    }
    let mut pt = POINT::default();
    unsafe {
        GetCursorPos(&mut pt);
        let target = WindowFromPoint(pt);
        target == EDITOR.get() || IsChild(EDITOR.get(), target) != 0
    }
}
pub fn open(hwnd: HWND, translate: bool) {
    if active() {
        unsafe {
            SetForegroundWindow(EDITOR.get());
        }
        mode(EDITOR.get(), translate);
        return;
    }
    let Some(win) = ui::Window::new(CLASS_NAME, Some(messages), "Ask Ember", hwnd, 378, 138) else {
        return;
    };
    EDITOR.set(win.h);
    OWNER.set(hwnd);
    win.edit(5, "English", LANGUAGE, 64, false);
    win.edit(3, "", INPUT, 800, true);
    win.button(6, "Translate  ·  Tab", [224, 3, 113, 29]);
    win.button(1, "Send", [277, 104, 95, 30]);
    win.button(ui::CLOSE, "Close", [344, 3, 28, 28]);

    mode(win.h, translate);
    draw(hwnd, true);
    win.show(3);
}
pub fn active() -> bool {
    !EDITOR.get().is_null()
}
pub fn close() {
    if active() {
        unsafe {
            DestroyWindow(EDITOR.get());
        }
    }
}
#[cfg(test)]
pub fn test_math(hwnd: HWND) {
    unsafe {
        SendMessageW(hwnd, WM_HOTKEY, 6, 0);
        let h = EDITOR.get();
        assert!(!h.is_null());
        mode(h, true);
        assert_ne!(IsWindowVisible(GetDlgItem(h, 5)), 0);
        mode(h, false);
        // A multiline edit emits EN_CHANGE for typing, not for WM_SETTEXT.
        SendMessageW(GetDlgItem(h, 3), 0x00c2, 1, w!("(3+2)*4 =") as isize);
        assert_eq!(HINT.with_borrow(Clone::clone), "20");
        finish(h, true);
        assert!(!active());
        assert_eq!(extras::read(|e| e.answer.clone()), "20");
    }
}
pub fn cancel() {
    if active() {
        finish(EDITOR.get(), false)
    }
}
