//! Use the island's drawing surface for dialogs, keeping native text input and keyboard controls.
use super::*;
use crate::{GetFocus, GetModuleHandleW, LRESULT, SetFocus, appearance};
use std::cell::RefCell;
use windows_sys::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_DISABLED, ODS_FOCUS, ODS_SELECTED};

#[derive(Clone, Copy)]
pub struct Window {
    pub h: HWND,
    pub dpi: u32,
    font: HFONT,
}

thread_local! { static WINDOWS: RefCell<Vec<Window>> = const {RefCell::new(Vec::new())}; }

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

impl Window {
    pub fn new(
        class: *const u16,
        proc: WNDPROC,
        title: &str,
        owner: HWND,
        width: i32,
        height: i32,
    ) -> Option<Self> {
        let embedded = !owner.is_null();
        let layout = Layout::primary(embedded)?;
        unsafe {
            let mut monitor = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(
                MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY),
                &mut monitor,
            ) == 0
            {
                return None;
            }
            let a = monitor.rcWork;
            let dpi = if embedded {
                layout.dpi
            } else {
                let fit = ((a.right - a.left) * 96 / (width + 12))
                    .min((a.bottom - a.top) * 96 / (height + 60));
                layout.dpi.min(fit.max(1) as u32)
            };
            let px = |n| (n * dpi as i32 + 48) / 96;
            let (x, y) = if embedded {
                (layout.origin.x + px(33), layout.origin.y + px(43))
            } else {
                (a.left + (a.right - a.left - px(width)) / 2, a.top + px(50))
            };
            let instance = GetModuleHandleW(null());
            RegisterClassW(&WNDCLASSW {
                hInstance: instance,
                lpszClassName: class,
                lpfnWndProc: proc,
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                ..Default::default()
            });
            let h = CreateWindowExW(
                WS_EX_TOOLWINDOW | if embedded { WS_EX_TOPMOST } else { 0 },
                class,
                wide(title).as_ptr(),
                WS_POPUP | WS_CLIPCHILDREN,
                x,
                y,
                px(width),
                px(height),
                owner,
                null_mut(),
                instance,
                null(),
            );
            if h.is_null() {
                return None;
            }
            let font = CreateFontW(
                -px(14),
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                0,
                0,
                ANTIALIASED_QUALITY as u32,
                0,
                w!("Segoe UI"),
            );
            let win = Self { h, dpi, font };
            WINDOWS.with_borrow_mut(|v| v.push(win));
            let d = px(if embedded { 30 } else { 44 });
            let region = CreateRoundRectRgn(0, 0, px(width) + 1, px(height) + 1, d, d);
            if SetWindowRgn(h, region, 0) == 0 {
                DeleteObject(region);
            }
            Some(win)
        }
    }

    fn child(
        self,
        id: i32,
        class: *const u16,
        title: &str,
        [x, y, w, h]: [i32; 4],
        extra: u32,
    ) -> HWND {
        let px = |n| (n * self.dpi as i32 + 48) / 96;
        unsafe {
            let c = CreateWindowExW(
                0,
                class,
                wide(title).as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | extra,
                px(x),
                px(y),
                px(x + w) - px(x),
                px(y + h) - px(y),
                self.h,
                id as _,
                GetModuleHandleW(null()),
                null(),
            );
            SendMessageW(c, WM_SETFONT, self.font as usize, 0);
            c
        }
    }
    pub fn button(self, id: i32, caption: &str, b: [i32; 4]) {
        self.child(id, w!("BUTTON"), caption, b, BS_OWNERDRAW as u32);
    }
    pub fn edit(self, id: i32, value: &str, [x, y, w, h]: [i32; 4], limit: usize, multi: bool) {
        let inset = if multi { 8 } else { (h - 20) / 2 };
        let flags = if multi {
            ES_MULTILINE | ES_AUTOVSCROLL
        } else {
            ES_AUTOHSCROLL
        };
        let edit = self.child(
            id,
            w!("EDIT"),
            value,
            [x + 11, y + inset, w - 22, h - 2 * inset],
            flags as u32,
        );
        unsafe {
            SendMessageW(edit, 0x00c5, limit, 0);
        }
    }
    pub fn show(self, focus: i32) {
        unsafe {
            ShowWindow(self.h, SW_SHOW);
            SetForegroundWindow(self.h);
            SetFocus(GetDlgItem(self.h, focus));
        }
    }
}
pub fn owns(h: HWND, msg: &MSG) -> bool {
    !h.is_null() && (msg.hwnd == h || unsafe { IsChild(h, msg.hwnd) != 0 })
}
pub fn repaint(h: HWND) {
    unsafe {
        RedrawWindow(h, null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
    }
}

pub struct Canvas {
    s: Surface,
    pub bg: u32,
    pub fg: u32,
    pub muted: u32,
    pub card: u32,
    pub accent: u32,
    pub w: i32,
    pub h: i32,
}

impl Canvas {
    pub fn draw(dc: HDC, rect: RECT, dpi: u32, paint: impl FnOnce(&Self)) {
        let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
        if w <= 0 || h <= 0 {
            return;
        }
        let scale = dpi.max(1) as f32 / 96.;
        let f = if scale < 1.75 && w * h < 400_000 {
            2
        } else {
            1
        };
        let Some(s) = Surface::new(w * f, h * f, scale * f as f32) else {
            return;
        };
        let look = appearance::get();
        let (base, fg, card, accent) = look.palette();
        let bg = if look.theme == 0 { 0x08090b } else { base };
        let c = Self {
            s,
            bg,
            fg,
            card,
            accent,
            muted: tint(bg, fg, 68),
            w: (w as f32 / scale).round() as i32,
            h: (h as f32 / scale).round() as i32,
        };
        c.fill(bg);
        paint(&c);
        if let Some(frame) = c.s.finish(f == 2) {
            unsafe {
                BitBlt(dc, rect.left, rect.top, w, h, frame.dc, 0, 0, SRCCOPY);
            }
        }
    }
    pub fn fill(&self, color: u32) {
        self.shape(color, [0, 0, self.w + 2, self.h + 2], 0);
    }
    pub fn shape(&self, color: u32, [x, y, w, h]: [i32; 4], r: i32) {
        self.s.shape(color, x, y, w, h, r);
    }
    pub fn text(&self, value: &str, b: [i32; 4], size: i32, weight: i32, color: u32, align: u32) {
        self.s.text(&label(value), b, (size, weight), color, align);
    }
    pub fn icon(&self, code: u16, b: [i32; 4], size: i32, color: u32) {
        self.s.draw_font(
            &[code],
            b,
            (size, 400),
            color,
            DT_CENTER | DT_SINGLELINE | DT_VCENTER,
            w!("Segoe MDL2 Assets"),
        );
    }
    pub fn header(&self, icon: u16, title: &str) {
        self.icon(icon, [20, 14, 24, 30], 18, self.accent);
        self.text(title, [54, 12, self.w - 116, 34], 19, 600, self.fg, DT_LEFT);
    }
    pub fn line(&self, y: i32) {
        self.shape(tint(self.bg, self.fg, 15), [22, y, self.w - 44, 1], 0);
    }
    pub fn field(&self, h: HWND, id: i32, [x, y, w, height]: [i32; 4]) {
        let focused = unsafe { GetFocus() == GetDlgItem(h, id) };
        self.shape(
            if focused {
                self.accent
            } else {
                tint(self.bg, self.fg, 18)
            },
            [x, y, w, height],
            11,
        );
        self.shape(self.card, [x + 1, y + 1, w - 2, height - 2], 10);
    }
}

fn button(item: &DRAWITEMSTRUCT, dpi: u32) {
    let id = item.CtlID as i32;
    let mut caption = [0u16; 100];
    let n = unsafe { GetWindowTextW(item.hwndItem, caption.as_mut_ptr(), 100) };
    let title = String::from_utf16_lossy(&caption[..n as usize]);
    let disabled = item.itemState & ODS_DISABLED != 0;
    let pressed = item.itemState & ODS_SELECTED != 0;
    let focus = item.itemState & ODS_FOCUS != 0;
    Canvas::draw(item.hDC, item.rcItem, dpi, |c| {
        let segment = crate::settings::choice(id);
        let selected = segment.is_some_and(|(selected, _)| selected);
        let primary = id == 1 && !disabled;
        let mut fill = if primary {
            c.accent
        } else if selected {
            tint(c.card, c.fg, 20)
        } else {
            c.card
        };
        if pressed {
            fill = tint(fill, if primary { c.bg } else { c.fg }, 18);
        }
        let ink = if disabled {
            tint(c.bg, c.fg, 43)
        } else if primary {
            c.bg
        } else if selected || segment.is_none() {
            c.fg
        } else {
            c.muted
        };
        if segment.is_some() {
            c.fill(c.card);
        }
        let r = if segment.is_some() { 8 } else { c.h / 2 };
        if focus {
            c.shape(if primary { c.fg } else { c.accent }, [0, 0, c.w, c.h], r);
        }
        let p = if focus { 2 } else { 0 };
        c.shape(fill, [p, p, c.w - 2 * p, c.h - 2 * p], r);
        if id == CLOSE {
            c.icon(0xe711, [0, 0, c.w, c.h], 11, ink);
        } else if let Some((_, Some(swatch))) = segment {
            c.shape(swatch, [8, c.h / 2 - 5, 10, 10], 5);
            c.text(&title, [19, 0, c.w - 22, c.h], 12, 500, ink, DT_CENTER);
        } else {
            c.text(
                &title,
                [2, 0, c.w - 4, c.h],
                if segment.is_some() { 12 } else { 13 },
                if selected || primary { 600 } else { 500 },
                ink,
                DT_CENTER,
            );
        }
    });
}
pub const CLOSE: i32 = 90;
// The edit itself is inset to leave space for the rounded focus ring.
// Clicking the padding should focus the same field as clicking its text.
pub fn focus_field(h: HWND, lp: isize, id: i32, [x, y, w, height]: [i32; 4]) -> bool {
    let Some(dpi) = WINDOWS.with_borrow(|v| v.iter().find(|win| win.h == h).map(|win| win.dpi))
    else {
        return false;
    };
    let unit = |v: i16| (v as i32 * 96 + 47) / dpi as i32;
    if (x..x + w).contains(&unit(lp as i16)) && (y..y + height).contains(&unit((lp >> 16) as i16)) {
        unsafe {
            SetFocus(GetDlgItem(h, id));
        }
        return true;
    }
    false
}
pub fn handle(
    h: HWND,
    msg: u32,
    wp: usize,
    lp: isize,
    paint: impl FnOnce(&Canvas),
) -> Option<LRESULT> {
    let win = WINDOWS.with_borrow(|v| v.iter().find(|w| w.h == h).copied())?;
    unsafe {
        match msg {
            WM_PAINT | WM_PRINTCLIENT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = if msg == WM_PAINT {
                    BeginPaint(h, &mut ps)
                } else {
                    wp as HDC
                };
                let mut rect = RECT::default();
                GetClientRect(h, &mut rect);
                Canvas::draw(dc, rect, win.dpi, paint);
                if msg == WM_PAINT {
                    EndPaint(h, &ps);
                }
                Some(0)
            }
            WM_ERASEBKGND => Some(1),
            WM_LBUTTONDOWN
                if GetWindow(h, GW_OWNER).is_null()
                    && ((lp >> 16) as i16 as i32) * 96 < 52 * win.dpi as i32 =>
            {
                SendMessageW(
                    h,
                    WM_NCLBUTTONDOWN,
                    HTCAPTION as usize,
                    GetMessagePos() as isize,
                );
                Some(0)
            }
            WM_COMMAND if wp == CLOSE as usize => {
                PostMessageW(h, WM_CLOSE, 0, 0);
                Some(0)
            }
            WM_COMMAND if matches!(wp >> 16, 0x100 | 0x200) => {
                InvalidateRect(h, null(), 0);
                None
            }
            WM_CTLCOLOREDIT => {
                let (_, fg, card, _) = appearance::get().palette();
                SetTextColor(wp as HDC, color(fg));
                SetBkColor(wp as HDC, color(card));
                SetDCBrushColor(wp as HDC, color(card));
                Some(GetStockObject(DC_BRUSH) as isize)
            }
            WM_DRAWITEM if lp != 0 => {
                button(&*(lp as *const DRAWITEMSTRUCT), win.dpi);
                Some(1)
            }
            WM_NCDESTROY => {
                WINDOWS.with_borrow_mut(|v| {
                    if let Some(i) = v.iter().position(|w| w.h == h) {
                        DeleteObject(v.remove(i).font);
                    }
                });
                None
            }
            _ => None,
        }
    }
}
