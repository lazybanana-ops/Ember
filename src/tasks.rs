//! Small native editor created only for explicit task entry.
use crate::{
    hub::{self, Task},
    *,
};
use std::cell::Cell;
use windows_sys::Win32::{
    Foundation::{FILETIME, SYSTEMTIME},
    Graphics::Gdi::{COLOR_BTNFACE, DEFAULT_GUI_FONT, GetStockObject},
    System::Time::*,
};
const CLASS_NAME: *const u16 = w!("Ember.Task");
thread_local! {
 static EDITOR:Cell<HWND>=const{Cell::new(null_mut())};
 static ISLAND:Cell<HWND>=const{Cell::new(null_mut())};
 static INDEX:Cell<Option<usize>>=const{Cell::new(None)};
}
const EPOCH: u64 = 11644473600000;
pub fn display(ms: u64) -> String {
    if ms == 0 {
        return String::new();
    }
    let ticks = (ms + EPOCH) * 10000;
    let ft = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let mut utc = SYSTEMTIME::default();
    let mut local = SYSTEMTIME::default();
    unsafe {
        if FileTimeToSystemTime(&ft, &mut utc) == 0
            || SystemTimeToTzSpecificLocalTime(null(), &utc, &mut local) == 0
        {
            return String::new();
        }
    }
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}",
        local.wYear, local.wMonth, local.wDay, local.wHour, local.wMinute
    )
}
pub fn parse(s: &str) -> Option<u64> {
    let s = s.trim();
    if s.is_empty() {
        return Some(0);
    }
    let (date, time) = s.split_once(' ')?;
    let mut parts = date.split('-');
    let (hour, minute) = time.split_once(':')?;
    let local = SYSTEMTIME {
        wYear: parts.next()?.parse().ok()?,
        wMonth: parts.next()?.parse().ok()?,
        wDay: parts.next()?.parse().ok()?,
        wHour: hour.parse().ok()?,
        wMinute: minute.parse().ok()?,
        ..Default::default()
    };
    if parts.next().is_some() || !(1971..=9998).contains(&local.wYear) {
        return None;
    }
    let mut utc = SYSTEMTIME::default();
    let mut ft = FILETIME::default();
    unsafe {
        if TzSpecificLocalTimeToSystemTime(null(), &local, &mut utc) == 0
            || SystemTimeToFileTime(&utc, &mut ft) == 0
        {
            return None;
        }
    }
    let ms = ((u64::from(ft.dwHighDateTime) << 32) | u64::from(ft.dwLowDateTime)) / 10000 - EPOCH;
    (display(ms) == s).then_some(ms)
}
fn text(h: HWND, id: i32) -> String {
    let mut buf = [0; 128];
    let len = unsafe { GetDlgItemTextW(h, id, buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..len as usize])
        .trim()
        .to_string()
}
fn finish(h: HWND, save: bool) {
    if save {
        let title = text(h, 10);
        let Some(due) = parse(&text(h, 11)) else {
            unsafe {
                SetDlgItemTextW(h, 12, w!("Use YYYY-MM-DD HH:MM or leave it blank."));
                SetFocus(GetDlgItem(h, 11));
            }
            return;
        };
        if title.is_empty() {
            unsafe {
                SetFocus(GetDlgItem(h, 10));
            }
            return;
        }
        let i = INDEX.get();
        let old = hub::read(|h| i.and_then(|i| h.data.tasks.get(i).cloned()));
        hub::commit(
            Task {
                title,
                due,
                done: old.as_ref().is_some_and(|t| t.done),
                notified: old.is_some_and(|t| t.due == due && t.notified),
            },
            i,
        );
    }
    let island = ISLAND.get();
    unsafe {
        DestroyWindow(h);
    }
    if !island.is_null() {
        unsafe {
            EnableWindow(island, 1);
        }
        update(island, Action::Activity(hub::Cmd::Switch(hub::Page::Tasks)));
    }
}
pub fn dialog(msg: &MSG) -> bool {
    let h = EDITOR.get();
    if h.is_null() {
        return false;
    }
    if msg.message == WM_KEYDOWN
        && (msg.wParam == VK_RETURN as usize || msg.wParam == VK_ESCAPE as usize)
    {
        finish(h, msg.wParam == VK_RETURN as usize);
        return true;
    }
    unsafe { IsDialogMessageW(h, msg) != 0 }
}
unsafe extern "system" fn messages(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND if wp == 1 || wp == 2 => finish(h, wp == 1),
        WM_CLOSE => finish(h, false),
        WM_DESTROY => EDITOR.set(null_mut()),
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}
pub fn open(island: HWND, index: Option<usize>, item: Option<Task>) {
    unsafe {
        let existing = EDITOR.get();
        if !existing.is_null() {
            SetForegroundWindow(existing);
            return;
        }
        let Some(layout) = Layout::primary(false) else {
            return;
        };
        let px = |v| layout.px(v);
        let instance = GetModuleHandleW(null());
        RegisterClassW(&WNDCLASSW {
            hInstance: instance,
            lpszClassName: CLASS_NAME,
            lpfnWndProc: Some(messages),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: (COLOR_BTNFACE + 1) as _,
            ..Default::default()
        });
        let style = WS_CAPTION | WS_SYSMENU | WS_POPUP;
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: px(364),
            bottom: px(204),
        };
        AdjustWindowRectExForDpi(&mut rect, style, 0, 0, layout.dpi);
        let h = CreateWindowExW(
            0,
            CLASS_NAME,
            if item.is_some() {
                w!("Edit task")
            } else {
                w!("New task")
            },
            style,
            layout.origin.x + px(layout.logical_size().0 / 2) - px(182),
            layout.origin.y + px(54),
            rect.right - rect.left,
            rect.bottom - rect.top,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if h.is_null() {
            return;
        }
        EnableWindow(island, 0);
        EDITOR.set(h);
        ISLAND.set(island);
        INDEX.set(index);
        let add = |id: i32, class, caption: &str, x, y, width, height, extra| {
            let title: Vec<u16> = caption.encode_utf16().chain([0]).collect();
            let child = CreateWindowExW(
                if id == 10 || id == 11 {
                    WS_EX_CLIENTEDGE
                } else {
                    0
                },
                class,
                title.as_ptr(),
                WS_VISIBLE | WS_CHILD | extra,
                px(x),
                px(y),
                px(width),
                px(height),
                h,
                id as _,
                instance,
                null(),
            );
            SendMessageW(
                child,
                WM_SETFONT,
                GetStockObject(DEFAULT_GUI_FONT) as usize,
                1,
            );
            child
        };
        let field = WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL as u32;
        add(13, w!("STATIC"), "Task", 16, 12, 330, 19, 0);
        let title = add(
            10,
            w!("EDIT"),
            item.as_ref().map_or("", |t| t.title.as_str()),
            16,
            33,
            332,
            26,
            field,
        );
        SendMessageW(title, 0x00c5, 120, 0); // EM_SETLIMITTEXT
        add(
            14,
            w!("STATIC"),
            "Reminder in local time (optional)",
            16,
            70,
            332,
            20,
            0,
        );
        let due = item.map(|t| display(t.due)).unwrap_or_default();
        add(11, w!("EDIT"), &due, 16, 92, 332, 26, field);
        add(
            12,
            w!("STATIC"),
            &format!("Example   {}", display(timer::now() + 3600000)),
            16,
            124,
            332,
            21,
            0,
        );
        add(2, w!("BUTTON"), "Cancel", 155, 159, 90, 31, WS_TABSTOP);
        add(
            1,
            w!("BUTTON"),
            "Save",
            254,
            159,
            94,
            31,
            WS_TABSTOP | BS_DEFPUSHBUTTON as u32,
        );
        ShowWindow(h, SW_SHOW);
        SetForegroundWindow(h);
        SetFocus(title);
    }
}
#[test]
fn local_reminder_round_trip() {
    assert_eq!(parse(""), Some(0));
    assert!(parse("2026-02-30 08:00").is_none());
    let ms = timer::now() / 60000 * 60000;
    assert_eq!(parse(&display(ms)), Some(ms));
}

#[cfg(test)]
pub fn test_save() {
    let h = EDITOR.get();
    assert!(!h.is_null());
    unsafe {
        SetDlgItemTextW(h, 10, w!("Plan tomorrow"));
        SendMessageW(h, WM_COMMAND, 1, 0);
    }
    assert!(EDITOR.get().is_null());
}
