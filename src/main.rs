#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod appearance;
mod ask;
mod auto_hide;
mod extras;
mod hub;
mod media;
mod motion;
mod render;
mod services;
mod settings;
mod shelf;
mod tasks;
#[cfg(test)]
mod tests;
mod timer;
mod tray;
use render::ui;

use std::ptr::{null, null_mut};
use std::sync::OnceLock;
use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint},
        System::{LibraryLoader::GetModuleHandleW, SystemInformation::GetLocalTime},
        UI::{
            Controls::{WM_MOUSEHOVER, WM_MOUSELEAVE},
            HiDpi::*,
            Input::{KeyboardAndMouse::*, *},
            WindowsAndMessaging::*,
        },
    },
    w,
};

const MINUTE: usize = 1;
const DISPLAY: usize = 2;
const RETRY_TRAY: usize = 3;
const FALLBACK: usize = 4;
const RETRY_SHOW: usize = 5;
const ESCAPE: i32 = 1;
const RESTORE: u32 = WM_APP + 2;
const CLASS: *const u16 = w!("Ember.Native.Island");
static TASKBAR_CREATED: OnceLock<u32> = OnceLock::new();
thread_local! {
    static HOVER: std::cell::Cell<Option<Action>> = const { std::cell::Cell::new(None) };
}

const HOVER_CLOSE: usize = 7;
thread_local! {
    static PREVIEW:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};
    static BLOCK_HOVER:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};
}

#[derive(Clone, Copy)]
struct Layout {
    origin: POINT,
    dpi: u32,
    expanded: bool,
}

impl Layout {
    fn px(self, n: i32) -> i32 {
        (n * self.dpi as i32 + 48) / 96
    }

    fn logical_size(self) -> (i32, i32) {
        if self.expanded {
            (632, 200)
        } else {
            (170 + 24 * appearance::get().wide as i32, 30)
        }
    }

    fn centered(area: RECT, dpi: u32, expanded: bool) -> Self {
        let mut layout = Self {
            origin: POINT::default(),
            dpi,
            expanded,
        };
        let (w, h) = layout.logical_size();

        let fit = ((area.right - area.left) * 96 / w)
            .min((area.bottom - area.top) * 96 / h)
            .max(1);
        layout.dpi = dpi.min(fit as u32);
        layout.origin.x = area.left + ((area.right - area.left - layout.px(w)) / 2).max(0);
        layout.origin.y = area.top
            + if appearance::get().style == 1 {
                layout
                    .px(8)
                    .min((area.bottom - area.top - layout.px(h)).max(0))
            } else {
                0
            };
        layout
    }

    fn primary(expanded: bool) -> Option<Self> {
        unsafe {
            let monitor = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(monitor, &mut info) == 0 {
                return None;
            }
            let (mut x, mut y) = (96, 96);
            if GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y) < 0 {
                return None;
            }
            Some(Self::centered(info.rcWork, x, expanded))
        }
    }

    fn at_top_edge(self, point: POINT) -> bool {
        // The primary monitor starts at y=0, even with a top taskbar or a floating island.
        (self.origin.x..self.origin.x + self.px(self.logical_size().0)).contains(&point.x)
            && (0..self.px(4).max(1)).contains(&point.y)
    }

    fn click(self, x: i32, y: i32) -> Option<Action> {
        if !self.expanded {
            return Some(Action::Expand);
        }
        let logical = |n: i32| (n * 96 + 47) / self.dpi.max(1) as i32;

        hub::hit(logical(x), logical(y))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Action {
    Expand,
    Collapse,
    Hide,
    Primary,
    Clear,
    Quiet,
    Customize,
    Activity(hub::Cmd),
    Preset(u64),
}

fn expanded(hwnd: HWND) -> bool {
    unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) != 0 }
}

