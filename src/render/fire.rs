//! Tiny, advected value-noise field. One sample per logical pixel even at 400% DPI.
use super::{CLEAR, Surface, tint};
use crate::{appearance::Look, motion::Pose};

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn hash(x: i32, y: i32) -> f32 {
    let mut n = (x as u32).wrapping_mul(0x9e3779b1) ^ (y as u32).wrapping_mul(0x85ebca77);
    n = (n ^ (n >> 16)).wrapping_mul(0x7feb352d);
    (n ^ (n >> 15)) as f32 * (1. / 4294967296.)
}
fn noise(x: f32, y: f32) -> f32 {
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let (u, v) = (smooth(x - i as f32), smooth(y - j as f32));
    mix(
        mix(hash(i, j), hash(i + 1, j), u),
        mix(hash(i, j + 1), hash(i + 1, j + 1), u),
        v,
    )
}
fn heat(x: f32, y: f32, time: f32) -> f32 {
    // Small tongues ride a slower curl, stretching as they rise from the rim.
    let wind = noise(x * 0.052 + 3.7, y * 0.097 - time * 1.95) - 0.5;
    let u = x + wind * (3. + y * 0.58);
    let plume = noise(u * 0.115 + 1.7, y * 0.073 - time * 2.85);
    let tip = noise(u * 0.236 - 6.1, y * 0.161 - time * 4.2);
    let detail = noise(u * 0.51, y * 0.29 - time * 6.4);
    let level = plume * 0.56 + tip * 0.29 + detail * 0.15;
    let fuel = 0.91 + (level - 0.5) * 1.18 - y * 0.067;
    (fuel.max(0.) + 0.15 * (-0.135 * y).exp()).clamp(0., 1.)
}
fn palette(t: f32) -> u32 {
    const COLORS: [u32; 9] = [
        0x000000, 0x240203, 0x760809, 0xd81b04, 0xff4006, 0xff690a, 0xff9b16, 0xffca48, 0xffed94,
    ];
    let k = t.clamp(0., 1.) * 8.;
    let i = (k as usize).min(7);
    tint(COLORS[i], COLORS[i + 1], ((k - i as f32) * 100.) as u32)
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
    let dim = if face { 1. } else { 0.63 };
    let lift = (0.96 + 0.60 * p.smile + 1.6 * open) * dim;
    let rows = if fire {
        (22. * lift).ceil() as usize + 1
    } else {
        0
    };
    let cols = w.ceil() as usize + 2;
    let mut field = vec![0u8; cols * rows];
    // Protect contrast behind the face, with taller flames at the sides.
    for x in 0..if fire { cols } else { 0 } {
        let side = smooth(((x as f32 - w * 0.5).abs() - 12.) / 33.);
        let height = lift * (0.67 + 0.46 * side);
        for y in 0..rows {
            field[y * cols + x] = (255. * heat(x as f32, y as f32 / height, p.phase)) as u8;
        }
    }
    let grin = smooth((p.smile - 0.51) / 0.49);
    let eyex = w * 0.5 + p.gaze.0 * (1. - 0.35 * grin);
    let eyey = 14.5 + p.gaze.1 - 1.25 * p.smile + open * 9.;
    let (_, fg, _, _) = look.palette();
    let power = (fade * 100.) as u32;
    let warm = if fire { 0xff912f } else { 0x559bff };
    unsafe {
        super::GdiFlush();
        let pixels = std::slice::from_raw_parts_mut(s.pixels, (s.width * s.height) as usize);
        for (y, row) in pixels.chunks_exact_mut(s.width as usize).enumerate() {
            let fy = (y as f32 + 0.5) / s.scale;
            let rise = (h - fy).max(0.);
            let iy = rise as usize;
            let level = (1. - rise / 27.).max(0.).powi(2) * 0.87;
            for (x, pixel) in row.iter_mut().enumerate() {
                if *pixel & 0xffffff == CLEAR {
                    continue;
                }
                let fx = (x as f32 + 0.5) / s.scale;
                let base = *pixel & 0xffffff;
                let mut rgb = base;
                if fire && iy + 1 < rows {
                    let ix = fx as usize;
                    let i = iy * cols + ix;
                    let u = fx - ix as f32;
                    let at = |i: usize| mix(field[i] as f32, field[i + 1] as f32, u);
                    let heat = mix(at(i), at(i + cols), rise - iy as f32) / 255.;
                    rgb = palette(heat);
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
                    let dx = ((fx - eyex).abs() - 11.7).abs();
                    let dy = fy - eyey;
                    if dx < 18. && dy.abs() < 17. {
                        let rx = 4.15 + grin * 1.65;
                        let ry = mix(6.25 + 0.95 * p.smile, 1.65, grin) * (1. - p.blink * 0.83);
                        let arch = grin * (0.134 * dx.min(4.6).powi(2) - 1.15);
                        let dist = ((dx / rx).powi(2) + ((dy - arch) / ry).powi(2)).sqrt();
                        if look.theme == 0 && look.effect != 2 {
                            rgb = tint(rgb, warm, (57. / (1. + (dx * dx + dy * dy) / 22.)) as u32);
                        }
                        rgb = tint(
                            rgb,
                            fg,
                            ((0.5 + (1. - dist) * ry.min(rx) * s.scale).clamp(0., 1.) * 100.)
                                as u32,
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
