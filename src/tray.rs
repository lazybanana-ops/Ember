use std::ptr::null;
use windows_sys::{
    Win32::{
        Foundation::{HWND, POINT},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    w,
};

pub const EVENT: u32 = WM_APP + 1;
pub const RESTORE: u32 = 1;
pub const HIDE: u32 = 2;
pub const QUIT: u32 = 3;

fn data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    }
}

pub fn add(hwnd: HWND) -> bool {
    let Some(icon) = crate::render::tray_icon() else {
        return false;
    };
    let mut info = data(hwnd);
    info.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    info.uCallbackMessage = EVENT;
    info.hIcon = icon;
    for (dest, ch) in info
        .szTip
        .iter_mut()
        .zip("Ember · Click to show".encode_utf16())
    {
        *dest = ch;
    }
    unsafe {
        let ok =
            Shell_NotifyIconW(NIM_ADD, &info) != 0 || Shell_NotifyIconW(NIM_MODIFY, &info) != 0;
        DestroyIcon(icon);
        ok
    }
}

pub fn remove(hwnd: HWND) {
    unsafe {
        Shell_NotifyIconW(NIM_DELETE, &data(hwnd));
    }
}

pub const RESET: u32 = 15;
pub const CUSTOMIZE: u32 = 14;
pub const AUTO_HIDE: u32 = 16;

thread_local! {
    static MENU_OPEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub fn menu_open() -> bool {
    MENU_OPEN.get()
}

pub fn menu(hwnd: HWND) -> u32 {
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return 0;
        }
        AppendMenuW(
            menu,
            MF_STRING,
            RESTORE as usize,
            w!("Show and recenter Ember"),
        );
        AppendMenuW(menu, MF_STRING, CUSTOMIZE as usize, w!("Customize..."));
        AppendMenuW(
            menu,
            MF_STRING,
            RESET as usize,
            w!("Restore default layout"),
        );
        AppendMenuW(
            menu,
            MF_STRING
                | if crate::auto_hide::enabled() {
                    MF_CHECKED
                } else {
                    MF_UNCHECKED
                },
            AUTO_HIDE as usize,
            w!("Auto-hide when idle"),
        );
        AppendMenuW(menu, MF_STRING, HIDE as usize, w!("Hide Ember"));
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        AppendMenuW(menu, MF_STRING, QUIT as usize, w!("Quit Ember"));
        let mut pos = POINT::default();
        GetCursorPos(&mut pos);
        // Only an explicit tray menu needs foreground ownership for dismissal.
        SetForegroundWindow(hwnd);
        MENU_OPEN.set(true);
        let choice = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            pos.x,
            pos.y,
            0,
            hwnd,
            null(),
        );
        MENU_OPEN.set(false);
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu);
        choice as u32
    }
}