fn draw(hwnd: HWND, open: bool) -> bool {
    let Some(layout) = Layout::primary(open) else {
        return false;
    };
    unsafe {
        let mut now = Default::default();
        GetLocalTime(&mut now);
        if !render::show(hwnd, layout, &now) {
            return false;
        }
        let delay =
            60_000u32.saturating_sub(u32::from(now.wSecond) * 1000 + u32::from(now.wMilliseconds));
        schedule(hwnd, true, delay);
        motion::schedule(hwnd);
        true
    }
}

// Only the expanded panel needs outside mouse presses and Escape. Never
// register the keyboard as a raw input device or activate the island.
fn dismissal(hwnd: HWND, enable: bool) {
    let mouse = RAWINPUTDEVICE {
        usUsagePage: 1,
        usUsage: 2,
        dwFlags: if enable {
            RIDEV_INPUTSINK
        } else {
            RIDEV_REMOVE
        },
        hwndTarget: if enable { hwnd } else { null_mut() },
    };
    unsafe {
        let registered =
            RegisterRawInputDevices(&mouse, 1, size_of::<RAWINPUTDEVICE>() as u32) != 0;
        if enable {
            for (id, key) in [(3, VK_P), (4, VK_D), (5, VK_Q)] {
                RegisterHotKey(hwnd, id, MOD_NOREPEAT | MOD_CONTROL | MOD_ALT, key as u32);
            }
            let hotkey = RegisterHotKey(hwnd, ESCAPE, MOD_NOREPEAT, VK_ESCAPE as u32) != 0;
            if !registered || !hotkey {
                SetTimer(hwnd, FALLBACK, 32, None);
            }
        } else {
            for id in [ESCAPE, 3, 4, 5] {
                UnregisterHotKey(hwnd, id);
            }
            KillTimer(hwnd, FALLBACK);
        }
    }
}

fn outside(hwnd: HWND) -> bool {
    unsafe {
        let mut pt = POINT::default();
        GetCursorPos(&mut pt) != 0 && WindowFromPoint(pt) != hwnd
    }
}

fn mouse_down(lp: LPARAM) -> bool {
    let mut input = RAWINPUT::default();
    let mut size = size_of::<RAWINPUT>() as u32;
    unsafe {
        let bytes = GetRawInputData(
            lp as HRAWINPUT,
            RID_INPUT,
            (&mut input as *mut RAWINPUT).cast(),
            &mut size,
            size_of::<RAWINPUTHEADER>() as u32,
        );
        if bytes == u32::MAX || input.header.dwType != RIM_TYPEMOUSE {
            return false;
        }
        let buttons = input.data.mouse.Anonymous.ulButtons;
        buttons
            & (RI_MOUSE_LEFT_BUTTON_DOWN | RI_MOUSE_RIGHT_BUTTON_DOWN | RI_MOUSE_MIDDLE_BUTTON_DOWN)
            != 0
    }
}

fn schedule(hwnd: HWND, visible: bool, minute: u32) {
    unsafe {
        KillTimer(hwnd, MINUTE);
        // A running timer on a different tab only needs to wake for its deadline.
        let state = timer::current();
        let timer = if visible
            && hub::page() != hub::Page::Timer
            && matches!(state.timer, timer::Timer::Running(_))
        {
            state
                .delay(timer::now(), false, minute)
                .map(|delay| delay.min(minute))
        } else {
            state.delay(timer::now(), visible, minute)
        };
        if let Some(delay) = timer.into_iter().chain(hub::delay(visible)).min() {
            SetTimer(hwnd, MINUTE, delay.max(1), None);
        }
    }
}

fn hide_window(hwnd: HWND) {
    motion::reset(hwnd, false);
    schedule(hwnd, false, 0);
    unsafe {
        KillTimer(hwnd, DISPLAY);
        ShowWindow(hwnd, SW_HIDE);
    }
}

fn refresh(hwnd: HWND) {
    unsafe {
        if IsWindowVisible(hwnd) != 0 {
            if !draw(hwnd, expanded(hwnd)) {
                SetTimer(hwnd, DISPLAY, 500, None);
            }
        } else if auto_hide::sleeping() && auto_hide::busy() {
            // Reminders may wake an idle island, but never a manually hidden one.
            update(hwnd, Action::Collapse);
        } else {
            schedule(hwnd, false, 0);
        }
    }
}

