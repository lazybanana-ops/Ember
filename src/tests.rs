use super::*;
use std::cell::Cell;
use windows_sys::Win32::System::{
    ProcessStatus::*,
    Threading::{GR_GDIOBJECTS, GetCurrentProcess, GetGuiResources},
};

thread_local! {
    pub static RENDER_PEAK: Cell<usize> = const { Cell::new(0) };
}

pub fn sample_surface() {
    RENDER_PEAK.with(|peak| peak.set(peak.get().max(memory())));
}

#[test]
fn scaling_and_changing_primary_displays() {
    for dpi in [96, 120, 144, 168, 192, 240, 288, 384] {
        for left in [-1920, 0, 2560] {
            let area = RECT {
                left,
                top: 40,
                right: left + 1365,
                bottom: 768,
            };
            for expanded in [true, false] {
                let layout = Layout::centered(area, dpi, expanded);
                let (w, h) = layout.logical_size();
                assert!((2 * layout.origin.x + layout.px(w) - area.left - area.right).abs() <= 1);
                assert!(
                    layout.origin.y >= area.top && layout.origin.y + layout.px(h) <= area.bottom
                );
                assert!(layout.origin.x >= left && layout.origin.x + layout.px(w) <= area.right);
                if expanded {
                    assert_eq!(
                        layout.click(layout.px(286), layout.px(56)),
                        Some(Action::Customize)
                    );
                    assert_eq!(
                        layout.click(layout.px(175), layout.px(120)),
                        Some(Action::Primary)
                    );
                    assert_eq!(
                        layout.click(layout.px(255), layout.px(120)),
                        Some(Action::Quiet)
                    );
                    assert_eq!(
                        layout.click(layout.px(286), layout.px(87)),
                        Some(Action::Hide)
                    );
                    assert_eq!(
                        layout.click(layout.px(290), layout.px(22)),
                        Some(Action::Collapse)
                    );
                    assert_eq!(layout.click(layout.px(100), layout.px(22)), None);
                }
            }
        }
    }
}

fn memory() -> usize {
    unsafe {
        let mut info = PROCESS_MEMORY_COUNTERS_EX2::default();
        let size = size_of_val(&info) as u32;
        info.cb = size;
        assert_ne!(
            K32GetProcessMemoryInfo(
                GetCurrentProcess(),
                (&mut info as *mut PROCESS_MEMORY_COUNTERS_EX2).cast(),
                size
            ),
            0
        );
        info.PrivateWorkingSetSize
    }
}

