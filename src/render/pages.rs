use super::*;
use crate::{
    Action, HOVER,
    hub::{self, Cmd, Hub, Page},
    media, timer,
};
use windows_sys::Win32::System::{Power::*, SystemInformation::GetSystemTime, Time::*};

struct Panel<'a> {
    surface: &'a Surface,
    bg: u32,
    fg: u32,
    card: u32,
    accent: u32,
    muted: u32,
}
impl Panel<'_> {
    fn text(&self, s: &str, b: [i32; 4], size: i32, color: u32, align: u32) {
        self.surface.text(&label(s), b, (size, 600), color, align);
    }
    fn button(&self, s: &str, b: [i32; 4], primary: bool) {
        let [x, y, w, h] = b;
        self.surface.shape(
            if primary { self.accent } else { self.card },
            x,
            y,
            w,
            h,
            h / 2,
        );
        self.text(s, b, 13, if primary { self.bg } else { self.fg }, DT_CENTER);
    }
    fn nav(&self, h: &Hub, now: &SYSTEMTIME, time: &[u16]) {
        let page = h.page;
        let active = hub::tab(page);
        let title = match page {
            Page::Calendar => "‹ Month",
            Page::Presets => "‹ Duration",
            Page::Tasks => "Todo",
            _ => hub::TABS[active].1,
        };
        self.text(title, [45, 13, 89, 28], 15, self.fg, DT_LEFT);
        if page == Page::Tasks {
            self.text("List ›", [83, 13, 43, 28], 15, self.accent, DT_LEFT);
        }
        let s = self.surface;
        let mut power = SYSTEM_POWER_STATUS::default();
        let charge = if unsafe { GetSystemPowerStatus(&mut power) } != 0
            && power.BatteryLifePercent <= 100
        {
            power.BatteryLifePercent as i32
        } else {
            100
        };
        s.shape(tint(self.bg, self.accent, 28), 142, 19, 16, 16, 8);
        for i in 0..charge {
            let angle = i as f32 * std::f32::consts::TAU / 100.;
            let (sin, cos) = angle.sin_cos();
            s.shape(
                self.accent,
                149 + (6.6 * sin).round() as i32,
                26 - (6.6 * cos).round() as i32,
                2,
                2,
                1,
            );
        }
        s.shape(self.bg, 145, 22, 10, 10, 5);
        let mut date = [0; 80];
        let len = unsafe {
            GetDateFormatEx(
                null(),
                0,
                now,
                w!("ddd d MMM yyyy"),
                date.as_mut_ptr(),
                80,
                null(),
            )
        };
        s.text(
            &date[..(len - 1).max(0) as usize],
            [163, 15, 94, 24],
            (12, 400),
            self.muted,
            DT_CENTER,
        );
        s.text(time, [261, 15, 56, 24], (12, 600), self.fg, DT_LEFT);
        match page {
            Page::Tasks => self.button("+ Task", [322, 14, 56, 25], false),
            Page::Shelf => self.button("Paste", [322, 14, 56, 25], false),
            Page::Today => self.button("Sync", [322, 14, 56, 25], false),
            Page::Clipboard => self.button("Load", [322, 14, 56, 25], false),
            Page::Ask => self.button("New", [322, 14, 56, 25], false),
            Page::Calendar => {
                self.button("‹", [313, 14, 27, 25], false);
                self.button("›", [349, 14, 27, 25], false);
            }
            _ => {
                for (i, v) in [5, 10, 15, 8, 12].into_iter().enumerate() {
                    s.shape(self.fg, 350 + i as i32 * 4, 27 - v / 2, 2, v, 1)
                }
            }
        }
        s.polygon(
            self.muted,
            387,
            24,
            &[(0, 5), (5, 0), (10, 5), (9, 6), (5, 3), (1, 6)],
        );
        for (x, delta) in [(35, -1), (405, 1)] {
            let c = if HOVER.get() == Some(hub::adjacent(delta)) {
                self.fg
            } else {
                tint(self.bg, self.fg, 44)
            };
            s.polygon(
                c,
                x,
                96,
                &[
                    (-2 * delta, -5),
                    (3 * delta, 0),
                    (-2 * delta, 5),
                    (-3 * delta, 4),
                    (delta, 0),
                    (-3 * delta, -4),
                ],
            );
        }
        let mut caption = None;
        for (i, &(p, name)) in hub::TABS.iter().enumerate() {
            let hot = HOVER.get() == Some(Action::Activity(Cmd::Switch(p)));
            if hot {
                caption = Some(name);
            }
            let w = if active == i { 15 } else { 4 };
            s.shape(
                if active == i || hot {
                    self.fg
                } else {
                    tint(self.bg, self.fg, 40)
                },
                150 + 20 * i as i32 - w / 2,
                159,
                w,
                4,
                2,
            );
        }
        let hint = match HOVER.get() {
            Some(Action::Hide) => Some("Hide to tray"),
            Some(Action::Customize) => Some("Customize"),
            Some(Action::Collapse) => Some("Collapse"),
            Some(Action::Activity(Cmd::Cycle(_))) => Some("Change widget"),
            Some(Action::Activity(Cmd::Switch(Page::Music))) => Some("Music"),
            _ => caption,
        };
        let alert = if timer::current().alert(timer::now()) && page != Page::Timer {
            Some("Time is up")
        } else {
            h.notice().or(hint)
        };
        if let Some(text) = alert {
            s.shape(self.bg, 134, 12, 182, 30, 8);
            self.text(text, [136, 13, 178, 28], 13, self.accent, DT_CENTER)
        }
        for (dy, x) in [(154, 76), (160, 81)] {
            s.shape(self.muted, 73, dy, 14, 2, 1);
            s.shape(self.muted, x, dy - 2, 5, 6, 3);
        }
        s.polygon(
            self.muted,
            354,
            154,
            &[(0, 1), (1, 0), (5, 4), (9, 0), (10, 1), (5, 6)],
        );
        s.shape(self.muted, 352, 162, 14, 1, 0);
    }
    fn timer(&self) {
        use timer::Timer::*;
        let state = timer::current();
        let now = timer::now();
        let (main, second, small) = match state.timer {
            Idle => ("Start", format!("{} min  ▾", state.minutes()), "Ready"),
            Running(_) => ("Pause", "Cancel".into(), "Focusing"),
            Paused(_) => ("Resume", "Cancel".into(), "Paused"),
            Finished => ("Restart", "Dismiss".into(), "Time is up"),
        };
        let time = state.countdown(now).unwrap_or_else(|| {
            if state.timer == Finished {
                "00:00".into()
            } else {
                format!("{:02}:00", state.minutes())
            }
        });
        let remaining = match state.timer {
            Idle => state.length(),
            Finished => 0,
            Running(end) => end.saturating_sub(now),
            Paused(ms) => ms,
        };
        let amount = (remaining.min(state.length()) * 312 / state.length()) as i32;
        self.text(&time, [60, 40, 175, 52], 42, self.fg, DT_LEFT);
        self.text(small, [223, 47, 151, 23], 16, self.accent, DT_RIGHT);
        self.text(
            &format!("{} min focus", state.minutes()),
            [220, 69, 154, 17],
            12,
            self.muted,
            DT_RIGHT,
        );
        self.surface.shape(self.card, 63, 94, 312, 4, 2);
        if amount > 0 {
            self.surface.shape(self.accent, 63, 94, amount.max(4), 4, 2);
        }
        self.button(main, [60, 111, 91, 30], true);
        self.button(&second, [161, 111, 108, 30], false);
        self.button(
            if state.quiet { "Quiet on" } else { "Quiet off" },
            [279, 111, 99, 30],
            state.quiet,
        );
    }
    fn presets(&self) {
        for (i, m) in timer::PRESETS.iter().enumerate() {
            self.button(
                &format!("{m} min"),
                [55 + (i % 4) as i32 * 84, 54 + (i / 4) as i32 * 49, 78, 38],
                *m == timer::current().minutes(),
            );
        }
    }
    fn list(&self, h: &Hub) {
        let task = h.page == Page::Tasks;
        let count = h.count();
        if !task && count == 0 {
            self.surface
                .shape(tint(self.bg, self.fg, 4), 55, 52, 330, 93, 16);
            for i in 0..34 {
                for y in [52, 144] {
                    self.surface.shape(self.muted, 69 + 9 * i, y, 5, 1, 0)
                }
            }
            for i in 0..8 {
                for x in [55, 384] {
                    self.surface.shape(self.muted, x, 64 + i * 9, 1, 5, 0)
                }
            }
            self.surface.shape(self.fg, 219, 64, 2, 17, 1);
            self.surface.polygon(
                self.fg,
                212,
                74,
                &[(0, 1), (1, 0), (8, 6), (15, 0), (16, 1), (8, 9)],
            );
            self.text("Drop files here", [59, 85, 322, 24], 16, self.fg, DT_CENTER);
            self.text(
                "Or click to paste from Explorer",
                [59, 110, 322, 19],
                12,
                self.muted,
                DT_CENTER,
            );
            return;
        }
        let value = if task {
            format!(
                "{}/{}",
                h.data.tasks.iter().filter(|t| t.done).count(),
                h.data.tasks.len()
            )
        } else {
            count.to_string()
        };
        self.text(&value, [55, 45, 113, 45], 35, self.fg, DT_LEFT);
        self.text(
            if task { "Tasks done" } else { "Files saved" },
            [56, 89, 113, 19],
            12,
            self.muted,
            DT_LEFT,
        );
        if count > 3 {
            self.button("‹", [56, 115, 42, 26], false);
            self.button("›", [109, 115, 42, 26], false);
        } else {
            self.button(
                if task { "+ Add task" } else { "+ Paste" },
                [56, 115, 97, 26],
                false,
            );
        }
        if count == 0 {
            self.text(
                "No tasks yet",
                [174, 74, 210, 40],
                14,
                self.muted,
                DT_CENTER,
            );
        }
        for (row, i) in (h.offset..count).take(3).enumerate() {
            let y = 48 + row as i32 * 36;
            if task && i >= h.data.tasks.len() {
                crate::extras::read(|e| {
                    let (time, name) = &e.events[i - h.data.tasks.len()];
                    self.surface.shape(self.card, 174, y, 211, 31, 10);
                    self.surface.shape(self.accent, 184, y + 8, 3, 15, 1);
                    self.text(name, [193, y, 108, 30], 13, self.fg, DT_LEFT);
                    self.text(
                        crate::tasks::display(*time).get(5..).unwrap_or(""),
                        [302, y, 75, 30],
                        11,
                        self.accent,
                        DT_RIGHT,
                    );
                });
                continue;
            }
            let done = task && h.data.tasks[i].done;
            self.surface.shape(
                if done {
                    tint(self.bg, self.accent, 28)
                } else {
                    self.card
                },
                174,
                y,
                211,
                31,
                10,
            );
            if task {
                let t = &h.data.tasks[i];
                self.surface.shape(
                    if done { self.accent } else { self.muted },
                    183,
                    y + 9,
                    13,
                    13,
                    7,
                );
                if done {
                    self.surface.polygon(
                        self.bg,
                        185,
                        y + 12,
                        &[(0, 3), (1, 2), (4, 5), (8, 0), (9, 1), (4, 8)],
                    );
                } else {
                    self.surface.shape(self.card, 185, y + 11, 9, 9, 5);
                }
                let due = t.due != 0 && !done;
                self.text(
                    &t.title,
                    [202, y, if due { 111 } else { 155 }, 30],
                    13,
                    if done { self.muted } else { self.fg },
                    DT_LEFT,
                );
                if due {
                    self.text(
                        crate::tasks::display(t.due).get(11..).unwrap_or(""),
                        [313, y, 42, 30],
                        11,
                        self.accent,
                        DT_RIGHT,
                    );
                }
            } else {
                let p = &h.data.files[i];
                self.text(
                    &p.file_name().unwrap_or(p.as_os_str()).to_string_lossy(),
                    [184, y, 128, 30],
                    13,
                    self.fg,
                    DT_LEFT,
                );
                self.text("Copy", [313, y, 42, 30], 12, self.accent, DT_CENTER);
            }
            self.text("×", [358, y, 26, 29], 17, self.muted, DT_CENTER);
        }
    }
    fn widgets(&self, h: &Hub, now: &SYSTEMTIME) {
        for (i, &k) in h.data.widgets.iter().enumerate() {
            let x = 54 + i as i32 * 171;
            let color = match k {
                0 | 2 | 6 => 0x5eb5ff,
                5 | 8 => 0xb59cff,
                _ => self.accent,
            };
            let color = if self.bg > 0x808080 || crate::appearance::get().theme == 2 {
                self.accent
            } else {
                color
            };
            let (big, small) = match k {
                0 => (
                    format!("{:.2} L", h.data.cups as f32 * 0.25),
                    "−     250 ml     +".into(),
                ),
                1 => battery(),
                2 => world_time(h.data.city),
                3 => (
                    format!("{} {}", MONTHS[now.wMonth as usize - 1], now.wDay),
                    "View month   ›".into(),
                ),
                4 => (
                    format!(
                        "{} / {}",
                        h.data.tasks.iter().filter(|t| t.done).count(),
                        h.data.tasks.len()
                    ),
                    "Open tasks   ›".into(),
                ),
                7 => prayer_time(h.data.city),
                6 => crate::extras::read(|e| {
                    let city = hub::CITIES[h.data.city].0;
                    let (big, small) = e
                        .sky
                        .as_ref()
                        .filter(|(idx, _, _)| *idx == h.data.city)
                        .map(|(_, a, b)| (a.clone(), b.as_str()))
                        .unwrap_or(("Load  ↗".into(), "Fetch"));
                    (big, format!("‹ {city}   {small} ↻"))
                }),
                8 => {
                    let days = time::Date::from_calendar_date(
                        now.wYear as i32,
                        time::Month::try_from(now.wMonth as u8).unwrap(),
                        now.wDay as u8,
                    )
                    .unwrap();
                    (
                        format!(
                            "{} days",
                            (if time::util::is_leap_year(days.year()) {
                                366
                            } else {
                                365
                            }) - days.ordinal()
                                + 1
                        ),
                        "Until New Year".into(),
                    )
                }
                9 => (
                    format!("{}m", h.data.focus),
                    format!("{} sessions", h.data.sessions),
                ),
                10 => crate::extras::read(|e| {
                    let count = crate::extras::week(e).len();
                    (format!("{count} due"), "View agenda   ›".into())
                }),
                _ => moon(timer::now()),
            };
            self.surface
                .shape(tint(self.card, color, 3), x, 53, 161, 96, 14);
            self.text(
                &hub::WIDGETS[k].to_uppercase(),
                [x + 12, 57, 123, 21],
                10,
                self.muted,
                DT_LEFT,
            );
            self.text("›", [x + 133, 54, 20, 24], 17, self.muted, DT_CENTER);
            self.text(
                &big,
                [x + 11, 77, 140, 36],
                if big.len() > 9 { 19 } else { 26 },
                self.fg,
                DT_LEFT,
            );
            let fraction = match k {
                0 => (h.data.cups as u32 * 100 / 8).min(100),
                1 | 5 => big.trim_end_matches('%').parse().unwrap_or(0),
                _ => 0,
            };
            if matches!(k, 0 | 1 | 5) {
                self.surface
                    .shape(tint(self.card, color, 18), x + 12, 115, 137, 4, 2);
                if fraction > 0 {
                    self.surface.shape(
                        color,
                        x + 12,
                        115,
                        ((137 * fraction) / 100).max(3) as i32,
                        4,
                        2,
                    );
                }
            }
            self.text(&small, [x + 11, 122, 141, 21], 12, color, DT_LEFT);
        }
        crate::extras::read(|e| {
            if !e.status.is_empty() {
                self.text(&e.status, [55, 35, 330, 17], 11, self.accent, DT_CENTER)
            }
        });
    }

    fn music(&self) {
        let t = media::track();
        for y in 0..30 {
            let width = if y < 5 { 5 - y } else { 0 };
            let c = tint(0x743beb, 0xfc6594, y * 100 / 30);
            self.surface.shape(
                c,
                59 + width as i32,
                43 + y as i32 * 2,
                60 - 2 * width as i32,
                3,
                1,
            );
        }
        self.text("♫", [60, 43, 58, 59], 32, 0xffffff, DT_CENTER);
        self.text(&t.title, [132, 48, 247, 26], 16, self.fg, DT_LEFT);
        self.text(
            if t.warning {
                "Control unavailable"
            } else {
                &t.artist
            },
            [132, 72, 247, 23],
            12,
            self.muted,
            DT_LEFT,
        );
        if t.active {
            let fmt = |s: i64| format!("{:02}:{:02}", s / 60, s % 60);
            if t.duration > 0 {
                self.text(&fmt(t.position), [56, 102, 47, 18], 11, self.muted, DT_LEFT);
                self.text(
                    &format!("-{}", fmt(t.duration - t.position)),
                    [330, 102, 55, 18],
                    11,
                    self.muted,
                    DT_RIGHT,
                );
                self.surface.shape(self.card, 104, 110, 228, 4, 2);
                self.surface.shape(
                    self.fg,
                    104,
                    110,
                    (228 * t.position / t.duration).max(2) as i32,
                    4,
                    2,
                );
            }
            for (cx, d) in [(172, -1), (268, 1)] {
                self.surface
                    .polygon(self.fg, cx, 137, &[(-7 * d, -7), (4 * d, 0), (-7 * d, 7)]);
                self.surface.shape(self.fg, cx + 6 * d - 1, 130, 2, 14, 1);
            }
            if t.playing {
                for x in [214, 222] {
                    self.surface.shape(self.fg, x, 129, 5, 16, 1);
                }
            } else {
                self.surface
                    .polygon(self.fg, 214, 129, &[(0, 0), (14, 8), (0, 16)]);
            }
        } else {
            self.text(
                "Play music in a Windows media app",
                [56, 108, 328, 30],
                12,
                self.muted,
                DT_CENTER,
            );
        }
    }
    fn calendar(&self, h: &Hub, now: &SYSTEMTIME) {
        let (year, month, first, length) = month_info(now, h.month);
        self.text(
            &format!("{} {}", MONTHS[month as usize - 1], year),
            [55, 55, 92, 30],
            16,
            self.fg,
            DT_LEFT,
        );
        self.text("‹ Back", [55, 87, 90, 24], 12, self.muted, DT_LEFT);
        let dates = crate::extras::read(|e| {
            e.events
                .iter()
                .map(|ev| crate::tasks::display(ev.0))
                .collect::<Vec<_>>()
        });
        for (i, wd) in ["M", "T", "W", "T", "F", "S", "S"].iter().enumerate() {
            self.text(
                wd,
                [147 + i as i32 * 34, 41, 34, 16],
                11,
                self.accent,
                DT_CENTER,
            );
        }
        for d in 1..=length {
            let n = first + d - 1;
            let (x, y) = (147 + n % 7 * 34, 57 + n / 7 * 15);
            let today = h.month == 0 && d == i32::from(now.wDay);
            if today {
                self.surface.shape(self.accent, x + 5, y, 24, 15, 7);
            }
            if !dates.is_empty() {
                let key = format!("{year:04}-{month:02}-{d:02}");
                if dates.iter().any(|s| s.starts_with(&key)) {
                    self.surface.shape(self.accent, x + 29, y + 6, 4, 4, 2);
                }
            }
            self.text(
                &d.to_string(),
                [x, y, 34, 15],
                12,
                if today { self.bg } else { self.fg },
                DT_CENTER,
            );
        }
    }
    fn feed(&self, clip: bool) {
        crate::extras::read(|e| {
            let items = if clip {
                e.clips.clone()
            } else {
                crate::extras::agenda(e)
            };
            self.button(
                if clip { "Load clips" } else { "Alerts" },
                [54, 59, 90, 29],
                false,
            );
            self.text(
                &format!("{} items", items.len()),
                [54, 88, 90, 21],
                11,
                self.muted,
                DT_CENTER,
            );
            for (x, name) in [(55, "‹"), (105, "›")] {
                self.button(name, [x, 114, 39, 26], false);
            }
            if items.is_empty() {
                self.text(
                    if clip {
                        "Windows clipboard"
                    } else {
                        "Next seven days"
                    },
                    [163, 59, 218, 30],
                    17,
                    self.fg,
                    DT_LEFT,
                );
                self.text(
                    if clip {
                        "Load recent text with one click"
                    } else {
                        "Sync Calendar or check alerts"
                    },
                    [163, 92, 220, 22],
                    13,
                    self.muted,
                    DT_LEFT,
                );
            }
            for (i, s) in items.iter().skip(e.offset * 3).take(3).enumerate() {
                let (y, height) = if e.status.is_empty() {
                    (48 + i as i32 * 35, 30)
                } else {
                    (58 + i as i32 * 31, 28)
                };
                self.surface.shape(self.card, 156, y, 229, height, 10);
                self.text(s, [164, y, 212, height], 12, self.fg, DT_LEFT);
            }
            if !e.status.is_empty() {
                self.surface.shape(self.bg, 51, 38, 338, 19, 6);
                self.text(&e.status, [53, 38, 334, 19], 11, self.accent, DT_CENTER);
            }
        });
    }
    fn ask(&self) {
        crate::extras::read(|e| {
            if !e.status.is_empty() && e.status != "Copied" {
                self.text(&e.status, [53, 55, 334, 45], 13, self.accent, DT_CENTER);
            } else if e.answer.is_empty() {
                self.text(
                    "What would you like to know?",
                    [52, 49, 336, 36],
                    20,
                    self.fg,
                    DT_CENTER,
                );
                self.text(
                    "Ctrl + Alt + Space     •     Ask, calculate or convert",
                    [52, 85, 336, 20],
                    12,
                    self.muted,
                    DT_CENTER,
                );
            } else {
                let translated = !e.target.is_empty();
                let total = e.output_pages.len().max(e.input_pages.len());
                let answer = e
                    .output_pages
                    .get(e.offset)
                    .map(String::as_str)
                    .unwrap_or("");
                if translated {
                    let src = e
                        .input_pages
                        .get(e.offset)
                        .map(String::as_str)
                        .unwrap_or("");
                    self.surface.paragraph(src, [55, 46, 155, 52], self.muted);
                    self.surface.shape(self.card, 215, 46, 1, 48, 0);
                }
                if !translated && total == 1 && answer.chars().count() < 25 {
                    self.text(answer, [56, 48, 326, 50], 21, self.fg, DT_CENTER);
                } else {
                    self.surface.paragraph(
                        answer,
                        if translated {
                            [224, 46, 160, 52]
                        } else {
                            [56, 46, 326, 52]
                        },
                        self.fg,
                    );
                }
                if total > 1 {
                    self.text(
                        &format!("‹     {} / {}     ›", e.offset + 1, total),
                        [55, 98, 330, 16],
                        11,
                        self.accent,
                        DT_CENTER,
                    );
                } else if translated {
                    self.text(&e.target, [224, 98, 160, 16], 11, self.accent, DT_LEFT);
                }
            }
            self.button("Ask", [55, 118, 94, 28], true);
            self.button("Translate", [159, 118, 106, 28], false);
            self.button(
                if e.status == "Copied" {
                    "Copied"
                } else {
                    "Copy"
                },
                [275, 118, 107, 28],
                false,
            );
        });
    }
}
pub(super) fn paint(
    canvas: &Surface,
    look: &crate::appearance::Look,
    now: &SYSTEMTIME,
    time: &[u16],
) {
    let (bg, fg, card, accent) = look.palette();
    let panel = Panel {
        surface: canvas,
        bg,
        fg,
        card,
        accent,
        muted: tint(bg, fg, 65),
    };
    hub::read(|h| {
        match h.page {
            Page::Presets => panel.presets(),
            Page::Tasks | Page::Shelf => panel.list(h),
            Page::Music => panel.music(),
            Page::Widgets => panel.widgets(h, now),
            Page::Calendar => panel.calendar(h, now),
            Page::Timer => panel.timer(),
            Page::Today | Page::Clipboard => panel.feed(h.page == Page::Clipboard),
            Page::Ask => panel.ask(),
        }
        panel.nav(h, now, time);
    });
}