fn update(hwnd: HWND, action: Action) {
    unsafe {
        KillTimer(hwnd, HOVER_CLOSE);
    }
    PREVIEW.set(false);
    let collapsed_by_user = action == Action::Collapse && expanded(hwnd);
    if collapsed_by_user {
        motion::begin(hwnd, false);
    }
    use hub::{Cmd, Page};
    if let Action::Activity(cmd) = action {
        if matches!(cmd, Cmd::Add | Cmd::Edit(_))
            && !(cmd == Cmd::Add && hub::read(|h| h.data.tasks.len() >= hub::LIMIT))
        {
            update(hwnd, Action::Collapse);
            hub::run(hwnd, cmd);
            return;
        }
        hub::run(hwnd, cmd);
        HOVER.set(None);
    } else if action != Action::Expand {
        hub::switch(hwnd, Page::Timer);
    }
    if action == Action::Customize {
        update(hwnd, Action::Collapse);
        settings::open(hwnd);
        return;
    }
    timer::sync(Some(action));
    hub::tick();
    let action = match action {
        Action::Primary
        | Action::Clear
        | Action::Quiet
        | Action::Activity(_)
        | Action::Preset(_) => Action::Expand,
        _ => action,
    };
    let open = action == Action::Expand;
    if open && !expanded(hwnd) {
        motion::begin(hwnd, true);
    }
    if !open {
        HOVER.set(None);
    }
    unsafe {
        KillTimer(hwnd, RETRY_SHOW);
        if action != Action::Hide && !draw(hwnd, open) {
            SetTimer(hwnd, RETRY_SHOW, 500, None);
            return;
        }
        if expanded(hwnd) != open {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, open as isize);
            dismissal(hwnd, open);
        }

        auto_hide::stop(hwnd);
        if action == Action::Hide {
            hide_window(hwnd);
        } else {
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            if !open {
                BLOCK_HOVER.set(collapsed_by_user && !outside(hwnd));
                if BLOCK_HOVER.get() {
                    track_exit(hwnd);
                }
                auto_hide::arm(hwnd);
            }
            motion::schedule(hwnd);
        }
    }
}

fn restore_tray(hwnd: HWND) {
    unsafe {
        if tray::add(hwnd) {
            KillTimer(hwnd, RETRY_TRAY);
        } else {
            // Explorer may still be starting. Never leave the user stranded.
            SetTimer(hwnd, RETRY_TRAY, 5000, None);
            if IsWindowVisible(hwnd) == 0 {
                update(hwnd, Action::Collapse);
            }
        }
    }
}

fn track_exit(hwnd: HWND) {
    unsafe {
        TrackMouseEvent(&mut TRACKMOUSEEVENT {
            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: hwnd,
            ..Default::default()
        });
    }
}

fn track_hover(hwnd: HWND) {
    unsafe {
        TrackMouseEvent(&mut TRACKMOUSEEVENT {
            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE | TME_HOVER,
            hwndTrack: hwnd,
            dwHoverTime: 235,
            ..Default::default()
        });
    }
}

