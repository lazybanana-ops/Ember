use crate::{null, ui};
use windows_sys::Win32::{
    Foundation::{HWND, POINT},
    UI::{Shell::*, WindowsAndMessaging::*},
};
use windows_sys::Win32::{
    Graphics::Gdi::*,
    UI::{
        Controls::{DRAWITEMSTRUCT, MEASUREITEMSTRUCT, ODS_SELECTED},
        HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
    },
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

const ITEMS: [(u32, u16, &str); 6] = [
    (RESTORE, 0xe73f, "Show and recenter Ember"),
    (CUSTOMIZE, 0xe713, "Settings"),
    (AUTO_HIDE, 0xe7b3, "Auto-hide when idle"),
    (RESET, 0xe777, "Restore default layout"),
    (HIDE, 0xe896, "Hide Ember"),
    (QUIT, 0xe7e8, "Quit Ember"),
];
thread_local! {static DPI: std::cell::Cell<u32> = const{std::cell::Cell::new(96)};}

pub unsafe fn menu_item(msg: u32, lp: isize) -> isize {
    let dpi = DPI.get();
    unsafe {
        if msg == WM_MEASUREITEM {
            let m = &mut *(lp as *mut MEASUREITEMSTRUCT);
            m.itemWidth = 224 * dpi / 96;
            m.itemHeight = if m.itemID == QUIT { 42 } else { 35 } * dpi / 96;
        } else {
            let m = &*(lp as *const DRAWITEMSTRUCT);
            if let Some(&(_, icon, title)) = ITEMS.iter().find(|i| i.0 == m.itemID) {
                ui::Canvas::draw(m.hDC, m.rcItem, dpi, |c| {
                    let hot = m.itemState & ODS_SELECTED != 0;
                    let y = if m.itemID == QUIT {
                        c.line(3);
                        7
                    } else {
                        0
                    };
                    if hot {
                        c.shape(c.card, [4, y + 2, c.w - 8, 31], 9);
                    }
                    c.icon(
                        icon,
                        [11, y, 22, 35],
                        15,
                        if hot { c.accent } else { c.muted },
                    );
                    c.text(title, [41, y, c.w - 68, 35], 13, 500, c.fg, DT_LEFT);
                    if m.itemID == AUTO_HIDE && crate::auto_hide::enabled() {
                        c.icon(0xe73e, [c.w - 32, y, 22, 35], 14, c.accent);
                    }
                });
            }
        }
    }
    1
}

pub fn menu(hwnd: HWND) -> u32 {
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return 0;
        }
        let mut pos = POINT::default();
        GetCursorPos(&mut pos);
        let (mut dpi, mut dy) = (96, 96);
        GetDpiForMonitor(
            MonitorFromPoint(pos, MONITOR_DEFAULTTONEAREST),
            MDT_EFFECTIVE_DPI,
            &mut dpi,
            &mut dy,
        );
        DPI.set(dpi.max(96));
        let look = crate::appearance::get();
        let bg = if look.theme == 0 {
            0x08090bu32
        } else {
            look.palette().0
        };
        let brush = CreateSolidBrush(bg.swap_bytes() >> 8);
        let info = MENUINFO {
            cbSize: size_of::<MENUINFO>() as u32,
            fMask: MIM_BACKGROUND,
            hbrBack: brush,
            ..Default::default()
        };
        SetMenuInfo(menu, &info);
        for (id, _, title) in ITEMS {
            let mut name = ui::wide(title);
            let item = MENUITEMINFOW {
                cbSize: size_of::<MENUITEMINFOW>() as u32,
                fMask: MIIM_ID | MIIM_FTYPE | MIIM_STRING,
                fType: MFT_OWNERDRAW,
                wID: id,
                dwTypeData: name.as_mut_ptr(),
                ..Default::default()
            };
            InsertMenuItemW(menu, u32::MAX, 1, &item);
        }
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
        DeleteObject(brush);
        choice as u32
    }
}
