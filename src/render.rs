//! GDI draws into a temporary surface. Downsample into premultiplied
//! BGRA for Windows, then release both bitmaps until the next change.
use crate::Layout;
use std::ptr::{null, null_mut};
use windows_sys::{
    Win32::{
        Foundation::{HWND, POINT, RECT, SIZE, SYSTEMTIME},
        Globalization::{GetDateFormatEx, GetTimeFormatEx, TIME_NOSECONDS},
        Graphics::Gdi::*,
        UI::WindowsAndMessaging::*,
    },
    w,
};

const CLEAR: u32 = 0x00ff00;
const INK: u32 = 0x211f23;

struct Surface {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    pixels: *mut u32,
    width: i32,
    height: i32,
    scale: f32,
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

fn color(rgb: u32) -> u32 {
    rgb.swap_bytes() >> 8
}

fn tint(from: u32, to: u32, percent: u32) -> u32 {
    let channel = |shift: u32| {
        let a = (from >> shift) & 255;
        let b = (to >> shift) & 255;
        ((a * (100 - percent) + b * percent) / 100) << shift
    };
    channel(16) | channel(8) | channel(0)
}

impl Surface {
    fn new(width: i32, height: i32, scale: f32) -> Option<Self> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return None;
            }
            let mut bits = null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bitmap.is_null() {
                DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, bitmap);
            let surface = Self {
                dc,
                bitmap,
                old,
                pixels: bits.cast(),
                width,
                height,
                scale,
            };
            if old.is_null() {
                return None;
            }
            SelectObject(dc, GetStockObject(NULL_PEN));
            SelectObject(dc, GetStockObject(DC_BRUSH));
            SetDCBrushColor(dc, color(CLEAR));
            Rectangle(dc, 0, 0, width + 1, height + 1);
            SetBkMode(dc, TRANSPARENT as i32);
            Some(surface)
        }
    }

    fn px(&self, n: i32) -> i32 {
        (self.scale * n as f32).round() as i32
    }

    fn shape(&self, rgb: u32, x: i32, y: i32, width: i32, height: i32, radius: i32) {
        let d = self.px(radius * 2);
        unsafe {
            SetDCBrushColor(self.dc, color(rgb));
            RoundRect(
                self.dc,
                self.px(x),
                self.px(y),
                self.px(x + width) + 1,
                self.px(y + height) + 1,
                d,
                d,
            );
        }
    }

    fn polygon(&self, rgb: u32, x: i32, y: i32, coords: &[(i32, i32)]) {
        let points: Vec<_> = coords
            .iter()
            .map(|(dx, dy)| POINT {
                x: self.px(x + dx),
                y: self.px(y + dy),
            })
            .collect();
        unsafe {
            SetDCBrushColor(self.dc, color(rgb));
            Polygon(self.dc, points.as_ptr(), points.len() as i32);
        }
    }

    fn dial(
        &self,
        look: &crate::appearance::Look,
        cx: i32,
        minutes: u16,
        timer: crate::timer::Timer,
        now: u64,
    ) {
        use crate::timer::{FIVE, Timer::*};
        let (bg, fg, button, accent) = look.palette();
        let cy = 56;
        if look.theme != 2 {
            for r in (1..=38).rev() {
                let shade = tint(bg, accent, ((38 - r) * (38 - r) / 45) as u32);
                self.shape(shade, cx - r, cy - r, r * 2, r * 2, r);
            }
        }

        // One tick per minute on the clock, or per five seconds of the timer.
        let left = match timer {
            Idle => None,
            Running(end) => Some(end.saturating_sub(now)),
            Paused(ms) => Some(ms),
            Finished => Some(0),
        };
        let ticks = left.map(|ms| (ms.min(FIVE) * 60).div_ceil(FIVE));
        for i in 0..60 {
            let major = i % 5 == 0;
            let marker = timer == Idle && i == u64::from(minutes);
            let lit = match ticks {
                Some(n) => i < n || timer == Finished,
                None => marker || major,
            };
            let color_rgb = if lit {
                accent
            } else if ticks.is_none() {
                tint(bg, accent, 45)
            } else {
                tint(button, fg, 12)
            };
            let angle = std::f32::consts::TAU * i as f32 / 60.0;
            let (sin, cos) = angle.sin_cos();
            let point = |radius: f32, side: f32| POINT {
                x: ((cx as f32 + sin * radius + cos * side) * self.scale).round() as i32,
                y: ((cy as f32 - cos * radius + sin * side) * self.scale).round() as i32,
            };
            let inner = if marker {
                22.0
            } else if major || ticks.is_some() {
                28.0
            } else {
                32.0
            };
            let half = if marker {
                1.7
            } else if major {
                1.15
            } else {
                0.85
            };
            let bar = [
                point(inner, -half),
                point(37., -half),
                point(37., half),
                point(inner, half),
            ];
            unsafe {
                SetDCBrushColor(self.dc, color(color_rgb));
                Polygon(self.dc, bar.as_ptr(), 4);
            }
        }
        self.avatar(look, cx - 15, cy - 15);
    }

    fn tools(&self, fg: u32, button: u32, accent: u32) {
        use crate::Action::*;
        for (action, y, _) in crate::TOOLS {
            let hot = crate::HOVER.get() == Some(action);
            let ink = if hot { accent } else { fg };
            self.shape(
                if hot {
                    tint(button, accent, 15)
                } else {
                    button
                },
                272,
                y - 14,
                28,
                28,
                14,
            );
            match action {
                Collapse => self.polygon(
                    ink,
                    280,
                    y - 3,
                    &[(0, 5), (6, 0), (12, 5), (11, 7), (6, 3), (1, 7)],
                ),
                Customize => {
                    for (offset, knob) in [(-4, 281), (3, 287)] {
                        self.shape(ink, 279, y + offset, 14, 2, 1);
                        self.shape(ink, knob, y + offset - 2, 6, 6, 3);
                    }
                }
                Hide => {
                    self.shape(ink, 285, y - 7, 2, 9, 1);
                    self.polygon(
                        ink,
                        281,
                        y - 3,
                        &[(0, 1), (1, 0), (5, 4), (9, 0), (10, 1), (5, 7)],
                    );
                    self.shape(ink, 279, y + 5, 14, 2, 1);
                }
                _ => unreachable!(),
            }
        }
    }

    fn avatar(&self, look: &crate::appearance::Look, x: i32, y: i32) {
        if look.mode == 1 {
            return;
        }
        let Some(a) = look.art.as_ref().filter(|_| look.mode == 2) else {
            return self.mascot(x, y);
        };
        let side = [30, 24, 18][look.size as usize];
        let n = self.px(side) as usize;
        let x0 = self.px(x + (30 - side) / 2) as usize;
        let y0 = self.px(y + (30 - side) / 2) as usize;
        let crop = (a.w.min(a.h) * 2 / (2 + look.zoom as usize)).max(1);
        let start = |len: usize, pos: u8| [(len - crop) / 2, 0, len - crop][pos as usize];
        let (sx, sy) = (start(a.w, look.x), start(a.h, look.y));
        unsafe {
            GdiFlush();
            let dest =
                std::slice::from_raw_parts_mut(self.pixels, (self.width * self.height) as usize);
            for row in 0..n {
                for col in 0..n {
                    let src = 4 * ((sy + row * crop / n) * a.w + sx + col * crop / n);
                    let pixel = &mut dest[(row + y0) * self.width as usize + x0 + col];
                    let alpha = a.pixels[src + 3] as u32;
                    let mut rgb = 0;
                    for c in 0..3 {
                        let channel = (*pixel >> (8 * c)) & 255;
                        rgb |= ((a.pixels[src + c] as u32 * alpha + channel * (255 - alpha) + 127)
                            / 255)
                            << (8 * c);
                    }
                    *pixel = if rgb == CLEAR { rgb + 1 } else { rgb };
                }
            }
        }
    }
    fn mascot(&self, x: i32, y: i32) {
        self.polygon(
            0xff773f,
            x,
            y,
            &[
                (14, 0),
                (19, 4),
                (23, 10),
                (24, 15),
                (27, 11),
                (29, 18),
                (28, 23),
                (24, 28),
                (19, 30),
                (11, 30),
                (6, 28),
                (2, 24),
                (1, 18),
                (3, 10),
                (7, 15),
                (8, 10),
                (13, 5),
            ],
        );
        self.shape(0xffba63, x + 5, y + 13, 20, 15, 8);
        self.shape(INK, x + 9, y + 18, 2, 4, 1);
        self.shape(INK, x + 19, y + 18, 2, 4, 1);
        self.polygon(
            INK,
            x,
            y,
            &[(13, 22), (15, 23), (17, 22), (16, 25), (14, 25)],
        );
    }

    fn text(&self, text: &[u16], bounds: [i32; 4], font: (i32, i32), rgb: u32, align: u32) {
        let [x, y, width, height] = bounds;
        let mut rect = RECT {
            left: self.px(x),
            top: self.px(y),
            right: self.px(x + width),
            bottom: self.px(y + height),
        };
        unsafe {
            let face = CreateFontW(
                -self.px(font.0),
                0,
                0,
                0,
                font.1,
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
            let old = SelectObject(self.dc, face);
            SetTextColor(self.dc, color(rgb));
            DrawTextW(
                self.dc,
                text.as_ptr(),
                text.len() as i32,
                &mut rect,
                DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS | align,
            );
            SelectObject(self.dc, old);
            DeleteObject(face);
        }
    }

    fn finish(self, supersample: bool) -> Option<Self> {
        // At 200% and above the screen already has enough resolution.
        // Reuse the bitmap instead of allocating five pixels per output pixel.
        if !supersample {
            unsafe {
                GdiFlush();
                let pixels = std::slice::from_raw_parts_mut(
                    self.pixels,
                    (self.width * self.height) as usize,
                );
                for p in pixels {
                    *p = if *p & 0xffffff == CLEAR {
                        0
                    } else {
                        *p | 0xff000000
                    };
                }
            }
            #[cfg(test)]
            crate::tests::sample_surface();
            return Some(self);
        }
        let dest = Self::new(self.width / 2, self.height / 2, self.scale / 2.)?;
        unsafe {
            GdiFlush();
            let stride = self.width as usize;
            let src = std::slice::from_raw_parts(self.pixels, stride * self.height as usize);
            let dst =
                std::slice::from_raw_parts_mut(dest.pixels, (dest.width * dest.height) as usize);
            for (y, row) in dst.chunks_exact_mut(stride / 2).enumerate() {
                for (x, pixel) in row.iter_mut().enumerate() {
                    let i = 2 * (y * stride + x);
                    *pixel = blend([src[i], src[i + 1], src[i + stride], src[i + stride + 1]]);
                }
            }
        }
        #[cfg(test)]
        crate::tests::sample_surface();
        Some(dest)
    }
}

