use super::*;
use crate::appearance::{self, Look};
use std::{
    cell::{Cell, RefCell},
    ffi::OsString,
    os::windows::ffi::OsStringExt,
    path::Path,
};
use windows_sys::Win32::{
    Graphics::Gdi::*,
    UI::Shell::{DragFinish, DragQueryFileW},
};
thread_local! {
static WINDOW:Cell<HWND>=const{Cell::new(null_mut())};
static ISLAND:Cell<HWND>=const{Cell::new(null_mut())};
static ORIGINAL:RefCell<Look>=RefCell::default();
static UNDO:RefCell<Look>=RefCell::default();
}
const NAME: *const u16 = w!("Ember.Customize");
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn active() -> bool {
    !WINDOW.get().is_null()
}
pub fn dialog(msg: &MSG) -> bool {
    let h = WINDOW.get();
    !h.is_null() && unsafe { IsDialogMessageW(h, msg) != 0 }
}
fn refresh() {
    let island = ISLAND.get();
    unsafe {
        if !island.is_null() && IsWindowVisible(island) != 0 {
            draw(island, expanded(island));
        }
    }
    let h = WINDOW.get();
    if h.is_null() {
        return;
    }
    let a = appearance::get();
    unsafe {
        SetDlgItemTextW(
            h,
            28,
            wide(["Style   Classic", "Style   Floating", "Style   Glass"][a.style as usize])
                .as_ptr(),
        );
        SetDlgItemTextW(
            h,
            29,
            wide(["Glow   Fire", "Glow   Aurora", "Glow   Off"][a.effect as usize]).as_ptr(),
        );
    }
    let controls = [
        ("Theme", ["Dark", "Light", "Contrast"][a.theme as usize]),
        (
            "Accent",
            ["Green", "Blue", "Violet", "Ember"][a.accent as usize],
        ),
        ("Opacity", ["100%", "90%", "80%"][a.opacity as usize]),
        ("Corners", ["Round", "Soft", "Square"][a.radius as usize]),
        ("Width", ["Standard", "Wide"][a.wide as usize]),
        ("Reset appearance", ""),
        (
            "Mascot",
            ["Kitten", "Off", "Picture", "Spirit"][a.mode as usize],
        ),
        ("Side", ["Left", "Right"][a.right as usize]),
        ("Picture size", ["30", "24", "18"][a.size as usize]),
        ("Zoom", ["1x", "1.5x", "2x"][a.zoom as usize]),
        ("Crop X", ["Center", "Left", "Right"][a.x as usize]),
        ("Crop Y", ["Center", "Top", "Bottom"][a.y as usize]),
        ("Remove picture", ""),
        ("Reset mascot", ""),
        ("Undo", ""),
        ("Cancel", ""),
        ("Apply", ""),
    ];
    for (i, (title, value)) in controls.iter().enumerate() {
        let caption = if value.is_empty() {
            title.to_string()
        } else {
            format!("{title}   {value}")
        };
        unsafe {
            let child = GetDlgItem(h, 10 + i as i32);
            SetWindowTextW(child, wide(&caption).as_ptr());
            if (8..=12).contains(&i) {
                EnableWindow(
                    child,
                    if i == 12 {
                        a.art.is_some()
                    } else {
                        a.mode == 2
                    } as i32,
                );
            }
        }
    }
}
fn change(id: usize, path: Option<&Path>) {
    let h = WINDOW.get();
    let mut a = appearance::get();
    let before = a.clone();
    let cycle = |v: &mut u8| *v = (*v + 1) % 3;
    match id {
        28 => cycle(&mut a.style),
        29 => cycle(&mut a.effect),
        10 => cycle(&mut a.theme),
        11 => a.accent = (a.accent + 1) % 4,
        12 => cycle(&mut a.opacity),
        13 => cycle(&mut a.radius),
        14 => a.wide ^= 1,
        15 => {
            a.theme = 0;
            a.style = 0;
            a.effect = 0;
            a.accent = appearance::EMBER_ACCENT;
            a.opacity = 0;
            a.radius = 0;
            a.wide = 0;
        }
        16 => {
            a.mode = match a.mode {
                0 => 3,
                3 if a.art.is_some() => 2,
                3 | 2 => 1,
                _ => 0,
            }
        }
        17 => a.right ^= 1,
        18 => cycle(&mut a.size),
        19 => cycle(&mut a.zoom),
        20 => cycle(&mut a.x),
        21 => cycle(&mut a.y),
        22 => {
            a.art = None;
            a.mode = 0;
        }
        23 => {
            a = Look {
                theme: a.theme,
                style: a.style,
                effect: a.effect,
                accent: a.accent,
                opacity: a.opacity,
                radius: a.radius,
                wide: a.wide,
                ..Look::default()
            }
        }
        24 => a = UNDO.with_borrow(Clone::clone),
        25 | 2 => {
            unsafe {
                DestroyWindow(h);
            }
            return;
        }
        26 => {
            if appearance::save().is_ok() {
                ORIGINAL.replace(a);
                unsafe {
                    DestroyWindow(h);
                }
            } else {
                unsafe {
                    MessageBoxW(
                        h,
                        w!("Check write access to Local AppData and try again."),
                        w!("Cannot save Ember settings"),
                        MB_ICONERROR,
                    );
                }
            }
            return;
        }
        27 => {
            if path.and_then(|p| a.import(p)).is_none() {
                unsafe {
                    MessageBoxW(
                        h,
                        w!(
                            "Drop a PNG or WebP up to 2 MiB, 1024 pixels per side and 524288 pixels total. Try a 512 by 512 PNG if Windows cannot decode WebP."
                        ),
                        w!("Could not open this picture"),
                        MB_ICONWARNING,
                    );
                }
                return;
            }
        }
        _ => return,
    }
    UNDO.replace(before);
    appearance::preview(a);
    refresh();
}
unsafe extern "system" fn messages(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_COMMAND if wp >> 16 == 0 => change(wp, None),
            WM_DROPFILES => {
                let drop = wp as *mut _;
                let mut buf = vec![0; 32768];
                let len = DragQueryFileW(drop, 0, buf.as_mut_ptr(), buf.len() as u32);
                DragFinish(drop);
                change(
                    27,
                    Some(Path::new(&OsString::from_wide(&buf[..len as usize]))),
                );
            }
            WM_DESTROY => {
                WINDOW.set(null_mut());
                appearance::preview(ORIGINAL.take());
                UNDO.take();
                refresh();
                ISLAND.set(null_mut());
            }
            _ => return DefWindowProcW(h, msg, wp, lp),
        }
        0
    }
}
pub fn open(island: HWND) {
    unsafe {
        if !WINDOW.get().is_null() {
            SetForegroundWindow(WINDOW.get());
            return;
        }
        let instance = GetModuleHandleW(null());
        RegisterClassW(&WNDCLASSW {
            hInstance: instance,
            lpszClassName: NAME,
            lpfnWndProc: Some(messages),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: (COLOR_BTNFACE + 1) as _,
            ..Default::default()
        });
        let Some(layout) = Layout::primary(false) else {
            return;
        };
        let px = |v| layout.px(v);
        let style = WS_CAPTION | WS_SYSMENU | WS_POPUP;
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: px(396),
            bottom: px(438),
        };
        AdjustWindowRectExForDpi(&mut rect, style, 0, WS_EX_ACCEPTFILES, layout.dpi);
        let h = CreateWindowExW(
            WS_EX_ACCEPTFILES,
            NAME,
            w!("Customize Ember"),
            style,
            layout.origin.x + px(layout.logical_size().0 / 2 - 198),
            layout.origin.y + px(56),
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
        WINDOW.set(h);
        ISLAND.set(island);
        ORIGINAL.replace(appearance::get());
        UNDO.replace(appearance::get());
        let child = |id: usize, title: &str, x, y, width, height| {
            let button = id >= 10;
            let handle = CreateWindowExW(
                0,
                if button { w!("BUTTON") } else { w!("STATIC") },
                wide(title).as_ptr(),
                WS_CHILD | WS_VISIBLE | if button { WS_TABSTOP } else { 0 },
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
                handle,
                WM_SETFONT,
                GetStockObject(DEFAULT_GUI_FONT) as usize,
                1,
            );
        };
        child(
            5,
            "Appearance     /     Click a value to cycle",
            16,
            12,
            366,
            20,
        );
        child(
            6,
            "Mascot     /     Drop a PNG or WebP here to import",
            16,
            165,
            370,
            24,
        );
        for i in 0..14 {
            let row = i as i32 / 2;
            child(
                10 + i,
                "",
                16 + (i % 2) as i32 * 185,
                if i < 6 {
                    36 + row * 39
                } else {
                    192 + (row - 3) * 39
                },
                179,
                34,
            );
        }
        for i in 0..3 {
            child(24 + i, "", 16 + i as i32 * 124, 386, 116, 36);
        }
        child(28, "", 16, 351, 179, 29);
        child(29, "", 201, 351, 179, 29);
        refresh();
        ShowWindow(h, SW_SHOW);
        SetForegroundWindow(h);
        SetFocus(GetDlgItem(h, 10));
    }
}

