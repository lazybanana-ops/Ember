#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod appearance;
mod render;
mod settings;
#[cfg(test)]
mod tests;
mod timer;
mod tray;

use std::ptr::{null, null_mut};
use std::sync::OnceLock;
use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint},
        System::{LibraryLoader::GetModuleHandleW, SystemInformation::GetLocalTime},
        UI::{
            Controls::WM_MOUSELEAVE,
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

// Centers of the three icon buttons in logical pixels.
const TOOLS: [(Action, i32, &str); 3] = [
    (Action::Collapse, 25, "Collapse"),
    (Action::Customize, 56, "Customize"),
    (Action::Hide, 87, "Hide to tray"),
];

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
            (320, 160)
        } else {
            (152 + 24 * appearance::get().wide as i32, 40)
        }
    }

    fn centered(area: RECT, dpi: u32, expanded: bool) -> Self {
        let mut layout = Self {
            origin: POINT::default(),
            dpi,
            expanded,
        };
        let (w, h) = layout.logical_size();
        layout.origin.x = area.left + ((area.right - area.left - layout.px(w)) / 2).max(0);
        layout.origin.y = (area.top + layout.px(8))
            .min(area.bottom - layout.px(h))
            .max(area.top);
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

    fn click(self, x: i32, y: i32) -> Option<Action> {
        if !self.expanded {
            return Some(Action::Expand);
        }
        let inside = |l, t, r, b| {
            (self.px(l)..self.px(r)).contains(&x) && (self.px(t)..self.px(b)).contains(&y)
        };
        for (action, cy, _) in TOOLS {
            if inside(269, cy - 15, 303, cy + 15) {
                return Some(action);
            }
        }
        if inside(20, 106, primary_end(), 142) {
            Some(Action::Primary)
        } else if inside(122, 106, 204, 142) {
            Some(Action::Clear)
        } else if inside(211, 106, 300, 142) {
            Some(Action::Quiet)
        } else {
            None
        }
    }
}

fn primary_end() -> i32 {
    if timer::current().timer == timer::Timer::Idle {
        204
    } else {
        115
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
        if let Some(delay) = timer::current().delay(timer::now(), visible, minute) {
            SetTimer(hwnd, MINUTE, delay.max(1), None);
        }
    }
}
fn update(hwnd: HWND, action: Action) {
    if action == Action::Customize {
        update(hwnd, Action::Collapse);
        settings::open(hwnd);
        return;
    }
    timer::sync(Some(action));
    let action = match action {
        Action::Primary | Action::Clear | Action::Quiet => Action::Expand,
        _ => action,
    };
    let open = action == Action::Expand;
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
        if action == Action::Hide {
            schedule(hwnd, false, 0);
            KillTimer(hwnd, DISPLAY);
            ShowWindow(hwnd, SW_HIDE);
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

unsafe extern "system" fn messages(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
            WM_MOUSEMOVE | WM_MOUSELEAVE if expanded(hwnd) => {
                let next = if msg == WM_MOUSELEAVE {
                    None
                } else {
                    let layout = Layout {
                        origin: POINT::default(),
                        dpi: GetDpiForWindow(hwnd),
                        expanded: true,
                    };
                    layout.click(lp as i16 as i32, (lp >> 16) as i16 as i32)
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
                if let Some(layout) = Layout::primary(expanded(hwnd)) {
                    if let Some(action) = layout.click(lp as i16 as i32, (lp >> 16) as i16 as i32) {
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
                if expanded(hwnd) && mouse_down(lp) && outside(hwnd) {
                    update(hwnd, Action::Collapse);
                }
                return DefWindowProcW(hwnd, msg, wp, lp);
            }
            WM_TIMER if wp == FALLBACK && expanded(hwnd) => {
                let down = |key: u16| GetAsyncKeyState(key as i32) < 0;
                if down(VK_ESCAPE)
                    || ([VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].into_iter().any(down) && outside(hwnd))
                {
                    update(hwnd, Action::Collapse);
                }
            }
            WM_TIMER if wp == RETRY_TRAY => restore_tray(hwnd),
            WM_TIMER if wp == RETRY_SHOW => update(hwnd, Action::Collapse),
            WM_TIMER if wp == MINUTE || wp == DISPLAY => {
                KillTimer(hwnd, wp);
                timer::sync(None);
                if IsWindowVisible(hwnd) == 0 {
                    schedule(hwnd, false, 0);
                    return 0;
                }
                if IsWindowVisible(hwnd) != 0 && !draw(hwnd, expanded(hwnd)) {
                    SetTimer(hwnd, DISPLAY, 500, None);
                }
            }
            WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE | WM_POWERBROADCAST
            | WM_TIMECHANGE => {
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
            WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_LAYERED,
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
        appearance::load();
        RegisterHotKey(hwnd, 2, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_E as u32);
        update(hwnd, Action::Collapse);
        restore_tray(hwnd);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if settings::dialog(&msg) {
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