// Transparent pixels are also click-through in a layered window.
fn blend(samples: [u32; 4]) -> u32 {
    let (mut a, mut r, mut g, mut b) = (0u32, 0, 0, 0);
    for p in samples {
        if p & 0xffffff != CLEAR {
            a += 255;
            r += (p >> 16) & 255;
            g += (p >> 8) & 255;
            b += p & 255;
        }
    }
    ((a / 4) << 24) | ((r / 4) << 16) | ((g / 4) << 8) | (b / 4)
}

pub fn tray_icon() -> Option<HICON> {
    let canvas = Surface::new(64, 64, 2.)?;
    canvas.mascot(1, 1);
    let image = canvas.finish(true)?;
    unsafe {
        let mask = CreateBitmap(32, 32, 1, 1, null());
        let info = ICONINFO {
            fIcon: 1,
            hbmColor: image.bitmap,
            hbmMask: mask,
            ..Default::default()
        };
        let icon = CreateIconIndirect(&info);
        DeleteObject(mask);
        (!icon.is_null()).then_some(icon)
    }
}

fn label(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

pub fn show(hwnd: HWND, layout: Layout, now: &SYSTEMTIME) -> bool {
    let (w, h) = layout.logical_size();
    let size = SIZE {
        cx: layout.px(w),
        cy: layout.px(h),
    };
    let factor = if layout.dpi < 192 { 2 } else { 1 };
    let Some(canvas) = Surface::new(
        size.cx * factor,
        size.cy * factor,
        (layout.dpi * factor as u32) as f32 / 96.,
    ) else {
        return false;
    };
    let look = crate::appearance::get();
    let (bg, fg, button, accent) = look.palette();
    let r = [if layout.expanded { 42 } else { 20 }, 14, 3][look.radius as usize];
    canvas.shape(if look.theme == 2 { fg } else { bg }, 0, 0, w, h, r);
    canvas.shape(bg, 1, 1, w - 2, h - 2, r - 1);
    let mut time = [0u16; 80];
    let len =
        unsafe { GetTimeFormatEx(null(), TIME_NOSECONDS, now, null(), time.as_mut_ptr(), 80) };
    let time = &time[..(len - 1).max(0) as usize];
    use crate::timer::{self, Timer::*};
    let state = timer::current();
    let t = timer::now();
    let countdown = state.countdown(t);

    let muted = match look.theme {
        0 => 0xb1b1b6,
        1 => 0x635958,
        _ => fg,
    };

    let hover = crate::HOVER.get();
    if layout.expanded {
        let dial = look.mode != 1 || state.timer != Idle;
        let left = if dial && look.right == 0 { 106 } else { 20 };
        let space = if dial { 155 } else { 239 };
        if dial {
            canvas.dial(
                &look,
                if look.right == 1 { 222 } else { 57 },
                now.wMinute,
                state.timer,
                t,
            );
        }
        canvas.tools(fg, button, accent);
        let mut date = [0; 128];
        let len = unsafe {
            GetDateFormatEx(
                null(),
                0,
                now,
                w!("ddd, MMM d"),
                date.as_mut_ptr(),
                128,
                null(),
            )
        };

        let tool = crate::TOOLS.iter().find(|(a, _, _)| Some(*a) == hover);
        let header = if let Some((_, _, name)) = tool {
            label(name)
        } else if state.unsaved {
            label("Not saved")
        } else if matches!(state.timer, Paused(_)) {
            label("Timer paused")
        } else if state.timer != Idle {
            time.to_vec()
        } else {
            date[..(len - 1).max(0) as usize].to_vec()
        };
        canvas.text(
            &header,
            [left + 2, 19, space, 24],
            (16, 600),
            accent,
            DT_LEFT,
        );
        let status = match state.timer {
            Finished => label("Time is up"),
            _ => countdown
                .as_deref()
                .map(label)
                .unwrap_or_else(|| time.to_vec()),
        };
        // Keep the locale-provided clock. Give numeric time more weight than AM/PM.
        let suffix = status.split_last_chunk::<2>().filter(|(_, pair)| {
            state.timer == Idle && [*b"AM", *b"PM"].iter().any(|s| s.map(u16::from) == **pair)
        });
        if let Some((digits, period)) = suffix {
            let end = digits
                .iter()
                .rposition(|c| (u16::from(b'0')..=u16::from(b'9')).contains(c))
                .map_or(digits.len(), |i| i + 1);
            let width = if end < 5 { 90 } else { 110 };
            canvas.text(
                &digits[..end],
                [left, 37, width, 55],
                (42, 600),
                fg,
                DT_LEFT,
            );
            canvas.text(period, [left + width, 59, 39, 26], (19, 600), fg, DT_LEFT);
        } else {
            let font = match status.len() {
                0..=5 => 44,
                6..=7 => 35,
                8..=10 => 30,
                _ => 22,
            };
            canvas.text(&status, [left, 37, space, 55], (font, 600), fg, DT_LEFT);
        }
        let (primary, secondary) = match state.timer {
            Idle => ("Start 5 min", ""),
            Running(_) => ("Pause", "Cancel"),
            Paused(_) => ("Resume", "Cancel"),
            Finished => ("Restart", "Dismiss"),
        };
        let idle = secondary.is_empty();
        let width = crate::primary_end() - 20;
        canvas.shape(
            if hover == Some(crate::Action::Primary) {
                tint(accent, fg, 20)
            } else {
                accent
            },
            20,
            106,
            width,
            36,
            18,
        );
        if idle {
            canvas.polygon(bg, 62, 118, &[(0, 0), (10, 6), (0, 12)]);
        }
        canvas.text(
            &label(primary),
            [if idle { 29 } else { 20 }, 106, width, 36],
            (15, 700),
            bg,
            DT_CENTER,
        );
        if !idle {
            canvas.shape(
                if hover == Some(crate::Action::Clear) {
                    tint(button, fg, 14)
                } else {
                    button
                },
                122,
                106,
                82,
                36,
                18,
            );
            canvas.text(
                &label(secondary),
                [122, 106, 82, 36],
                (14, 600),
                fg,
                DT_CENTER,
            );
        }
        let quiet_fill = if hover == Some(crate::Action::Quiet) {
            tint(button, fg, 14)
        } else {
            button
        };
        canvas.shape(quiet_fill, 211, 106, 89, 36, 18);
        let moon = if state.quiet { accent } else { muted };
        let moon_x = if state.quiet { 220 } else { 226 };
        canvas.shape(moon, moon_x, 117, 14, 14, 7);
        canvas.shape(quiet_fill, moon_x + 5, 114, 12, 12, 6);
        canvas.text(
            &label(if state.quiet { "Quiet on" } else { "Quiet" }),
            [240, 106, 54, 36],
            (13, 600),
            if state.quiet { accent } else { fg },
            DT_CENTER,
        );
    } else {
        canvas.avatar(&look, if look.right == 1 { w - 56 } else { 11 }, 5);
        let value = if state.alert(t) {
            label("Time is up")
        } else if let Some(value) = countdown {
            if matches!(state.timer, Paused(_)) {
                label(&format!("Ⅱ {value}"))
            } else {
                label(&value)
            }
        } else {
            time.to_vec()
        };
        canvas.text(
            &value,
            if look.mode == 1 {
                [12, 0, w - 40, 40]
            } else if look.right == 1 {
                [12, 0, w - 70, 40]
            } else {
                [42, 0, w - 68, 40]
            },
            (16, 600),
            if state.alert(t) || matches!(state.timer, Running(_) | Paused(_)) {
                accent
            } else {
                fg
            },
            DT_CENTER,
        );
        canvas.polygon(
            accent,
            w - 23,
            17,
            &[(0, 1), (1, 0), (5, 4), (9, 0), (10, 1), (5, 6)],
        );
    }
    let Some(frame) = canvas.finish(factor == 2) else {
        return false;
    };
    #[cfg(test)]
    if std::env::var_os("EMBER_PREVIEW").is_some() && layout.origin.y > 0 {
        tests::save_preview(&frame, layout.expanded);
    }
    let blend = BLENDFUNCTION {
        BlendOp: 0,
        BlendFlags: 0,
        SourceConstantAlpha: [255, 230, 204][look.opacity as usize],
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    unsafe {
        UpdateLayeredWindow(
            hwnd,
            null_mut(),
            &layout.origin,
            &size,
            frame.dc,
            &POINT::default(),
            0,
            &blend,
            ULW_ALPHA,
        ) != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // Optional renderer snapshots for machines where a tool window is
    // excluded from screen capture. Only writes pixels owned by this app.
    pub(super) fn save_preview(frame: &Surface, expanded: bool) {
        let name = match (expanded, crate::timer::current().timer) {
            (true, _) if crate::appearance::get().theme == 1 => "light",
            (true, _) if crate::appearance::get().theme == 2 => "contrast",
            (true, _) if crate::HOVER.get().is_some() => "hover",
            (true, crate::timer::Timer::Running(_)) => "running",
            (true, crate::timer::Timer::Paused(_)) => "paused",
            (true, crate::timer::Timer::Finished) => "finished",
            (true, _) => "panel",
            _ => "pill",
        };
        let length = frame.width * frame.height * 4;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"BM");
        for field in [
            54 + length,
            0,
            54,
            40,
            frame.width,
            -frame.height,
            (32 << 16) | 1,
            0,
            length,
            0,
            0,
            0,
            0,
        ] {
            bytes.extend(field.to_le_bytes());
        }
        unsafe {
            bytes.extend_from_slice(std::slice::from_raw_parts(
                frame.pixels.cast::<u8>(),
                length as usize,
            ));
        }
        std::fs::write(format!("target/{name}.bmp"), bytes).unwrap();
    }
    #[test]
    fn transparent_corners_and_premultiplied_edges() {
        assert_eq!(blend([CLEAR; 4]), 0);
        assert_eq!(blend([INK; 4]), 0xff211f23);
        assert_eq!(blend([0xffffff, CLEAR, CLEAR, 0xffffff]), 0x7f7f7f7f);
    }
}
