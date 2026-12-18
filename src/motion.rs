//! Animation runs on the island's UI thread. No worker or global timer resolution change.
use super::*;
use std::{cell::Cell, time::Instant};

pub const FRAME: usize = 8;

#[derive(Clone, Copy, Default)]
pub struct Pose {
    pub phase: f32,
    pub gaze: (f32, f32),
    pub smile: f32,
    pub blink: f32,
    pub open: f32,
}

#[derive(Clone, Copy)]
struct Motion {
    pose: Pose,
    speed: f32,
    pointer: Option<(f32, f32)>,
    started: Instant,
    last: Instant,
    target: bool,
    moving: bool,
    enabled: bool,
    period: u32,
}

impl Motion {
    fn new() -> Self {
        let now = Instant::now();
        Self {
            pose: Pose::default(),
            speed: 0.,
            pointer: None,
            started: now,
            last: now,
            target: false,
            moving: false,
            enabled: false,
            period: 0,
        }
    }
    fn step(&mut self, dt: f32) {
        let p = &mut self.pose;
        // Exact damped spring solution. Retain velocity when reopening in mid-close.
        if self.moving {
            let target = self.target as u8 as f32;
            let (decay, stiffness) = if self.target {
                (9.5, 230.0_f32)
            } else {
                (14.0, 265.0)
            };
            let omega = (stiffness - decay * decay).sqrt();
            let (sin, cos) = (dt * omega).sin_cos();
            let e = (-dt * decay).exp();
            let d = p.open - target;
            p.open = target + e * (d * cos + (self.speed + decay * d) * sin / omega);
            self.speed =
                e * (self.speed * cos - (decay * self.speed + stiffness * d) * sin / omega);
            if (!self.target && p.open <= 0.)
                || ((p.open - target).abs() < 0.002 && self.speed.abs() < 0.06)
            {
                p.open = target;
                self.speed = 0.;
                self.moving = false;
            }
        }
        let keep_face = self.moving && self.target;
        let (x, y) = self
            .pointer
            .unwrap_or(if keep_face { p.gaze } else { (0., 0.) });
        let follow = 1. - (-dt * 23.).exp();
        p.gaze.0 += (x - p.gaze.0) * follow;
        p.gaze.1 += (y - p.gaze.1) * follow;
        let grin = if self.pointer.is_some() || keep_face {
            1.
        } else {
            0.
        };
        p.smile += (grin - p.smile) * (1. - (-dt * 13.).exp());
        if (p.smile - grin).abs() < 0.004 {
            p.smile = grin;
        }
        // A short eased lid closure instead of an abrupt two-frame blink.
        let t = ((p.phase + 0.20) % 4.2) / 0.20;
        p.blink = if t < 1. {
            (std::f32::consts::PI * t).sin().powi(2) * (1. - p.smile)
        } else {
            0.
        };
    }
}
thread_local! {static STATE: Cell<Motion> = Cell::new(Motion::new());}

pub fn pose() -> Pose {
    STATE.get().pose
}
pub fn moving() -> bool {
    STATE.get().moving
}

pub fn preferences(hwnd: HWND) {
    let mut enabled = 1i32;
    unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut enabled as *mut i32).cast(),
            0,
        );
    }
    reset(hwnd, expanded(hwnd));
    let mut m = STATE.get();
    m.enabled = enabled != 0;
    STATE.set(m);
    schedule(hwnd);
}
pub fn reset(hwnd: HWND, open: bool) {
    unsafe {
        KillTimer(hwnd, FRAME);
    }
    render::release_transition();
    let mut m = Motion::new();
    m.enabled = STATE.get().enabled;
    m.target = open;
    m.pose.open = open as u8 as f32;
    STATE.set(m);
}

pub fn begin(hwnd: HWND, open: bool) {
    let mut m = STATE.get();
    if !m.enabled || unsafe { IsWindowVisible(hwnd) } == 0 {
        reset(hwnd, open);
        return;
    }
    if m.target == open {
        return;
    }
    if !m.moving && !render::prepare_transition() {
        reset(hwnd, open);
        return;
    }
    m.moving = true;
    m.target = open;
    m.pointer = None;
    m.last = Instant::now();
    STATE.set(m);
}

