//! Small native editor created only for explicit task entry.
use crate::{
    hub::{self, Task},
    *,
};
use std::cell::Cell;
use windows_sys::Win32::{
    Foundation::{FILETIME, SYSTEMTIME},
    Graphics::Gdi::DT_LEFT,
    System::Time::*,
};
const CLASS_NAME: *const u16 = w!("Ember.Task");
thread_local! {
 static EDITOR:Cell<HWND>=const{Cell::new(null_mut())};
 static ISLAND:Cell<HWND>=const{Cell::new(null_mut())};
 static ERROR:Cell<&'static str>=const{Cell::new("")};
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
                ERROR.set("Use YYYY-MM-DD HH:MM or leave the reminder blank.");
                ui::repaint(h);
                SetFocus(GetDlgItem(h, 11));
            }
            return;
        };
        if title.is_empty() {
            ERROR.set("Enter a task title.");
            ui::repaint(h);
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
    if !ui::owns(h, msg) {
        return false;
    }
    if msg.message == WM_KEYDOWN
        && (msg.wParam == VK_RETURN as usize || msg.wParam == VK_ESCAPE as usize)
    {
        finish(
            h,
            msg.wParam == VK_RETURN as usize
                && !matches!(unsafe { GetDlgCtrlID(GetFocus()) }, 2 | ui::CLOSE),
        );
        return true;
    }
    unsafe { IsDialogMessageW(h, msg) != 0 }
}
unsafe extern "system" fn messages(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if let Some(result) = ui::handle(h, msg, wp, lp, |c| paint(h, c)) {
        return result;
    }
    match msg {
        WM_LBUTTONDOWN
            if ui::focus_field(h, lp, 10, TITLE) || ui::focus_field(h, lp, 11, REMINDER) => {}
        WM_COMMAND if wp == 1 || wp == 2 => finish(h, wp == 1),
        WM_COMMAND if wp >> 16 == 0x300 && !ERROR.get().is_empty() => {
            ERROR.set("");
            ui::repaint(h);
        }
        WM_CLOSE => finish(h, false),
        WM_DESTROY => {
            EDITOR.set(null_mut());
            ISLAND.set(null_mut());
        }
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}
const TITLE: [i32; 4] = [22, 82, 376, 38];
const REMINDER: [i32; 4] = [22, 157, 376, 38];
fn paint(h: HWND, c: &ui::Canvas) {
    c.header(
        0xe9d5,
        if INDEX.get().is_some() {
            "Edit task"
        } else {
            "New task"
        },
    );
    c.text("Title", [23, 56, 370, 21], 13, 600, c.fg, DT_LEFT);
    c.field(h, 10, TITLE);
    c.text("Reminder", [23, 131, 90, 21], 13, 600, c.fg, DT_LEFT);
    c.text(
        "Optional · local time",
        [98, 131, 290, 21],
        12,
        400,
        c.muted,
        DT_LEFT,
    );
    c.field(h, 11, REMINDER);
    if ERROR.get().is_empty() {
        c.text(
            &format!("Example   {}", display(timer::now() + 3600000)),
            [23, 200, 374, 21],
            12,
            400,
            c.muted,
            DT_LEFT,
        );
    } else {
        c.text(ERROR.get(), [23, 200, 374, 21], 12, 500, c.accent, DT_LEFT);
    }
    c.line(231);
}
pub fn open(island: HWND, index: Option<usize>, item: Option<Task>) {
    if !EDITOR.get().is_null() {
        unsafe {
            SetForegroundWindow(EDITOR.get());
        }
        return;
    }
    let editing = item.is_some();
    let Some(win) = ui::Window::new(
        CLASS_NAME,
        Some(messages),
        if editing { "Edit task" } else { "New task" },
        null_mut(),
        420,
        302,
    ) else {
        return;
    };
    unsafe {
        EnableWindow(island, 0);
    }
    EDITOR.set(win.h);
    ISLAND.set(island);
    INDEX.set(index);
    ERROR.set("");
    win.edit(
        10,
        item.as_ref().map_or("", |t| &t.title),
        TITLE,
        120,
        false,
    );
    win.edit(
        11,
        &item.map(|t| display(t.due)).unwrap_or_default(),
        REMINDER,
        32,
        false,
    );
    win.button(2, "Cancel", [194, 248, 92, 34]);
    win.button(
        1,
        if editing { "Save" } else { "Add task" },
        [294, 248, 104, 34],
    );
    win.button(ui::CLOSE, "Close", [370, 15, 28, 28]);
    win.show(10);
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
