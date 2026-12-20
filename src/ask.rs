//! Focused only when the user opens the input bar.
use super::*;
use std::cell::Cell;
use windows_sys::Win32::Graphics::Gdi::*;
const CLASS_NAME: *const u16 = w!("Ember.Ask");
thread_local! {
 static EDITOR:Cell<HWND>=const{Cell::new(null_mut())};
 static OWNER:Cell<HWND>=const{Cell::new(null_mut())};
 static TRANSLATE:Cell<bool>=const{Cell::new(false)};
 static FONT:Cell<HFONT>=const{Cell::new(null_mut())};
 static RATE:std::cell::RefCell<String>=const{std::cell::RefCell::new(String::new())};
}
fn get(h: HWND, id: i32) -> String {
    let mut s = [0; 1025];
    let len = unsafe { GetDlgItemTextW(h, id, s.as_mut_ptr(), 1025) };
    String::from_utf16_lossy(&s[..len as usize]).trim().into()
}
fn mode(h: HWND, translate: bool) {
    TRANSLATE.set(translate);
    unsafe {
        KillTimer(h, 1);
        SetWindowTextW(
            h,
            if translate {
                w!("Translate with Gemini")
            } else {
                w!("Ask Ember")
            },
        );
        SetDlgItemTextW(
            h,
            4,
            if translate {
                w!("Translate to")
            } else {
                w!("Ask or calculate")
            },
        );
        ShowWindow(GetDlgItem(h, 5), if translate { SW_SHOW } else { SW_HIDE });
        SetDlgItemTextW(
            h,
            6,
            if translate {
                w!("Tab  ·  Ask")
            } else {
                w!("Tab  ·  Translate")
            },
        );
        SetDlgItemTextW(
            h,
            7,
            if translate {
                w!("Gemini detects the source language.")
            } else {
                w!("Gemini   ·   (3+2)*4 =   ·   100 USD to EUR =")
            },
        );
        SetFocus(GetDlgItem(h, 3));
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
    if h.is_null() {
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
                finish(h, true);
                return true;
            }
            _ => {}
        }
    }
    false
}
unsafe extern "system" fn messages(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT => unsafe {
            let (bg, fg, card, accent) = appearance::get().palette();
            let dc = wp as HDC;
            let id = GetDlgCtrlID(lp as HWND);
            let fill = if msg == WM_CTLCOLOREDIT || id == 6 {
                card
            } else if id == 1 {
                accent
            } else {
                bg
            };
            let ink = if id == 1 {
                bg
            } else if id == 7 {
                accent
            } else {
                fg
            };
            SetTextColor(dc, ink.swap_bytes() >> 8);
            SetBkColor(dc, fill.swap_bytes() >> 8);
            SetDCBrushColor(dc, fill.swap_bytes() >> 8);
            return GetStockObject(DC_BRUSH) as isize;
        },
        WM_TIMER if wp == 1 => unsafe {
            KillTimer(h, 1);
            let q = get(h, 3);
            if !TRANSLATE.get() && q.ends_with('=') {
                if extras::busy() {
                    SetTimer(h, 1, 350, None);
                } else {
                    RATE.replace(q.clone());
                    SetDlgItemTextW(h, 7, w!("Checking rate…"));
                    extras::submit(OWNER.get(), q, String::new());
                }
            }
        },
        WM_COMMAND if wp == 1 => finish(h, true),
        WM_COMMAND if wp == 6 => mode(h, !TRANSLATE.get()),
        WM_COMMAND if wp & 65535 == 3 && wp >> 16 == 0x0300 && !TRANSLATE.get() => {
            let q = get(h, 3);
            unsafe {
                KillTimer(h, 1);
            }
            if q.ends_with('=') && !q.chars().any(|c| c.is_ascii_alphabetic()) {
                let result = services::math(&q).unwrap_or_else(|s| s);
                let wide: Vec<u16> = result.encode_utf16().chain([0]).collect();
                unsafe {
                    SetDlgItemTextW(h, 7, wide.as_ptr());
                }
            } else if q.ends_with('=') {
                unsafe {
                    SetTimer(h, 1, 400, None);
                }
            } else {
                unsafe {
                    SetDlgItemTextW(h, 7, w!("Gemini   ·   (3+2)*4 =   ·   100 USD to EUR ="));
                }
            }
        }
        WM_CLOSE => finish(h, false),
        WM_DESTROY => {
            EDITOR.set(null_mut());
            RATE.take();
            unsafe {
                DeleteObject(FONT.replace(null_mut()));
            }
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
        let text: Vec<u16> = line.encode_utf16().chain([0]).collect();
        unsafe {
            SetDlgItemTextW(h, 7, text.as_ptr());
        }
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
    unsafe {
        if !EDITOR.get().is_null() {
            SetForegroundWindow(EDITOR.get());
            return;
        }
        let Some(layout) = Layout::primary(true) else {
            return;
        };
        let px = |v| layout.px(v);
        let instance = GetModuleHandleW(null());
        RegisterClassW(&WNDCLASSW {
            hInstance: instance,
            lpszClassName: CLASS_NAME,
            lpfnWndProc: Some(messages),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: GetStockObject(if appearance::get().theme == 1 {
                WHITE_BRUSH
            } else {
                BLACK_BRUSH
            }),
            ..Default::default()
        });
        let h = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            CLASS_NAME,
            w!("Ask Ember"),
            WS_POPUP | WS_CLIPCHILDREN,
            layout.origin.x + px(52),
            layout.origin.y + px(44 + crate::hub::BODY_OFFSET),
            px(336),
            px(106),
            hwnd,
            null_mut(),
            instance,
            null(),
        );
        if h.is_null() {
            return;
        }
        EDITOR.set(h);
        OWNER.set(hwnd);
        FONT.set(CreateFontW(
            -px(13),
            0,
            0,
            0,
            500,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            ANTIALIASED_QUALITY as u32,
            0,
            w!("Segoe UI"),
        ));
        let control = |id: i32, class, caption, x, y, width, height, flags| {
            let child = CreateWindowExW(
                0,
                class,
                caption,
                WS_CHILD | WS_VISIBLE | flags,
                px(x),
                px(y),
                px(width),
                px(height),
                h,
                id as _,
                instance,
                null(),
            );
            SendMessageW(child, WM_SETFONT, FONT.get() as usize, 1);
            child
        };
        control(4, w!("STATIC"), w!(""), 3, 4, 108, 21, 0);
        control(
            5,
            w!("EDIT"),
            w!("English"),
            79,
            2,
            116,
            20,
            ES_AUTOHSCROLL as u32,
        );
        let button = 0x0100 | 0x0200 | 1; // SS_NOTIFY | SS_CENTERIMAGE | SS_CENTER
        control(6, w!("STATIC"), w!(""), 204, 0, 130, 23, button);
        let edit = control(
            3,
            w!("EDIT"),
            w!(""),
            2,
            27,
            332,
            49,
            ES_MULTILINE as u32 | ES_AUTOVSCROLL as u32,
        );
        SendMessageW(edit, 0x00c5, 800, 0);
        control(7, w!("STATIC"), w!(""), 3, 81, 260, 23, 0x0200);
        control(1, w!("STATIC"), w!("Send"), 266, 81, 68, 23, button);
        mode(h, translate);
        ShowWindow(h, SW_SHOW);
        SetForegroundWindow(h);
        SetFocus(edit);
    }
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
        assert_eq!(get(h, 7), "20");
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