pub fn point(hwnd: HWND, xy: Option<(i32, i32)>) {
    let mut m = STATE.get();
    if !m.enabled || m.moving {
        return;
    }
    if m.pointer.is_none() && xy.is_none() {
        return;
    }
    if m.pointer.is_none() {
        m.last = Instant::now();
    }
    m.pointer = xy.map(|(x, y)| {
        let mut r = RECT::default();
        unsafe {
            GetClientRect(hwnd, &mut r);
        }
        let unit = |n: i32, len: i32| (2. * n as f32 / len.max(1) as f32 - 1.).clamp(-1., 1.);
        (unit(x, r.right) * 6., unit(y, r.bottom) * 2.4)
    });
    STATE.set(m);
    schedule(hwnd);
}

pub fn schedule(hwnd: HWND) {
    let mut m = STATE.get();
    let look = appearance::get();
    let ms = if !m.enabled || unsafe { IsWindowVisible(hwnd) } == 0 {
        0
    } else if m.moving {
        15
    } else if expanded(hwnd) {
        0
    } else if m.pointer.is_some() || m.pose.smile > 0. || m.pose.blink > 0. {
        15
    } else if look.effect == 0 && look.theme == 0 {
        50
    } else if look.mode == 0 {
        ((4. - m.pose.phase % 4.2) * 1000.).max(15.) as u32
    } else {
        0
    };
    if m.period != ms {
        unsafe {
            KillTimer(hwnd, FRAME);
            if ms > 0 {
                SetTimer(hwnd, FRAME, ms, None);
            }
        }
        m.period = ms;
        STATE.set(m);
    }
}

pub fn tick(hwnd: HWND) {
    let mut m = STATE.get();
    if !m.enabled || unsafe { IsWindowVisible(hwnd) } == 0 {
        return;
    }
    let now = Instant::now();
    m.pose.phase = (now.duration_since(m.started).as_secs_f64() % 4200.) as f32;
    let dt = now.duration_since(m.last).as_secs_f32();
    m.last = now;
    let moving = m.moving;
    m.step(dt);
    STATE.set(m);
    if moving && !m.moving {
        render::release_transition();
    }
    if m.moving {
        if !render::transition(hwnd, m.pose) {
            reset(hwnd, expanded(hwnd));
            draw(hwnd, expanded(hwnd));
        }
    } else if moving || !expanded(hwnd) {
        if let Some(layout) = Layout::primary(expanded(hwnd)) {
            let mut local = Default::default();
            unsafe {
                GetLocalTime(&mut local);
            }
            render::show(hwnd, layout, &local);
        }
    }
    schedule(hwnd);
}

#[cfg(test)]
pub fn test_animate(hwnd: HWND, active: bool) {
    reset(hwnd, false);
    let mut m = STATE.get();
    m.enabled = active;
    STATE.set(m);
}

#[cfg(test)]
pub fn test_step(hwnd: HWND) {
    let mut m = STATE.get();
    m.last = Instant::now() - std::time::Duration::from_millis(25);
    STATE.set(m);
    tick(hwnd);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frame_rate_independent_and_reversible() {
        let mut a = Motion::new();
        a.target = true;
        a.moving = true;
        let mut b = a;
        for _ in 0..12 {
            a.step(0.01);
        }
        b.step(0.12);
        assert!((a.pose.open - b.pose.open).abs() < 0.0001);
        assert!((0.5..0.9).contains(&a.pose.open));
        a.target = false;
        let from = a.pose.open;
        a.step(0.001);
        assert!((a.pose.open - from).abs() < 0.01);
        for _ in 0..70 {
            a.step(0.01);
        }
        assert!(!a.moving && a.pose.open == 0.);
        for _ in 0..75 {
            b.step(0.01);
            assert!(b.pose.open <= 1.09);
        }
        assert!(!b.moving && b.pose.open == 1.);
    }
}