pub fn reset() {
    let h = WINDOW.get();
    if !h.is_null() {
        unsafe {
            DestroyWindow(h);
        }
    }
    let previous = appearance::get();
    appearance::preview(Look {
        art: previous.art.clone(),
        ..Look::default()
    });
    if appearance::save().is_err() {
        unsafe {
            MessageBoxW(
                null_mut(),
                w!("Defaults are temporary. Check write access to Local AppData."),
                w!("Ember"),
                MB_ICONWARNING,
            );
        }
    }
}

#[cfg(test)]
pub fn cycles(hwnd: HWND) {
    use std::fs;
    let dir = appearance::directory().unwrap();
    fs::create_dir_all(&dir).unwrap();
    let picture = dir.join("fixture.png");
    fs::write(
        &picture,
        [
            137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1,
            8, 4, 0, 0, 0, 181, 28, 12, 2, 0, 0, 0, 11, 73, 68, 65, 84, 120, 218, 99, 100, 248, 15,
            0, 1, 5, 1, 1, 39, 24, 227, 102, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
        ],
    )
    .unwrap();
    if let Some(source) = std::env::var_os("EMBER_TEST_PNG") {
        fs::copy(source, &picture).unwrap();
    }
    let mut peak = 0;
    for i in 0..10 {
        update(hwnd, Action::Customize);
        let h = WINDOW.get();
        assert!(!h.is_null());
        let click = |id| unsafe {
            SendMessageW(h, WM_COMMAND, id, 0);
        };
        for style in [1, 2, 0] {
            click(28);
            assert_eq!(appearance::get().style, style);
            click(29);
            assert_eq!(appearance::get().effect, style);
        }
        click(16);
        assert_eq!(appearance::get().mode, 3);
        click(24);
        assert_eq!(appearance::get().mode, 0);
        click(10);
        assert_eq!(appearance::get().theme, 1);
        click(15);
        assert_eq!(appearance::get().theme, 0);
        click(24);
        assert_eq!(appearance::get().theme, 1);
        if i == 0 {
            let mut look = appearance::get();
            look.import(&picture).unwrap();
            let original = look.clone();
            fs::rename(&picture, dir.join("moved.png")).unwrap();
            assert!(look.import(&picture).is_none());
            assert_eq!(look, original);
            appearance::preview(look);
            for id in 17..=21 {
                click(id);
            }
            let expected = appearance::get();
            click(26);
            appearance::preview(Look::default());
            appearance::load();
            assert_eq!(appearance::get(), expected);
            assert_eq!(expected.mode, 2);
        } else {
            change(27, Some(&dir.join("moved.png")));
            assert_eq!(appearance::get().mode, 2);
            click(22);
            assert!(appearance::get().art.is_none());
            click(25);
            assert!(appearance::get().art.is_some());
        }
        assert!(WINDOW.get().is_null());
        peak = peak.max(crate::tests::RENDER_PEAK.get());
        reset();
    }
    println!("Settings cycles including image preview: {peak} bytes");
    assert!(peak < 15_000_000);
    appearance::preview(Look::default());
    for file in ["moved.png", "look.bin"] {
        fs::remove_file(dir.join(file)).unwrap();
    }
    fs::remove_dir(dir).unwrap();
}