unsafe extern "system" fn messages(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_MEASUREITEM | WM_DRAWITEM if wp == 0 && lp != 0 && tray::menu_open() => {
                return tray::menu_item(msg, lp);
            }
            WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
            extras::READY => {
                extras::complete(wp);
                ask::refresh();
                hub::tick();
                refresh(hwnd);
            }
            WM_HOTKEY if wp == 6 => {
                update(hwnd, Action::Activity(hub::Cmd::Switch(hub::Page::Ask)));
                ask::open(hwnd, false);
            }
            WM_HOTKEY if wp == ESCAPE as usize && ask::active() => {
                ask::cancel();
            }
            WM_DROPFILES => {
                let drop = wp as *mut _;
                let files = shelf::paths(drop);
                windows_sys::Win32::UI::Shell::DragFinish(drop);
                hub::receive(hwnd, files);
                update(hwnd, Action::Expand);
            }
            media::CHANGED => {
                if media::refresh() && expanded(hwnd) && hub::page() == hub::Page::Music {
                    draw(hwnd, true);
                }
            }

            WM_MOUSEMOVE if !expanded(hwnd) && IsWindowVisible(hwnd) != 0 => {
                if !BLOCK_HOVER.get() {
                    motion::hover(hwnd, true);
                }
                track_hover(hwnd);
            }
            WM_MOUSEHOVER if !expanded(hwnd) && !BLOCK_HOVER.get() && !outside(hwnd) => {
                update(hwnd, Action::Expand);
                PREVIEW.set(true);
                track_exit(hwnd);
            }
            WM_MOUSELEAVE if !expanded(hwnd) => {
                BLOCK_HOVER.set(false);
                motion::hover(hwnd, false);
                auto_hide::arm(hwnd);
            }
            WM_TIMER if wp == auto_hide::TIMER => auto_hide::tick(hwnd),
            WM_TIMER if wp == HOVER_CLOSE => {
                KillTimer(hwnd, HOVER_CLOSE);
                if PREVIEW.get() && outside(hwnd) {
                    update(hwnd, Action::Collapse);
                }
            }
            WM_TIMER if wp == motion::FRAME => motion::tick(hwnd),
            WM_MOUSEWHEEL if expanded(hwnd) => {
                let delta = (wp >> 16) as i16;
                if delta != 0 {
                    update(hwnd, hub::adjacent(if delta > 0 { -1 } else { 1 }));
                }
            }
            WM_MOUSEMOVE | WM_MOUSELEAVE if expanded(hwnd) => {
                let next = if msg == WM_MOUSELEAVE {
                    BLOCK_HOVER.set(false);
                    if PREVIEW.get() {
                        SetTimer(hwnd, HOVER_CLOSE, 350, None);
                    }
                    None
                } else {
                    KillTimer(hwnd, HOVER_CLOSE);
                    if PREVIEW.get() {
                        track_exit(hwnd);
                    }
                    if motion::moving() {
                        return 0;
                    }
                    Layout::primary(true)
                        .and_then(|layout| layout.click(lp as i16 as i32, (lp >> 16) as i16 as i32))
                };
                if HOVER.replace(next) != next {
                    if next.is_some() {
                        TrackMouseEvent(&mut TRACKMOUSEEVENT {
                            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE,
                            hwndTrack: hwnd,
                            ..Default::default()
                        });
                    }
                    draw(hwnd, true);
                }
            }
            WM_LBUTTONUP => {
                PREVIEW.set(false);
                if motion::moving() && expanded(hwnd) && motion::pose().open < 0.92 {
                    return 0;
                }
                if let Some(layout) = Layout::primary(expanded(hwnd)) {
                    let mut rect = RECT::default();
                    GetWindowRect(hwnd, &mut rect);
                    if let Some(action) = layout.click(
                        lp as i16 as i32 + rect.left - layout.origin.x,
                        (lp >> 16) as i16 as i32 + rect.top - layout.origin.y,
                    ) {
                        update(hwnd, action);
                    }
                }
            }
            WM_HOTKEY if wp == 2 => update(
                hwnd,
                if expanded(hwnd) {
                    Action::Collapse
                } else {
                    Action::Expand
                },
            ),
            WM_HOTKEY if expanded(hwnd) && (3..=5).contains(&wp) => update(
                hwnd,
                [Action::Primary, Action::Clear, Action::Quiet][wp - 3],
            ),
            WM_HOTKEY if wp == ESCAPE as usize && expanded(hwnd) => update(hwnd, Action::Collapse),
            WM_INPUT => {
                if expanded(hwnd) && mouse_down(lp) && outside(hwnd) && !ask::contains_pointer() {
                    update(hwnd, Action::Collapse);
                }
                return DefWindowProcW(hwnd, msg, wp, lp);
            }
            WM_TIMER if wp == FALLBACK && expanded(hwnd) => {
                let down = |key: u16| GetAsyncKeyState(key as i32) < 0;
                if !ask::active()
                    && (down(VK_ESCAPE)
                        || ([VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].into_iter().any(down)
                            && outside(hwnd)))
                {
                    update(hwnd, Action::Collapse);
                }
            }
            WM_TIMER if wp == RETRY_TRAY => restore_tray(hwnd),
            WM_TIMER if wp == RETRY_SHOW => update(hwnd, Action::Collapse),
            WM_TIMER if wp == MINUTE || wp == DISPLAY => {
                KillTimer(hwnd, wp);
                if wp == DISPLAY {
                    auto_hide::display_changed();
                }
                timer::sync(None);
                hub::tick();
                refresh(hwnd);
            }
            WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE | WM_POWERBROADCAST
            | WM_TIMECHANGE => {
                if matches!(msg, WM_SETTINGCHANGE | WM_DISPLAYCHANGE | WM_DPICHANGED) {
                    motion::preferences(hwnd);
                }
                SetTimer(hwnd, DISPLAY, 100, None);
                return DefWindowProcW(hwnd, msg, wp, lp);
            }
            RESTORE => update(hwnd, Action::Collapse),
            tray::EVENT | WM_RBUTTONUP => {
                let choice = match (msg, lp as u32) {
                    (WM_RBUTTONUP, _) | (_, WM_RBUTTONUP) => tray::menu(hwnd),
                    (_, WM_LBUTTONUP) => tray::RESTORE,
                    _ => 0,
                };
                match choice {
                    tray::RESTORE => update(hwnd, Action::Collapse),
                    tray::AUTO_HIDE => auto_hide::toggle(hwnd),
                    tray::RESET => {
                        settings::reset();
                        update(hwnd, Action::Collapse);
                    }
                    tray::CUSTOMIZE => update(hwnd, Action::Customize),
                    tray::HIDE => update(hwnd, Action::Hide),
                    tray::QUIT => {
                        DestroyWindow(hwnd);
                    }
                    _ => {}
                }
            }
            WM_DESTROY => {
                auto_hide::stop(hwnd);
                motion::reset(hwnd, false);
                media::leave(hwnd);
                if expanded(hwnd) {
                    dismissal(hwnd, false);
                }
                tray::remove(hwnd);
                PostQuitMessage(0);
            }
            _ if msg != 0 && TASKBAR_CREATED.get() == Some(&msg) => restore_tray(hwnd),
            _ => return DefWindowProcW(hwnd, msg, wp, lp),
        }
        0
    }
}