#[test]
fn window_and_tray_lifecycle() {
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let hwnd = create();
        assert!(!hwnd.is_null());
        update(hwnd, Action::Collapse);
        let mut area = RECT::default();
        GetWindowRect(hwnd, &mut area);
        assert!(area.right - area.left >= 152);
        assert_eq!(
            WindowFromPoint(POINT {
                x: (area.left + area.right) / 2,
                y: (area.top + area.bottom) / 2
            }),
            hwnd
        );
        for x in [area.left, area.right - 1] {
            for y in [area.top, area.bottom - 1] {
                assert_ne!(WindowFromPoint(POINT { x, y }), hwnd);
            }
        }
        assert_ne!(GetForegroundWindow(), hwnd);
        assert_eq!(
            SendMessageW(hwnd, WM_MOUSEACTIVATE, 0, 0),
            MA_NOACTIVATE as isize
        );
        assert!(tray::add(hwnd));
        settings::cycles(hwnd);
        SendMessageW(hwnd, WM_HOTKEY, 2, 0);
        assert!(expanded(hwnd));
        let panel = Layout::primary(true).unwrap();
        let sliders = panel.px(286) | (panel.px(56) << 16);
        SendMessageW(hwnd, WM_MOUSEMOVE, 0, sliders as isize);
        assert_eq!(HOVER.get(), Some(Action::Customize));
        SendMessageW(hwnd, WM_MOUSELEAVE, 0, 0);
        assert_eq!(HOVER.get(), None);
        let start = panel.px(70) | (panel.px(111) << 16);
        SendMessageW(hwnd, WM_LBUTTONUP, 0, start as isize);
        assert!(matches!(timer::current().timer, timer::Timer::Running(_)));
        assert_eq!(
            panel.click(panel.px(175), panel.px(120)),
            Some(Action::Clear)
        );
        assert_eq!(panel.click(panel.px(119), panel.px(120)), None);
        SendMessageW(hwnd, WM_HOTKEY, 3, 0);
        assert!(matches!(timer::current().timer, timer::Timer::Paused(_)));
        SendMessageW(hwnd, WM_HOTKEY, 5, 0);
        assert!(timer::current().quiet);
        SendMessageW(hwnd, WM_HOTKEY, 5, 0);
        SendMessageW(hwnd, WM_HOTKEY, 3, 0);
        update(hwnd, Action::Hide);
        timer::expire_for_test();
        SendMessageW(hwnd, WM_TIMER, MINUTE, 0);
        assert_eq!(IsWindowVisible(hwnd), 0);
        assert_eq!(timer::current().timer, timer::Timer::Finished);
        SendMessageW(hwnd, WM_HOTKEY, 2, 0);
        SendMessageW(hwnd, WM_HOTKEY, 4, 0);
        assert_eq!(timer::current().timer, timer::Timer::Idle);
        assert!(expanded(hwnd));
        update(hwnd, Action::Collapse);
        let mut peak = memory();
        let handles = || GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS);
        let before = handles();
        for _ in 0..10 {
            SendMessageW(hwnd, WM_LBUTTONUP, 0, 0);
            assert!(expanded(hwnd));
            assert_ne!(GetForegroundWindow(), hwnd);
            peak = peak.max(memory());
            SendMessageW(hwnd, WM_HOTKEY, ESCAPE as usize, 0);
            assert!(!expanded(hwnd));
        }
        assert_eq!(handles(), before, "Repeated redraws leaked GDI handles");
        let during = RENDER_PEAK.with(Cell::get);
        println!("Peak while drawing at current scale: {during} bytes");
        update(hwnd, Action::Expand);
        let panel = Layout::primary(true).unwrap();
        let point = panel.px(286) | (panel.px(87) << 16);
        SendMessageW(hwnd, WM_LBUTTONUP, 0, point as isize);
        assert_eq!(IsWindowVisible(hwnd), 0);
        SendMessageW(hwnd, tray::EVENT, 1, WM_LBUTTONUP as isize);
        assert_ne!(IsWindowVisible(hwnd), 0);
        assert!(!expanded(hwnd));
        let mut recovered = RECT::default();
        GetWindowRect(hwnd, &mut recovered);
        assert_eq!(
            (area.left, area.top, area.right),
            (recovered.left, recovered.top, recovered.right)
        );
        update(hwnd, Action::Hide);
        let mut now = Default::default();
        GetLocalTime(&mut now);
        // Check two-digit hours, alternate themes and the right-side dial.
        now.wHour = 10;
        now.wMinute = 48;
        timer::sync(Some(Action::Quiet));
        for theme in [1, 2] {
            appearance::preview(appearance::Look {
                theme,
                accent: theme,
                right: 1,
                ..Default::default()
            });
            assert!(render::show(hwnd, panel, &now));
            assert_eq!(IsWindowVisible(hwnd), 0);
        }
        appearance::preview(Default::default());
        timer::sync(Some(Action::Quiet));
        for dpi in [96, 120, 144, 168, 192, 240, 288, 384] {
            let layout = Layout {
                origin: POINT::default(),
                dpi,
                expanded: true,
            };
            assert!(render::show(hwnd, layout, &now));
            assert_eq!(IsWindowVisible(hwnd), 0);
        }
        let scaled = RENDER_PEAK.with(Cell::get);
        println!("Peak while drawing through 400% scale: {scaled} bytes");
        assert_eq!(handles(), before);
        DestroyWindow(hwnd);
        println!("Highest sampled private working set after expansion: {peak} bytes");
        assert!(peak.max(scaled) < 15_000_000);
    }
}
