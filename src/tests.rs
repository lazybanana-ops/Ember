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
                if !expanded {
                    let x = layout.origin.x;
                    assert!(layout.at_top_edge(POINT { x, y: 0 }));
                    assert!(layout.at_top_edge(POINT {
                        x: x + layout.px(w) - 1,
                        y: layout.px(4) - 1
                    }));
                    assert!(!layout.at_top_edge(POINT { x: x - 1, y: 0 }));
                    assert!(!layout.at_top_edge(POINT {
                        x: x + layout.px(w),
                        y: 0
                    }));
                    assert!(!layout.at_top_edge(POINT { x, y: -1 }));
                    assert!(!layout.at_top_edge(POINT { x, y: layout.px(4) }));
                }
                if expanded {
                    assert_eq!(
                        layout.click(layout.px(80), layout.px(158)),
                        Some(Action::Customize)
                    );
                    assert_eq!(
                        layout.click(layout.px(175), layout.px(120)),
                        Some(Action::Activity(hub::Cmd::Switch(hub::Page::Presets)))
                    );
                    assert_eq!(
                        layout.click(layout.px(312), layout.px(120)),
                        Some(Action::Quiet)
                    );
                    assert_eq!(
                        layout.click(layout.px(359), layout.px(158)),
                        Some(Action::Hide)
                    );
                    assert_eq!(
                        layout.click(layout.px(392), layout.px(22)),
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
        let center = WindowFromPoint(POINT {
            x: (area.left + area.right) / 2,
            y: (area.top + area.bottom) / 2,
        });
        let mut name = [0; 128];
        let count = GetClassNameW(center, name.as_mut_ptr(), name.len() as i32);
        if String::from_utf16_lossy(&name[..count as usize]) == "LockScreenBackstopFrame" {
            println!("Desktop locked. Only pixel mask and direct window messages can be tested.");
        } else {
            assert_eq!(center, hwnd);
            for x in [area.left, area.right - 1] {
                for y in [area.top + (area.bottom - area.top) / 3, area.bottom - 1] {
                    assert_ne!(WindowFromPoint(POINT { x, y }), hwnd);
                }
            }
        }
        assert_ne!(GetForegroundWindow(), hwnd);
        assert_eq!(
            SendMessageW(hwnd, WM_MOUSEACTIVATE, 0, 0),
            MA_NOACTIVATE as isize
        );
        assert!(tray::add(hwnd));
        exercise_auto_hide(hwnd);
        settings::cycles(hwnd);
        SendMessageW(hwnd, WM_HOTKEY, 2, 0);
        assert!(expanded(hwnd));
        let panel = Layout::primary(true).unwrap();
        exercise_tabs(hwnd, panel);
        let sliders = panel.px(80) | (panel.px(158) << 16);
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
        assert_eq!(panel.click(panel.px(119), panel.px(96)), None);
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
        motion::test_animate(hwnd, true);
        motion::point(hwnd, Some((15, 8)));
        for _ in 0..7 {
            motion::test_step(hwnd);
        }
        assert!(motion::pose().smile > 0.8 && motion::pose().gaze.0 < 0.);
        for _ in 0..10 {
            SendMessageW(hwnd, WM_LBUTTONUP, 0, 0);
            assert!(expanded(hwnd));
            assert!(motion::moving());
            while motion::moving() {
                motion::test_step(hwnd);
            }
            assert_ne!(GetForegroundWindow(), hwnd);
            peak = peak.max(memory());
            SendMessageW(hwnd, WM_HOTKEY, ESCAPE as usize, 0);
            assert!(!expanded(hwnd));
            assert!(motion::moving());
            while motion::moving() {
                motion::test_step(hwnd);
            }
        }
        motion::test_animate(hwnd, false);
        assert_eq!(handles(), before, "Repeated redraws leaked GDI handles");
        let during = RENDER_PEAK.with(Cell::get);
        println!("Peak while drawing at current scale: {during} bytes");
        update(hwnd, Action::Expand);
        let panel = Layout::primary(true).unwrap();
        let point = panel.px(359) | (panel.px(158) << 16);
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

fn exercise_auto_hide(hwnd: HWND) {
    let layout = Layout::primary(false).unwrap();
    let top = POINT {
        x: layout.origin.x + layout.px(layout.logical_size().0 / 2),
        y: 0,
    };
    let away = POINT {
        x: top.x,
        y: layout.origin.y + layout.px(200),
    };
    let visible = || unsafe { IsWindowVisible(hwnd) != 0 };

    assert!(auto_hide::enabled());
    auto_hide::check(hwnd, away);
    assert!(!visible() && auto_hide::sleeping());
    auto_hide::check(hwnd, away);
    assert!(!visible());
    auto_hide::check(hwnd, top);
    assert!(visible() && !expanded(hwnd) && !auto_hide::sleeping());
    auto_hide::check(hwnd, top);
    assert!(visible());
    update(hwnd, Action::Expand);
    auto_hide::check(hwnd, away);
    assert!(visible() && expanded(hwnd));

    update(hwnd, Action::Primary);
    update(hwnd, Action::Collapse);
    auto_hide::check(hwnd, away);
    assert!(visible());
    update(hwnd, Action::Primary);
    update(hwnd, Action::Collapse);
    auto_hide::check(hwnd, away);
    assert!(visible());
    update(hwnd, Action::Clear);
    update(hwnd, Action::Collapse);
    auto_hide::check(hwnd, away);
    assert!(auto_hide::sleeping());

    auto_hide::toggle(hwnd);
    auto_hide::load();
    auto_hide::check(hwnd, away);
    assert!(visible() && !auto_hide::enabled());
    auto_hide::toggle(hwnd);
    auto_hide::load();
    auto_hide::check(hwnd, away);
    assert!(auto_hide::sleeping());
    std::fs::remove_file(appearance::directory().unwrap().join("auto-hide.txt")).unwrap();

    timer::expire_for_test();
    unsafe { SendMessageW(hwnd, WM_TIMER, MINUTE, 0) };
    assert!(visible() && timer::current().alert(timer::now()));
    auto_hide::check(hwnd, away);
    assert!(visible());
    timer::sync(Some(Action::Clear));
    auto_hide::check(hwnd, away);
    assert!(auto_hide::sleeping());
    update(hwnd, Action::Hide);
    auto_hide::check(hwnd, top);
    assert!(!visible() && !auto_hide::sleeping());
    update(hwnd, Action::Collapse);
}

fn exercise_tabs(hwnd: HWND, panel: Layout) {
    use hub::{Cmd, Page};
    let click = |x, y| unsafe {
        SendMessageW(
            hwnd,
            WM_LBUTTONUP,
            0,
            (panel.px(x) | (panel.px(y) << 16)) as isize,
        );
    };
    click(185, 126);
    assert_eq!(hub::page(), Page::Presets);
    click(165, 115);
    assert_eq!(timer::current().minutes(), 25);
    click(186, 123);
    click(250, 64);
    assert_eq!(timer::current().minutes(), 5);
    click(170, 159);
    assert_eq!(hub::page(), Page::Widgets);
    click(164, 115);
    assert_eq!(hub::read(|h| h.data.cups), 1);
    click(86, 117);
    click(86, 60);
    assert_eq!(hub::read(|h| h.data.widgets[0]), 2);
    click(86, 60);
    click(82, 104);
    assert_eq!(hub::page(), Page::Calendar);
    click(86, 95);
    assert_eq!(hub::page(), Page::Widgets);
    for _ in 0..7 {
        click(88, 59);
    }
    assert_eq!(hub::read(|h| h.data.widgets[0]), 10);
    click(88, 100);
    assert_eq!(hub::page(), Page::Today);
    click(170, 159);
    click(88, 59);
    click(190, 157);
    assert_eq!(hub::page(), Page::Tasks);
    click(345, 25);
    tasks::test_save();
    assert_eq!(hub::read(|h| h.data.tasks.len()), 1);
    click(190, 58);
    assert!(hub::read(|h| h.data.tasks[0].done));
    click(190, 58);
    click(230, 158);
    let file = std::env::current_dir().unwrap().join("README.md");
    for _ in 0..2 {
        let drop = shelf::file_drop(&file).unwrap();
        unsafe {
            SendMessageW(hwnd, WM_DROPFILES, drop as usize, 0);
        }
    }
    assert_eq!(hub::read(|h| h.data.files.len()), 1);
    assert_eq!(hub::read(|h| h.data.files[0].clone()), file);
    assert_eq!(
        panel.click(panel.px(229), panel.px(55)),
        Some(Action::Activity(Cmd::Copy(0)))
    );
    click(210, 158);
    assert_eq!(hub::page(), Page::Music);
    for _ in 0..100 {
        sample_surface();
        if media::refresh() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    println!("Music session detected: {}", media::track().active);
    draw(hwnd, true);
    click(230, 159);
    click(370, 55);
    assert_eq!(hub::read(|h| h.data.files.len()), 0);
    assert!(file.exists());
    click(250, 159);
    assert_eq!(hub::page(), Page::Today);
    click(192, 90);
    assert_eq!(hub::page(), Page::Calendar);
    click(87, 94);
    assert_eq!(hub::page(), Page::Today);
    click(270, 159);
    assert_eq!(hub::page(), Page::Clipboard);
    click(290, 159);
    assert_eq!(hub::page(), Page::Ask);
    ask::test_math(hwnd);
    click(150, 160);
    assert_eq!(hub::page(), Page::Timer);
    assert!(extras::read(|e| e.answer.is_empty()));
    let sample = "Paris 🥐 日本語 ".repeat(24);
    let pages = render::text_pages(&sample, true);
    assert!(pages.len() > 1);
    assert_eq!(pages.concat().replace('\n', ""), sample);
}