fn battery() -> (String, String) {
    let mut power = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut power) } == 0 {
        return ("Unknown".into(), "Check power".into());
    }
    let level = if power.BatteryLifePercent <= 100 {
        format!("{}%", power.BatteryLifePercent)
    } else {
        "AC".into()
    };
    let state = if power.BatteryFlag & 128 != 0 {
        "No battery"
    } else if power.BatteryFlag & 8 != 0 {
        "Charging"
    } else if power.ACLineStatus == 1 {
        "Plugged in"
    } else {
        "On battery"
    };
    (level, state.into())
}
fn prayer_time(idx: usize) -> (String, String) {
    let city = hub::CITIES[idx].0;
    let Some((t, name)) = crate::services::next_prayer(idx, (timer::now() / 1000) as i64) else {
        return ("—".into(), format!("‹  {city}  ›"));
    };
    let utc = SYSTEMTIME {
        wYear: t.year() as u16,
        wMonth: t.month() as u16,
        wDay: t.day() as u16,
        wHour: t.hour() as u16,
        wMinute: t.minute() as u16,
        ..Default::default()
    };
    (
        format!("≈ {}", city_time(idx, utc)),
        format!("‹ {city} · {name} ›"),
    )
}
fn world_time(idx: usize) -> (String, String) {
    let mut utc = SYSTEMTIME::default();
    unsafe {
        GetSystemTime(&mut utc);
    }
    (city_time(idx, utc), format!("‹  {}  ›", hub::CITIES[idx].0))
}
fn city_time(idx: usize, utc: SYSTEMTIME) -> String {
    let key = hub::CITIES[idx].1;
    thread_local! {
        static CACHE: std::cell::Cell<Option<(usize,DYNAMIC_TIME_ZONE_INFORMATION)>>=const{std::cell::Cell::new(None)};
    }
    let mut time = SYSTEMTIME::default();
    unsafe {
        let zone = if let Some((_, zone)) = CACHE.get().filter(|(i, _)| *i == idx) {
            Some(zone)
        } else {
            let mut zone = DYNAMIC_TIME_ZONE_INFORMATION::default();
            let mut i = 0;
            loop {
                if EnumDynamicTimeZoneInformation(i, &mut zone) != 0 {
                    break None;
                }
                if zone
                    .TimeZoneKeyName
                    .iter()
                    .copied()
                    .take_while(|c| *c != 0)
                    .eq(key.encode_utf16())
                {
                    CACHE.set(Some((idx, zone)));
                    break Some(zone);
                }
                i += 1;
            }
        };
        if let Some(zone) = zone
            && SystemTimeToTzSpecificLocalTimeEx(&zone, &utc, &mut time) != 0
        {
            return format!("{:02}:{:02}", time.wHour, time.wMinute);
        }
    }
    "—".into()
}
fn moon(ms: u64) -> (String, String) {
    // Approximate phase using the mean synodic month from the January 2000 new moon.
    let cycle = ((ms as f64 / 86400000. - 10962.76) / 29.53058885).rem_euclid(1.);
    let phase = [
        "New moon",
        "Waxing",
        "First qtr",
        "Waxing",
        "Full moon",
        "Waning",
        "Last qtr",
        "Waning",
    ][(cycle * 8.).round() as usize % 8];
    (
        format!("{:.0}%", 50. * (1. - (cycle * std::f64::consts::TAU).cos())),
        phase.into(),
    )
}
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
fn month_info(now: &SYSTEMTIME, delta: i32) -> (i32, i32, i32, i32) {
    let count = i32::from(now.wYear) * 12 + i32::from(now.wMonth) - 1 + delta;
    let year = count / 12;
    let month = count % 12 + 1;
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    let prior = year - 1;
    let first = (365 * prior + prior / 4 - prior / 100
        + prior / 400
        + days[..month as usize - 1].iter().sum::<i32>())
        % 7;
    (year, month, first, days[month as usize - 1])
}
#[test]
fn leap_year_calendar() {
    let now = SYSTEMTIME {
        wYear: 2024,
        wMonth: 1,
        ..Default::default()
    };
    assert_eq!(month_info(&now, 1), (2024, 2, 3, 29));
    assert_eq!(month_info(&now, -1), (2023, 12, 4, 31));
}
