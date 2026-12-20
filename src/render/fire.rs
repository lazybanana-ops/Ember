//! Layered bands of heat along the bottom of the island.
use super::{CLEAR, Surface, tint};
use crate::{appearance::Look, motion::Pose};

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
// A few broad, drifting peaks give the gradient a flame silhouette.
// Compute these once per column so the row loop needs no noise or trigonometry.
fn flame_height(u: f32, phase: f32) -> f32 {
    let x = u + 0.025 * (phase * 1.45 + u * 8.).sin();
    let peak = |center: f32, spread: f32| {
        let d = (x - center) / spread;
        1. / (1. + d * d)
    };
    6. + peak(0.12, 0.105) * (13. + 3. * (phase * 1.7).sin())
        + peak(0.31, 0.078) * (6. + 2. * (phase * 2.1).cos())
        + peak(0.71, 0.095) * (10. + 2. * (phase * 1.35).sin())
        + peak(0.91, 0.09) * (12. + 3. * (phase * 1.8).cos())
}

fn flame(base: u32, rise: f32) -> u32 {
    let stops = [
        0xffdf88, 0xff912e, 0xff4d13, 0xcb2615, 0x721319, 0x2b090f, base,
    ];
    let t = rise * 6.;
    let i = (t as usize).min(5);
    tint(
        stops[i],
        stops[i + 1],
        ((t - i as f32) * 100.).round() as u32,
    )
}

pub(super) fn eyes(look: &Look) -> bool {
    let state = crate::timer::current();
    look.mode == 0
        && matches!(
            state.timer,
            crate::timer::Timer::Idle | crate::timer::Timer::Finished
        )
        && !state.alert(crate::timer::now())
        && crate::hub::read(|h| h.notice().is_none())
}

pub(super) fn paint(s: &Surface, look: &Look, p: Pose, face: bool) {
    let open = p.open.clamp(0., 1.);
    let fade = 1. - smooth((open - 0.11) / 0.72);
    if fade <= 0. {
        return;
    }
    let w = s.width as f32 / s.scale;
    let h = s.height as f32 / s.scale;
    let fire = look.theme == 0 && look.effect == 0;
    let lift = (1. + 0.28 * p.smile + 1.5 * open) * if face { 1. } else { 0.64 };
    let heights: Vec<_> = (0..if fire { s.width } else { 0 })
        .map(|x| {
            let u = ((x as f32 / s.scale - 10.) / (w - 20.)).clamp(0., 1.);
            flame_height(u, p.phase) * lift
        })
        .collect();
    let grin = smooth((p.smile - 0.51) / 0.49);
    let eyex = w * 0.5 + p.gaze.0 * (1. - 0.35 * grin);
    let eyey = 13.5 + p.gaze.1 - 1.25 * p.smile + open * 9.;
    let (_, fg, _, _) = look.palette();
    let power = (fade * 100.) as u32;
    let warm = if fire { 0xff912f } else { 0x559bff };
    unsafe {
        super::GdiFlush();
        let pixels = std::slice::from_raw_parts_mut(s.pixels, (s.width * s.height) as usize);
        for (y, row) in pixels.chunks_exact_mut(s.width as usize).enumerate() {
            let fy = (y as f32 + 0.5) / s.scale;
            let rise = (h - fy).max(0.);
            let level = (1. - rise / 27.).max(0.).powi(2) * 0.87;
            for (x, pixel) in row.iter_mut().enumerate() {
                if *pixel & 0xffffff == CLEAR {
                    continue;
                }
                let fx = (x as f32 + 0.5) / s.scale;
                let base = *pixel & 0xffffff;
                let mut rgb = base;
                if fire && rise < heights[x] {
                    rgb = flame(base, rise / heights[x]);
                } else if look.theme == 0 && look.effect == 1 {
                    let u = ((fx - 10.) / (w - 20.)).clamp(0., 1.);
                    let glow = if u < 0.55 {
                        tint(0x19b8ff, 0x2d5bff, (u * 100. / 0.55) as u32)
                    } else {
                        tint(0x2d5bff, 0x7b4bff, ((u - 0.55) * 100. / 0.45) as u32)
                    };
                    rgb = tint(base, glow, (level * 100.) as u32);
                }
                if face {
                    let ax = (fx - eyex).abs();
                    let dy = fy - eyey;
                    let dx = (ax - 10.).abs();
                    let ink = if look.theme == 0 && fire {
                        0xfff5dc
                    } else {
                        fg
                    };
                    let coverage = |d: f32| ((0.5 - d * s.scale).clamp(0., 1.) * 100.) as u32;
                    if ax < 23. && dy.abs() < 11. {
                        // Rounded eyes close into happy arcs. Twin curves form a kitten smile.
                        let rx = mix(2.85, 4., grin);
                        let ry = mix(4.65, 1.25, grin) * (1. - 0.82 * p.blink);
                        let arch = grin * (0.13 * dx.powi(2) - 1.2);
                        let dist = ((dx / rx).powi(2) + ((dy - arch) / ry).powi(2)).sqrt();
                        if look.theme == 0 && look.effect != 2 {
                            let halo = 22. / (1. + (dx * dx + dy * dy) / 16.);
                            rgb = tint(rgb, warm, halo as u32);
                        }
                        rgb = tint(rgb, ink, coverage((dist - 1.) * ry.min(rx)));
                        let smile = ((ax - 2.).powi(2) + (dy - 1.6).powi(2)).sqrt();
                        let lip = (smile - 2.1).abs().max(2.1 - dy);
                        rgb = tint(rgb, ink, coverage(lip - 0.8));
                        let cheek = (((ax - 16.).powi(2) * 0.32 + (dy - 3.6).powi(2)).sqrt()
                            - 1.35)
                            .max(0.);
                        rgb = tint(
                            rgb,
                            if look.theme == 2 { fg } else { 0xff7968 },
                            coverage(cheek - 0.3),
                        );
                    }
                }
                *pixel = if power == 100 {
                    rgb
                } else {
                    tint(base, rgb, power)
                };
            }
        }
    }
}
