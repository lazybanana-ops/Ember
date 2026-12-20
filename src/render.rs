//! GDI draws into a temporary surface. Downsample into premultiplied
//! BGRA for Windows, then release both bitmaps until the next change.
use crate::Layout;
mod fire;
mod pages;
pub(crate) const ART_SIDE: usize = 224;
const SPIRIT: &[u8; ART_SIDE * ART_SIDE * 4] = include_bytes!("../assets/ember-spirit.bgra");
mod transition;
use std::ptr::{null, null_mut};
pub use transition::{prepare_transition, release_transition, transition};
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

    // The transparent shoulder cutouts let clicks pass through to nearby tabs.
    fn notch(&self, look: &crate::appearance::Look, w: i32, h: i32, expanded: bool) {
        let (bg, fg, _, _) = look.palette();
        let amount = if expanded {
            1.
        } else {
            ((h - 30) as f32 / 170.).clamp(0., 1.)
        };
        let edge = 10 + (6. * amount).round() as i32;
        let i = look.radius as usize;
        let radius = [14, 8, 3][i] + ([14., 8., 1.][i] * amount).round() as i32;
        if look.style == 1 {
            self.shape(bg, edge, 0, w - 2 * edge, h, radius);
        } else {
            self.shape(
                if look.theme == 2 { fg } else { bg },
                edge,
                0,
                w - 2 * edge,
                h,
                radius,
            );
            self.shape(bg, edge, 0, w - 2 * edge, radius + 2, 0);
            if look.theme == 2 {
                self.shape(bg, edge + 1, 1, w - 2 * edge - 2, h - 2, radius - 1);
            }
            self.shape(bg, 0, 0, w, edge, 0);
            self.shape(CLEAR, -edge, 0, edge * 2, edge * 2, edge);
            self.shape(CLEAR, w - edge, 0, edge * 2, edge * 2, edge);
        }
        // A quiet reflection on the black shell, clipped to its existing mask.
        if expanded && look.style != 2 && look.theme == 0 {
            unsafe {
                GdiFlush();
                let pixels = std::slice::from_raw_parts_mut(
                    self.pixels,
                    (self.width * self.height) as usize,
                );
                for (y, row) in pixels.chunks_exact_mut(self.width as usize).enumerate() {
                    let v = (y as f32 / self.scale - 55.) / 152.;
                    for (x, pixel) in row.iter_mut().take(self.px(374) as usize).enumerate() {
                        if *pixel & 0xffffff == CLEAR {
                            continue;
                        }
                        let u = (x as f32 / self.scale - 70.) / 304.;
                        let light = (1. - u * u - v * v).max(0.).powi(2);
                        *pixel = tint(0, 0x0c1720, (100. * light) as u32);
                    }
                }
            }
        }
        if look.style == 2 && look.theme == 0 {
            for i in 0..12 {
                self.shape(
                    tint(0x434854, 0x20222b, i * 8),
                    edge + i as i32,
                    i as i32,
                    w - edge * 2 - 2 * i as i32,
                    h - 2 * i as i32,
                    radius,
                );
            }
        }
    }

    fn compact(&self, look: &crate::appearance::Look, w: i32, time: &[u16]) {
        use crate::timer::{self, Timer::*};
        let state = timer::current();
        let t = timer::now();
        let (_, fg, _, accent) = look.palette();
        let notice = crate::hub::read(|h| h.notice().map(label));
        let face = fire::eyes(look);
        fire::paint(self, look, crate::motion::pose(), face);
        if face {
            return;
        }
        let value = if state.alert(t) {
            label("Time is up")
        } else if let Some(msg) = notice {
            msg
        } else if let Some(count) = state.countdown(t) {
            if matches!(state.timer, Paused(_)) {
                label(&format!("Ⅱ  {count}"))
            } else {
                label(&count)
            }
        } else {
            time.to_vec()
        };
        let mut bounds = [15, 0, w - 30, 29];
        if look.mode >= 2 {
            self.avatar(look, if look.right == 1 { w - 49 } else { 19 }, 0);
            bounds = [if look.right == 1 { 14 } else { 48 }, 0, w - 62, 29];
        }
        self.text(
            &value,
            bounds,
            (14, 600),
            if state.alert(t) { accent } else { fg },
            DT_CENTER,
        );
    }

    fn avatar(&self, look: &crate::appearance::Look, x: i32, y: i32) {
        if look.mode == 1 {
            return;
        }
        let Some(a) = look.art.as_ref().filter(|_| look.mode == 2) else {
            return self.mascot(x, y);
        };
        let side = [30, 24, 18][look.size as usize];
        self.picture(look, a, x + (30 - side) / 2, y + (30 - side) / 2, side);
    }
    fn picture(
        &self,
        look: &crate::appearance::Look,
        a: &crate::appearance::Art,
        x: i32,
        y: i32,
        side: i32,
    ) {
        let n = self.px(side) as usize;
        let x0 = self.px(x) as usize;
        let y0 = self.px(y) as usize;
        if x0 + n > self.width as usize || y0 + n > self.height as usize {
            return;
        }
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
        self.artwork(SPIRIT, x, y, 30, 0);
    }

    fn artwork(&self, art: &[u8], x: i32, y: i32, side: i32, radius: i32) {
        let size = self.px(side) as usize;
        let r = self.px(radius) as usize;
        let (left, top) = (self.px(x) as usize, self.px(y) as usize);
        if left + size > self.width as usize || top + size > self.height as usize {
            return;
        }
        unsafe {
            GdiFlush();
            let pixels =
                std::slice::from_raw_parts_mut(self.pixels, (self.width * self.height) as usize);
            for row in 0..size {
                for col in 0..size {
                    let dx = r.saturating_sub(col.min(size - col - 1));
                    let dy = r.saturating_sub(row.min(size - row - 1));
                    if dx * dx + dy * dy > r * r {
                        continue;
                    }
                    let sample = |v| (v * ART_SIDE + ART_SIDE / 2) / size;
                    let i = 4 * (sample(row) * ART_SIDE + sample(col));
                    let alpha = u32::from(art[i + 3]);
                    if alpha == 0 {
                        continue;
                    }
                    let dst = &mut pixels[(top + row) * self.width as usize + left + col];
                    let mut rgb = 0;
                    for c in 0..3 {
                        let old = (*dst >> (8 * c)) & 255;
                        rgb |= ((u32::from(art[i + c]) * alpha + old * (255 - alpha) + 127) / 255)
                            << (8 * c);
                    }
                    *dst = if rgb == CLEAR { rgb + 1 } else { rgb };
                }
            }
        }
    }

    fn text(&self, text: &[u16], bounds: [i32; 4], font: (i32, i32), rgb: u32, align: u32) {
        self.draw_text(text, bounds, font, rgb, DT_SINGLELINE | DT_VCENTER | align);
    }
    fn paragraph(&self, s: &str, b: [i32; 4], rgb: u32) {
        self.draw_text(&label(s), b, (12, 400), rgb, DT_LEFT);
    }
    fn draw_text(&self, text: &[u16], bounds: [i32; 4], font: (i32, i32), rgb: u32, align: u32) {
        self.draw_font(text, bounds, font, rgb, align, w!("Segoe UI"));
    }
    fn draw_font(
        &self,
        text: &[u16],
        bounds: [i32; 4],
        font: (i32, i32),
        rgb: u32,
        align: u32,
        family: *const u16,
    ) {
        // An empty Vec may have a dangling pointer. Do not pass it to GDI.
        if text.is_empty() {
            return;
        }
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
                family,
            );
            let old = SelectObject(self.dc, face);
            SetTextColor(self.dc, color(rgb));
            DrawTextW(
                self.dc,
                text.as_ptr(),
                text.len() as i32,
                &mut rect,
                DT_NOPREFIX | DT_END_ELLIPSIS | align,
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

// Measure line breaks once per response. Never split a UTF-16 surrogate pair,
// and keep the unmodified response for Copy.
pub fn text_pages(value: &str, column: bool) -> Vec<String> {
    let width = if column { 146 } else { 309 };
    let mut pages = Vec::new();
    let Some(surface) = Surface::new(1, 1, 2.) else {
        return vec![value.to_owned()];
    };
    unsafe {
        let face = CreateFontW(
            -24,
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
        let old = SelectObject(surface.dc, face);
        let mut page = String::new();
        let mut lines = 0;
        for line in value.lines() {
            let units = label(line);
            let mut rest = units.as_slice();
            while !rest.is_empty() {
                let mut fit = 0;
                let mut size = SIZE::default();
                GetTextExtentExPointW(
                    surface.dc,
                    rest.as_ptr(),
                    rest.len().min(128) as i32,
                    width * 2,
                    &mut fit,
                    null_mut(),
                    &mut size,
                );
                let mut n = fit.max(1) as usize;
                if n < rest.len() {
                    if (0xd800..=0xdbff).contains(&rest[n - 1]) {
                        n = if n > 1 { n - 1 } else { 2 };
                    }
                    if let Some(i) = rest[..n].iter().rposition(|c| *c == 32)
                        && i > n / 2
                    {
                        n = i + 1;
                    }
                }
                if lines > 0 {
                    page.push('\n');
                }
                page.push_str(&String::from_utf16_lossy(&rest[..n]));
                rest = &rest[n..];
                lines += 1;
                if lines == 3 {
                    pages.push(std::mem::take(&mut page));
                    lines = 0;
                }
            }
        }
        if !page.is_empty() {
            pages.push(page);
        }
        SelectObject(surface.dc, old);
        DeleteObject(face);
    }
    pages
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
    // Supply Windows with premultiplied alpha right through the flame's fine edge.
    let image = Surface::new(32, 32, 1.)?;
    unsafe {
        GdiFlush();
        for y in 0..32 {
            for x in 0..32 {
                let mut sum = [0u32; 4];
                for dy in 0..7 {
                    for dx in 0..7 {
                        let i = ((7 * y + dy) * ART_SIDE + 7 * x + dx) * 4;
                        let a = SPIRIT[i + 3] as u32;
                        for c in 0..3 {
                            sum[c] += SPIRIT[i + c] as u32 * a / 255;
                        }
                        sum[3] += a;
                    }
                }
                *image.pixels.add(y * 32 + x) = u32::from_le_bytes(sum.map(|v| (v / 49) as u8));
            }
        }
    }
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

fn snapshot(layout: Layout, now: &SYSTEMTIME) -> Option<Surface> {
    let (w, h) = layout.logical_size();
    let size = SIZE {
        cx: layout.px(w),
        cy: layout.px(h),
    };
    let factor = if layout.dpi < 192 { 2 } else { 1 };
    let canvas = Surface::new(
        size.cx * factor,
        size.cy * factor,
        (layout.dpi * factor as u32) as f32 / 96.,
    )?;
    let look = crate::appearance::get();
    canvas.notch(&look, w, h, layout.expanded);
    let mut time = [0u16; 80];
    let len =
        unsafe { GetTimeFormatEx(null(), TIME_NOSECONDS, now, null(), time.as_mut_ptr(), 80) };
    let time = &time[..(len - 1).max(0) as usize];
    if layout.expanded {
        pages::paint(&canvas, &look, now, time);
    } else {
        canvas.compact(&look, w, time);
    }
    canvas.finish(factor == 2)
}

pub fn show(hwnd: HWND, layout: Layout, now: &SYSTEMTIME) -> bool {
    if crate::motion::moving() {
        return transition(hwnd, crate::motion::pose());
    }
    let Some(frame) = snapshot(layout, now) else {
        return false;
    };
    #[cfg(test)]
    if std::env::var_os("EMBER_PREVIEW").is_some() && (layout.origin.x != 0 || layout.origin.y != 0)
    {
        tests::save_preview(&frame, layout.expanded);
    }
    present(hwnd, layout.origin, &frame)
}

fn present(hwnd: HWND, origin: POINT, frame: &Surface) -> bool {
    let size = SIZE {
        cx: frame.width,
        cy: frame.height,
    };
    let look = crate::appearance::get();
    let blend = BLENDFUNCTION {
        BlendOp: 0,
        BlendFlags: 0,
        SourceConstantAlpha: if look.style == 2 {
            [222, 204, 190][look.opacity as usize]
        } else {
            [255, 230, 204][look.opacity as usize]
        },
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    unsafe {
        UpdateLayeredWindow(
            hwnd,
            null_mut(),
            &origin,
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
    #[test]
    fn notch_mask() {
        for (w, h, open) in [(170, 30, false), (440, 172, true)] {
            let s = Surface::new(w * 2, h * 2, 2.).unwrap();
            s.notch(&Default::default(), w, h, open);
            let f = s.finish(true).unwrap();
            let alpha = |x, y| unsafe { *f.pixels.add((y * w + x) as usize) >> 24 };
            assert_eq!(alpha(w / 2, h / 2), 255);
            for x in [0, w - 1] {
                assert_eq!(alpha(x, h / 3), 0);
                assert_eq!(alpha(x, h - 1), 0);
            }
        }
    }
    // Optional renderer snapshots for machines where a tool window is
    // excluded from screen capture. Only writes pixels owned by this app.
    pub(super) fn save_preview(frame: &Surface, expanded: bool) {
        let name = match (expanded, crate::timer::current().timer) {
            (true, _) if crate::hub::page() != crate::hub::Page::Timer => {
                match crate::hub::page() {
                    crate::hub::Page::Presets => "presets",
                    crate::hub::Page::Widgets => "widgets",
                    crate::hub::Page::Calendar => "calendar",
                    crate::hub::Page::Tasks => "tasks",
                    crate::hub::Page::Shelf => "shelf",
                    crate::hub::Page::Today => "today",
                    crate::hub::Page::Clipboard => "clipboard",
                    crate::hub::Page::Ask => "ask",
                    _ => "music",
                }
            }
            (true, _) if crate::appearance::get().theme == 1 => "light",
            (true, _) if crate::appearance::get().theme == 2 => "contrast",
            (true, _) if crate::HOVER.get().is_some() => "hover",
            (true, crate::timer::Timer::Running(_)) => "running",
            (true, crate::timer::Timer::Paused(_)) => "paused",
            (true, crate::timer::Timer::Finished) => "finished",
            (true, _) => "panel",
            _ => "pill",
        };
        save_as(frame, name);
    }
    pub(super) fn save_as(frame: &Surface, name: &str) {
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
        assert_eq!(blend([0x211f23; 4]), 0xff211f23);
        assert_eq!(blend([0xffffff, CLEAR, CLEAR, 0xffffff]), 0x7f7f7f7f);
    }
}
