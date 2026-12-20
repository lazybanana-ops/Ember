//! Settings with live preview. Applying persists the selection and Cancel restores it.
use super::*;
use crate::appearance::{self, Look};
use std::cell::{Cell, RefCell};
use windows_sys::Win32::Graphics::Gdi::DT_LEFT;
thread_local! {
    static WINDOW:Cell<HWND>=const{Cell::new(null_mut())};
    static ISLAND:Cell<HWND>=const{Cell::new(null_mut())};
    static ORIGINAL:RefCell<Look>=RefCell::default();
    static UNDO:RefCell<Look>=RefCell::default();
    static ERROR:Cell<bool>=const{Cell::new(false)};
}
const NAME: *const u16 = w!("Ember.Customize");
const ROWS: [(&str, &[&str]); 7] = [
    ("Theme", &["Dark", "Light", "Contrast"]),
    ("Accent", &["Green", "Blue", "Violet", "Ember"]),
    ("Style", &["Classic", "Floating", "Glass"]),
    ("Glow", &["Fire", "Aurora", "Off"]),
    ("Opacity", &["100%", "90%", "80%"]),
    ("Corners", &["Round", "Soft", "Square"]),
    ("Width", &["Standard", "Wide"]),
];
fn setting(a: &mut Look, row: usize) -> &mut u8 {
    match row {
        0 => &mut a.theme,
        1 => &mut a.accent,
        2 => &mut a.style,
        3 => &mut a.effect,
        4 => &mut a.opacity,
        5 => &mut a.radius,
        _ => &mut a.wide,
    }
}
fn option(id: i32) -> Option<(usize, u8)> {
    let index = usize::try_from(id - 100).ok()?;
    let (row, col) = (index / 4, index % 4);
    ROWS.get(row)?.1.get(col)?;
    Some((row, col as u8))
}
pub fn choice(id: i32) -> Option<(bool, Option<u32>)> {
    let (row, col) = option(id)?;
    let mut a = appearance::get();
    let selected = *setting(&mut a, row) == col;
    let swatch = (row == 1).then(|| {
        a.accent = col;
        a.palette().3
    });
    Some((selected, swatch))
}
pub fn active() -> bool {
    !WINDOW.get().is_null()
}
pub fn dialog(msg: &MSG) -> bool {
    let h = WINDOW.get();
    if !ui::owns(h, msg) {
        return false;
    }
    unsafe {
        if msg.message == WM_KEYDOWN && msg.wParam == VK_ESCAPE as usize {
            change(2);
            return true;
        }
        if msg.message == WM_KEYDOWN && msg.wParam == VK_RETURN as usize {
            let id = GetDlgCtrlID(GetFocus());
            change(if id > 0 { id } else { 1 });
            return true;
        }
        IsDialogMessageW(h, msg) != 0
    }
}
fn row_y(i: usize) -> i32 {
    59 + i as i32 * 44
}
fn paint(c: &ui::Canvas) {
    c.header(0xe713, "Appearance");
    for (i, (name, _)) in ROWS.iter().enumerate() {
        let y = row_y(i);
        c.text(name, [23, y, 95, 34], 14, 500, c.fg, DT_LEFT);
        c.shape(c.card, [124, y, 312, 34], 11);
    }
    c.line(373);
    if ERROR.get() {
        c.text(
            "Couldn’t save settings. Check folder permissions and try again.",
            [22, 375, 414, 24],
            12,
            500,
            c.accent,
            DT_LEFT,
        );
    } else if appearance::get().theme != 0 {
        c.text(
            "Glow is visible in the dark theme.",
            [22, 375, 414, 24],
            12,
            400,
            c.muted,
            DT_LEFT,
        );
    }
}
fn refresh() {
    unsafe {
        let island = ISLAND.get();
        if !island.is_null() && IsWindowVisible(island) != 0 {
            motion::schedule(island);
            draw(island, expanded(island));
        }
        let h = WINDOW.get();
        if !h.is_null() {
            EnableWindow(
                GetDlgItem(h, 24),
                UNDO.with_borrow(|u| *u != appearance::get()) as i32,
            );
            ui::repaint(h);
        }
    }
}
fn change(id: i32) {
    let h = WINDOW.get();
    let mut look = appearance::get();
    let before = look.clone();
    if let Some((row, col)) = option(id) {
        *setting(&mut look, row) = col;
    } else {
        match id {
            15 => look = Look::default(),
            24 => look = UNDO.with_borrow(Clone::clone),
            2 | 25 | ui::CLOSE => {
                unsafe {
                    DestroyWindow(h);
                }
                return;
            }
            1 => {
                if appearance::save().is_ok() {
                    ORIGINAL.replace(look);
                    unsafe {
                        DestroyWindow(h);
                    }
                } else {
                    ERROR.set(true);
                    ui::repaint(h);
                }
                return;
            }
            _ => return,
        }
    }
    if before == look {
        return;
    }
    ERROR.set(false);
    UNDO.replace(before);
    appearance::preview(look);
    refresh();
}
unsafe extern "system" fn messages(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if let Some(r) = ui::handle(h, msg, wp, lp, paint) {
        return r;
    }
    match msg {
        WM_COMMAND if wp >> 16 == 0 => change(wp as i32),
        WM_CLOSE => change(2),
        WM_DESTROY => {
            WINDOW.set(null_mut());
            appearance::preview(ORIGINAL.take());
            UNDO.take();
            refresh();
            ISLAND.set(null_mut());
        }
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}
pub fn open(island: HWND) {
    if active() {
        unsafe {
            SetForegroundWindow(WINDOW.get());
        }
        return;
    }
    let Some(win) = ui::Window::new(NAME, Some(messages), "Ember settings", null_mut(), 458, 458)
    else {
        return;
    };
    WINDOW.set(win.h);
    ISLAND.set(island);
    ERROR.set(false);
    ORIGINAL.replace(appearance::get());
    UNDO.replace(appearance::get());
    for (row, (_, options)) in ROWS.iter().enumerate() {
        let count = options.len() as i32;
        for (col, title) in options.iter().enumerate() {
            let i = col as i32;
            let start = i * 306 / count;
            let end = (i + 1) * 306 / count;
            win.button(
                100 + row as i32 * 4 + i,
                title,
                [127 + start, row_y(row) + 3, end - start, 28],
            );
        }
    }
    win.button(15, "Reset", [22, 402, 76, 34]);
    win.button(24, "Undo", [106, 402, 76, 34]);
    win.button(25, "Cancel", [248, 402, 88, 34]);
    win.button(1, "Apply", [344, 402, 92, 34]);
    win.button(ui::CLOSE, "Close", [407, 15, 28, 28]);
    refresh();
    win.show(100 + appearance::get().theme as i32);
}
pub fn reset() {
    if active() {
        unsafe {
            DestroyWindow(WINDOW.get());
        }
    }
    appearance::preview(Look::default());
    if appearance::save().is_err() {
        hub::notify("Defaults apply until exit");
    }
}
#[cfg(test)]
pub fn cycles(hwnd: HWND) {
    for _ in 0..3 {
        open(hwnd);
        let h = WINDOW.get();
        assert!(!h.is_null());
        let original = appearance::get();
        unsafe {
            SendMessageW(h, WM_COMMAND, 100 + ((original.theme as usize + 1) % 3), 0);
        }
        assert_ne!(appearance::get().theme, original.theme);
        unsafe {
            SendMessageW(h, WM_COMMAND, 24, 0);
        }
        assert_eq!(appearance::get(), original);
        unsafe {
            SendMessageW(h, WM_COMMAND, 25, 0);
        }
        assert!(!active());
    }
}
