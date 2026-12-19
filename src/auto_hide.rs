use super::*;
use std::{cell::Cell, fs, io};

#[cfg(test)]
use crate::appearance::directory;
#[cfg(not(test))]
use crate::timer::directory;

pub const TIMER: usize = 9;
const IDLE_MS: u32 = 700;
const EDGE_MS: u32 = 80;

thread_local! {
    static ENABLED: Cell<bool> = const { Cell::new(true) };
    // Only an automatically hidden island watches the edge. Cache the monitor
    // layout so each poll needs just the cursor position.
    static EDGE: Cell<Option<Layout>> = const { Cell::new(None) };
}

pub fn enabled() -> bool {
    ENABLED.get()
}

pub fn sleeping() -> bool {
    EDGE.get().is_some()
}

pub fn display_changed() {
    if sleeping()
        && let Some(layout) = Layout::primary(false)
    {
        EDGE.set(Some(layout));
    }
}

pub fn load() {
    if let Ok(dir) = directory() {
        ENABLED.set(!matches!(
            fs::read(dir.join("auto-hide.txt")).as_deref(),
            Ok(b"off")
        ));
    }
}

fn save() -> io::Result<()> {
    let dir = directory()?;
    fs::create_dir_all(&dir)?;
    fs::write(
        dir.join("auto-hide.txt"),
        if enabled() { "on" } else { "off" },
    )
}

pub fn toggle(hwnd: HWND) {
    ENABLED.set(!enabled());
    if save().is_err() {
        unsafe {
            MessageBoxW(
                hwnd,
                w!("The auto-hide setting will only apply until Ember closes."),
                w!("Could not save Ember settings"),
                MB_ICONWARNING,
            );
        }
    }
    if enabled() {
        arm(hwnd);
    } else if sleeping() {
        update(hwnd, Action::Collapse);
    } else {
        stop(hwnd);
    }
}

pub fn busy() -> bool {
    let state = timer::current();
    matches!(
        state.timer,
        timer::Timer::Running(_) | timer::Timer::Paused(_)
    ) || state.alert(timer::now())
        || hub::read(|h| h.notice().is_some())
        || settings::active()
}

pub fn stop(hwnd: HWND) {
    EDGE.set(None);
    unsafe {
        KillTimer(hwnd, TIMER);
    }
}

pub fn arm(hwnd: HWND) {
    unsafe {
        if enabled() && !sleeping() && !expanded(hwnd) && IsWindowVisible(hwnd) != 0 {
            SetTimer(hwnd, TIMER, IDLE_MS, None);
        }
    }
}

pub fn tick(hwnd: HWND) {
    let mut point = POINT::default();
    if unsafe { GetCursorPos(&mut point) } != 0 {
        check(hwnd, point);
    }
}

pub(super) fn check(hwnd: HWND, point: POINT) {
    if !enabled() || expanded(hwnd) || tray::menu_open() {
        return;
    }
    if let Some(layout) = EDGE.get() {
        if layout.at_top_edge(point) {
            update(hwnd, Action::Collapse);
            // A stationary cursor may receive no mouse move after the window reappears.
            track_hover(hwnd);
        }
        return;
    }
    unsafe {
        if IsWindowVisible(hwnd) == 0
            || busy()
            || motion::moving()
            || WindowFromPoint(point) == hwnd
        {
            return;
        }
        // A hidden window leaves the top edge free for clicks in other apps.
        if let Some(layout) = Layout::primary(false)
            && !layout.at_top_edge(point)
            && SetTimer(hwnd, TIMER, EDGE_MS, None) != 0
        {
            EDGE.set(Some(layout));
            hide_window(hwnd);
        }
    }
}
