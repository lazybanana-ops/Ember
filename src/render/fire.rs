//! A soft animated heat gradient along the island edge.
use super::{CLEAR, Surface, tint};
use crate::{appearance::Look, motion::Pose};

pub(super) fn paint(s: &Surface, look: &Look, pose: Pose) {
    if look.theme != 0 || look.effect == 2 {
        return;
    }
    let w = s.width as f32 / s.scale;
    let h = s.height as f32 / s.scale;
    let fade = (1. - pose.open.clamp(0., 1.)).powi(2);
    let heights: Vec<f32> = (0..s.width)
        .map(|x| {
            let u = (x as f32 / s.scale - 10.) / (w - 20.);
            let wave = (u * 9. + pose.phase * 1.3).sin() * 0.15;
            (10. + 4. * (u * 7. + wave).sin() + 3. * (u * 15. - pose.phase * 1.1).cos())
                * (0.8 + 0.3 * pose.hover)
        })
        .collect();
    unsafe {
        super::GdiFlush();
        let pixels = std::slice::from_raw_parts_mut(s.pixels, (s.width * s.height) as usize);
        for (y, row) in pixels.chunks_exact_mut(s.width as usize).enumerate() {
            let rise = (h - (y as f32 + 0.5) / s.scale).max(0.);
            for (x, pixel) in row.iter_mut().enumerate() {
                let base = *pixel & 0xffffff;
                if base == CLEAR {
                    continue;
                }
                let t = (1. - rise / heights[x]).clamp(0., 1.);
                if t == 0. {
                    continue;
                }
                let glow = if look.effect == 1 { 0x5685ff } else { 0xff692c };
                let core = if look.effect == 1 { 0x70caff } else { 0xffc36b };
                let rgb = tint(
                    tint(base, glow, (t * t * 100. * fade) as u32),
                    core,
                    (t.powi(7) * 90. * fade) as u32,
                );
                *pixel = rgb;
            }
        }
    }
}
