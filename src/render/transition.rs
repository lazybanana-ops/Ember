use super::*;
use crate::{appearance, motion::Pose};
use std::cell::RefCell;

// Only cache the final page while in flight. It stays at native size, keeping
// type crisp as the silhouette opens around it. No queue of animation frames.
struct Transition {
    small: Layout,
    large: Layout,
    panel: Surface,
    clock: Option<Surface>,
}
thread_local! {static CACHE:RefCell<Option<Transition>>=const{RefCell::new(None)};}

pub fn prepare_transition() -> bool {
    let (Some(small), Some(large)) = (Layout::primary(false), Layout::primary(true)) else {
        return false;
    };
    let mut now = SYSTEMTIME::default();
    unsafe {
        windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut now);
    }
    CACHE.replace(Transition::new(small, large, &now));
    CACHE.with_borrow(Option::is_some)
}
pub fn release_transition() {
    CACHE.take();
}

pub fn transition(hwnd: HWND, p: Pose) -> bool {
    let result = CACHE.with_borrow(|cache| cache.as_ref().and_then(|c| c.frame(p)));
    result.is_some_and(|(origin, frame)| present(hwnd, origin, &frame))
}

fn ease(v: f32) -> f32 {
    let v = v.clamp(0., 1.);
    v * v * (3. - 2. * v)
}

impl Transition {
    fn new(small: Layout, large: Layout, now: &SYSTEMTIME) -> Option<Self> {
        let panel = snapshot(large, now)?;
        let clock = if fire::eyes(&appearance::get()) {
            None
        } else {
            Some(snapshot(small, now)?)
        };
        Some(Self {
            small,
            large,
            panel,
            clock,
        })
    }
    fn frame(&self, p: Pose) -> Option<(POINT, Surface)> {
        let u = p.open.min(1.) + 0.5 * (p.open - 1.).max(0.);
        let large = self.large;
        let small = self.small;
        let interp = |from: i32, to: i32| from + ((to - from) as f32 * u).round() as i32;
        let width = interp(small.px(small.logical_size().0), self.panel.width);
        let height = interp(small.px(30), self.panel.height);
        let origin = POINT {
            x: large.origin.x + (self.panel.width - width).div_euclid(2),
            y: interp(small.origin.y, large.origin.y),
        };
        let scale = interp(small.dpi as i32, large.dpi as i32).max(1) as f32 / 96.;
        let factor = if scale < 1.75 { 2 } else { 1 };
        let canvas = Surface::new(width * factor, height * factor, scale * factor as f32)?;
        let look = appearance::get();
        canvas.notch(
            &look,
            (width as f32 / scale).round() as i32,
            (height as f32 / scale).round() as i32,
            false,
        );
        fire::paint(&canvas, &look, p, self.clock.is_none());
        let frame = canvas.finish(factor == 2)?;
        if let Some(clock) = &self.clock {
            composite(&frame, clock, 0, 1. - ease(u / 0.34));
        }
        let reveal = ease((u - 0.71) / 0.28);
        composite(
            &frame,
            &self.panel,
            (-13. * scale * (1. - reveal)).round() as i32,
            reveal,
        );
        Some((origin, frame))
    }
}

fn composite(dst: &Surface, src: &Surface, y_offset: i32, alpha: f32) {
    if alpha <= 0. {
        return;
    }
    let opacity = (alpha * 100.).round() as u32;
    let offset = (dst.width - src.width).div_euclid(2);
    let lo = offset.max(0) as usize;
    let hi = (offset + src.width).min(dst.width) as usize;
    unsafe {
        let pixels = std::slice::from_raw_parts_mut(dst.pixels, (dst.width * dst.height) as usize);
        let page = std::slice::from_raw_parts(src.pixels, (src.width * src.height) as usize);
        for (y, row) in pixels.chunks_exact_mut(dst.width as usize).enumerate() {
            let sy = y as i32 - y_offset;
            if sy < 0 || sy >= src.height {
                continue;
            }
            let start = (sy * src.width + lo as i32 - offset) as usize;
            for (out, &color) in row[lo..hi].iter_mut().zip(&page[start..start + hi - lo]) {
                if *out >> 24 == 255 && color >> 24 == 255 {
                    *out = if opacity == 100 {
                        color
                    } else {
                        0xff000000 | tint(*out, color, opacity)
                    };
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opening_frames() {
        let mut now = SYSTEMTIME::default();
        unsafe {
            windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut now);
        }
        let area = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        let c = Transition::new(
            Layout::centered(area, 96, false),
            Layout::centered(area, 96, true),
            &now,
        )
        .unwrap();
        for (i, open) in [0., 0., 0., 0.18, 0.56, 0.86, 1.04, 1.]
            .into_iter()
            .enumerate()
        {
            let pose = Pose {
                phase: 0.06 * i as f32,
                open,
                gaze: (if i == 1 { -5. } else { 1. }, 0.5),
                smile: if i < 2 { i as f32 * 0.44 } else { 1. },
                blink: 0.,
            };
            let (origin, frame) = c.frame(pose).unwrap();
            assert!((origin.x * 2 + frame.width - 1920).abs() <= 1);
            assert_eq!(origin.y, 0);
            if std::env::var_os("EMBER_PREVIEW").is_some() {
                super::super::tests::save_as(&frame, &format!("motion{i}"));
            }
        }
    }
}