fn create() -> HWND {
    unsafe {
        let instance = GetModuleHandleW(null());
        let class = WNDCLASSW {
            hInstance: instance,
            lpszClassName: CLASS,
            lpfnWndProc: Some(messages),
            hCursor: LoadCursorW(null_mut(), IDC_HAND),
            ..Default::default()
        };
        RegisterClassW(&class);
        CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_ACCEPTFILES,
            CLASS,
            w!("Ember"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            instance,
            null(),
        )
    }
}

fn main() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let existing = FindWindowW(CLASS, null());
        if !existing.is_null() {
            PostMessageW(existing, RESTORE, 0, 0);
            return;
        }
        TASKBAR_CREATED.get_or_init(|| RegisterWindowMessageW(w!("TaskbarCreated")));
        let hwnd = create();
        assert!(!hwnd.is_null(), "Could not create Ember");
        timer::load();
        hub::load();
        appearance::load();
        auto_hide::load();
        motion::preferences(hwnd);
        RegisterHotKey(hwnd, 2, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_E as u32);
        RegisterHotKey(
            hwnd,
            6,
            MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
            VK_SPACE as u32,
        );
        update(hwnd, Action::Collapse);
        restore_tray(hwnd);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if ask::dialog(&msg) || tasks::dialog(&msg) || settings::dialog(&msg) {
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
