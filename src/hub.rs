//! Local island activities. Only the UI thread owns this state.
use crate::{Action, media, shelf, tasks, timer};
use std::{cell::RefCell, fs, io, path::PathBuf};
use windows_sys::Win32::{
    Foundation::{HWND, SYSTEMTIME},
    System::SystemInformation::GetLocalTime,
};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Timer,
    Widgets,
    Tasks,
    Music,
    Shelf,
    Presets,
    Calendar,
    Ask,
    Today,
    Clipboard,
}
pub const TABS: [(Page, &str); 8] = [
    (Page::Timer, "Timer"),
    (Page::Widgets, "Widgets"),
    (Page::Tasks, "Tasks"),
    (Page::Music, "Music"),
    (Page::Shelf, "Shelf"),
    (Page::Today, "Today"),
    (Page::Clipboard, "Clipboard"),
    (Page::Ask, "Ask Ember"),
];
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cmd {
    Switch(Page),
    Next(i32),
    Add,
    Edit(usize),
    Toggle(usize),
    Remove(usize),
    Copy(usize),
    Paste,
    Play(media::Control),
    Cycle(usize),
    Tile(usize, bool),
    Month(i32),
    DismissNotice,
    Extra(crate::extras::Op),
}
pub const LIMIT: usize = 48;
pub const WIDGETS: [&str; 11] = [
    "Water",
    "Battery",
    "World clock",
    "Calendar",
    "Tasks",
    "Moon",
    "Weather",
    "Next prayer",
    "Countdown",
    "Focus today",
    "This week",
];
pub const CITIES: [(&str, &str); 12] = [
    ("London", "GMT Standard Time"),
    ("New York", "Eastern Standard Time"),
    ("Singapore", "Singapore Standard Time"),
    ("Tokyo", "Tokyo Standard Time"),
    ("Sydney", "AUS Eastern Standard Time"),
    ("Los Angeles", "Pacific Standard Time"),
    ("Paris", "Romance Standard Time"),
    ("UTC", "UTC"),
    ("Jakarta", "SE Asia Standard Time"),
    ("Kuala Lumpur", "Singapore Standard Time"),
    ("Manila", "Singapore Standard Time"),
    ("Mecca", "Arab Standard Time"),
];
#[derive(Debug, Clone, PartialEq)]
pub struct Task {
    pub title: String,
    pub done: bool,
    pub due: u64,
    pub notified: bool,
}
#[derive(Debug, PartialEq)]
pub struct Data {
    pub tasks: Vec<Task>,
    pub files: Vec<PathBuf>,
    pub widgets: [usize; 2],
    pub city: usize,
    pub day: u32,
    pub cups: u16,
    pub focus: u32,
    pub sessions: u32,
}
impl Default for Data {
    fn default() -> Self {
        Self {
            tasks: vec![],
            files: vec![],
            widgets: [0, 1],
            city: 0,
            day: 0,
            cups: 0,
            focus: 0,
            sessions: 0,
        }
    }
}
impl Data {
    fn encode(&self) -> String {
        use std::fmt::Write;
        let mut s = format!(
            "1 {} {} {} {} {} {} {}\n",
            self.widgets[0],
            self.widgets[1],
            self.city,
            self.day,
            self.cups,
            self.focus,
            self.sessions
        );
        for t in &self.tasks {
            writeln!(s, "T {} {} {} {}", t.done, t.due, t.notified, t.title).unwrap();
        }
        for p in &self.files {
            writeln!(s, "F {}", p.display()).unwrap();
        }
        s
    }
    fn decode(s: &str) -> Option<Self> {
        let mut lines = s.lines();
        let mut head = lines.next()?.split_whitespace();
        if head.next()? != "1" {
            return None;
        }
        let mut d = Self {
            widgets: [head.next()?.parse().ok()?, head.next()?.parse().ok()?],
            city: head.next()?.parse().ok()?,
            day: head.next()?.parse().ok()?,
            cups: head.next()?.parse().ok()?,
            focus: head.next().unwrap_or("0").parse().ok()?,
            sessions: head.next().unwrap_or("0").parse().ok()?,
            ..Default::default()
        };
        if head.next().is_some()
            || d.city >= CITIES.len()
            || d.widgets.iter().any(|i| *i >= WIDGETS.len())
            || d.widgets[0] == d.widgets[1]
            || d.cups > 99
        {
            return None;
        }
        for line in lines {
            if let Some(rest) = line.strip_prefix("T ") {
                let mut f = rest.splitn(4, ' ');
                let t = Task {
                    done: f.next()?.parse().ok()?,
                    due: f.next()?.parse().ok()?,
                    notified: f.next()?.parse().ok()?,
                    title: f.next()?.to_owned(),
                };
                if t.title.is_empty()
                    || t.title.chars().count() > 120
                    || t.due > 253402300799999
                    || d.tasks.len() >= LIMIT
                {
                    return None;
                }
                d.tasks.push(t);
            } else if let Some(path) = line.strip_prefix("F ") {
                let p = PathBuf::from(path);
                if !p.is_absolute()
                    || path.contains('\0')
                    || path.len() > 4096
                    || d.files.len() >= LIMIT
                {
                    return None;
                }
                d.files.push(p);
            } else {
                return None;
            }
        }
        Some(d)
    }
    fn save(&self) -> io::Result<()> {
        if cfg!(test) {
            return Ok(());
        }
        let dir = timer::directory()?;
        fs::create_dir_all(&dir)?;
        let tmp = dir.join("activities.tmp");
        fs::write(&tmp, self.encode())?;
        fs::rename(tmp, dir.join("activities.txt"))
    }
    fn notify(&mut self, now: u64) -> Option<String> {
        let mut title = None;
        let mut count = 0;
        for task in &mut self.tasks {
            if !task.done && !task.notified && task.due != 0 && task.due <= now {
                task.notified = true;
                count += 1;
                title.get_or_insert_with(|| task.title.clone());
            }
        }
        if count > 1 {
            Some(format!("{count} tasks due"))
        } else {
            title
        }
    }
    fn roll_day(&mut self, key: u32) {
        if self.day != key {
            self.cups = 0;
            self.focus = 0;
            self.sessions = 0;
            self.day = key;
        }
    }
}
#[derive(Default)]
pub struct Hub {
    pub page: Page,
    pub calendar_parent: Option<Page>,
    pub data: Data,
    pub offset: usize,
    pub month: i32,
    pub message: String,
    pub message_until: u64,
    reminder: bool,
    pub unsaved: bool,
}
thread_local! {static HUB:RefCell<Hub>=RefCell::default();}
pub fn read<T>(f: impl FnOnce(&Hub) -> T) -> T {
    HUB.with_borrow(f)
}
pub fn page() -> Page {
    read(|h| h.page)
}
pub fn local() -> SYSTEMTIME {
    let mut st = SYSTEMTIME::default();
    unsafe { GetLocalTime(&mut st) };
    st
}
fn day() -> u32 {
    let s = local();
    u32::from(s.wYear) * 10000 + u32::from(s.wMonth) * 100 + u32::from(s.wDay)
}
pub fn load() {
    if let Ok(dir) = timer::directory() {
        let file = dir.join("activities.txt");
        if file.metadata().is_ok_and(|m| m.len() <= 256 * 1024)
            && let Ok(raw) = fs::read_to_string(file)
            && let Some(data) = Data::decode(&raw)
        {
            HUB.with_borrow_mut(|h| h.data = data);
        }
    }
    tick();
}
impl Hub {
    pub fn count(&self) -> usize {
        if self.page == Page::Tasks {
            self.data.tasks.len() + crate::extras::read(|e| e.events.len())
        } else {
            self.data.files.len()
        }
    }
    fn save(&mut self) {
        self.unsaved = self.data.save().is_err();
    }
    fn say(&mut self, s: &str) {
        self.reminder = false;
        self.message = s.to_owned();
        self.message_until = timer::now() + 2000;
    }
    pub fn notice(&self) -> Option<&str> {
        if self.unsaved {
            Some("Changes not saved")
        } else if self.message_until > timer::now() {
            Some(&self.message)
        } else {
            None
        }
    }
}
pub fn notify(message: &str) {
    HUB.with_borrow_mut(|h| h.say(message));
}
pub fn tick() {
    let now = timer::now();
    let event = crate::extras::reminder(now);
    HUB.with_borrow_mut(|h| {
        h.data.roll_day(day());
        if let Some(title) = event {
            crate::extras::record(&title);
            if !timer::current().quiet {
                h.say(&title);
                h.reminder = true;
                h.message_until = now + 5000;
            }
        }
        if let Some(title) = h.data.notify(now) {
            crate::extras::record(&title);
            if !timer::current().quiet {
                h.say(&title);
                h.reminder = true;
                h.message_until = now + 5000;
            }
            h.save();
        }
    });
}
pub fn delay(visible: bool) -> Option<u32> {
    let now = timer::now();
    read(|h| {
        let due = h
            .data
            .tasks
            .iter()
            .filter(|t| !t.done && !t.notified && t.due > 0)
            .map(|t| t.due)
            .min();
        let expiry = (visible && h.message_until > now).then_some(h.message_until);
        due.into_iter()
            .chain(crate::extras::deadline())
            .chain(expiry)
            .min()
            .map(|end| end.saturating_sub(now).clamp(1, 86_400_000) as u32)
    })
}
pub fn switch(hwnd: HWND, p: Page) {
    if p != page() {
        if p != Page::Ask {
            crate::ask::close();
        }
        crate::extras::leave(p);
        media::leave(hwnd);
        HUB.with_borrow_mut(|h| {
            if p == Page::Calendar {
                h.calendar_parent = Some(h.page);
            }
            h.page = p;
            h.offset = 0;
            h.month = 0;
            if !h.reminder {
                h.message_until = 0;
            }
        });
        if p == Page::Music {
            media::enter(hwnd);
        }
    }
}
pub fn commit(task: Task, idx: Option<usize>) {
    HUB.with_borrow_mut(|h| {
        if let Some(i) = idx {
            if let Some(row) = h.data.tasks.get_mut(i) {
                *row = task;
            }
        } else if h.data.tasks.len() < LIMIT {
            h.data.tasks.insert(0, task);
        }
        h.save();
    });
}
pub fn receive(hwnd: HWND, files: Vec<PathBuf>) {
    switch(hwnd, Page::Shelf);
    HUB.with_borrow_mut(|h| {
        let mut added = 0;
        for file in files {
            if h.data.files.len() >= LIMIT {
                break;
            }
            if file.is_absolute()
                && file
                    .to_str()
                    .is_some_and(|p| p.len() <= 4096 && !p.contains(['\r', '\n']))
                && !h.data.files.contains(&file)
            {
                h.data.files.insert(0, file);
                added += 1;
            }
        }
        h.offset = 0;
        if added > 0 {
            h.save();
        } else if h.data.files.len() >= LIMIT {
            h.say("Shelf is full")
        } else {
            h.say("No new files")
        }
    });
}
pub fn run(hwnd: HWND, cmd: Cmd) {
    use Cmd::*;
    match cmd {
        Extra(op) => crate::extras::run(hwnd, op),
        DismissNotice => HUB.with_borrow_mut(|h| h.message_until = 0),
        Switch(p) => switch(hwnd, p),
        Play(control) => media::request(hwnd, control),
        Paste => match shelf::paste(hwnd) {
            Some(paths) => receive(hwnd, paths),
            None => HUB.with_borrow_mut(|h| h.say("Copy files in Explorer first")),
        },
        Copy(i) => {
            let path = read(|h| h.data.files.get(i).cloned());
            if let Some(path) = path {
                if !path.exists() {
                    HUB.with_borrow_mut(|h| h.say("Original file unavailable"));
                    return;
                }
                let ok = shelf::copy(hwnd, &path);
                HUB.with_borrow_mut(|h| h.say(if ok { "File copied" } else { "Can't copy file" }));
            }
        }
        Add if read(|h| h.data.tasks.len() >= LIMIT) => {
            HUB.with_borrow_mut(|h| h.say("Task list full"))
        }
        Add | Edit(_) => {
            let idx = if let Edit(i) = cmd { Some(i) } else { None };
            let item = read(|h| idx.and_then(|i| h.data.tasks.get(i).cloned()));
            tasks::open(hwnd, idx, item);
        }
        Tile(i, _) if read(|h| h.data.widgets[i]) == 3 => switch(hwnd, Page::Calendar),
        Tile(i, _) if read(|h| h.data.widgets[i]) == 4 => switch(hwnd, Page::Tasks),
        Tile(i, _) if read(|h| h.data.widgets[i]) == 10 => switch(hwnd, Page::Today),
        Tile(i, true) if read(|h| h.data.widgets[i] == 6) => {
            let city = read(|h| h.data.city);
            crate::extras::run(hwnd, crate::extras::Op::Weather(city));
        }
        _ => HUB.with_borrow_mut(|h| {
            match cmd {
                Next(n) => {
                    let pages = h.count().div_ceil(3).max(1);
                    h.offset = ((h.offset / 3) as i32 + n).rem_euclid(pages as i32) as usize * 3;
                    return;
                }
                Month(n) => {
                    h.month = (h.month + n).clamp(-120, 120);
                    return;
                }
                Toggle(i) => {
                    if let Some(t) = h.data.tasks.get_mut(i) {
                        t.done = !t.done;
                    }
                }
                Remove(i) => {
                    if h.page == Page::Tasks {
                        if i < h.data.tasks.len() {
                            h.data.tasks.remove(i);
                        }
                    } else if i < h.data.files.len() {
                        h.data.files.remove(i);
                    }
                    if h.offset >= h.count() {
                        h.offset = h.offset.saturating_sub(3);
                    }
                }
                Cycle(i) => {
                    let widgets = &mut h.data.widgets;
                    loop {
                        widgets[i] = (widgets[i] + 1) % WIDGETS.len();
                        if widgets[i] != widgets[1 - i] {
                            break;
                        }
                    }
                }
                Tile(i, plus) => match h.data.widgets[i] {
                    0 => {
                        h.data.roll_day(day());
                        h.data.cups = if plus {
                            (h.data.cups + 1).min(99)
                        } else {
                            h.data.cups.saturating_sub(1)
                        };
                    }
                    2 | 6 | 7 => {
                        h.data.city =
                            (h.data.city + if plus { 1 } else { CITIES.len() - 1 }) % CITIES.len()
                    }
                    _ => {
                        h.say("Tap the heading to change");
                        return;
                    }
                },
                _ => return,
            }
            h.save();
        }),
    }
}

pub fn log_focus(minutes: u64) {
    crate::extras::record(&format!("{minutes} min focus completed"));
    HUB.with_borrow_mut(|h| {
        h.data.roll_day(day());
        h.data.focus = h.data.focus.saturating_add(minutes as u32);
        h.data.sessions = h.data.sessions.saturating_add(1);
        h.save();
    });
}
pub fn tab(page: Page) -> usize {
    let p = match page {
        Page::Calendar => Page::Widgets,
        Page::Presets => Page::Timer,
        _ => page,
    };
    TABS.iter().position(|t| t.0 == p).unwrap_or(0)
}
pub fn adjacent(delta: i32) -> Action {
    let i = (tab(page()) as i32 + delta).rem_euclid(TABS.len() as i32) as usize;
    Action::Activity(Cmd::Switch(TABS[i].0))
}
pub const TAB_LEFT: i32 = 32;
pub const TAB_WIDTH: i32 = 34;
pub const DIVIDER: i32 = 419;
pub const BODY_OFFSET: i32 = 13;
pub const UTILITIES: [(Action, &str); 3] = [
    (Action::Hide, "Hide to tray"),
    (Action::Customize, "Settings"),
    (Action::Collapse, "Collapse"),
];

pub fn hit(x: i32, y: i32) -> Option<Action> {
    use crate::extras::Op;
    use Cmd::*;
    let command = |c| Some(Action::Activity(c));
    let p = page();
    let back = || command(Switch(read(|h| h.calendar_parent.unwrap_or(Page::Widgets))));
    if y < 41 {
        if x >= 500 {
            return UTILITIES.get(((x - 500) / 34) as usize).map(|item| item.0);
        }
        if (TAB_LEFT..TAB_LEFT + TAB_WIDTH * TABS.len() as i32).contains(&x) {
            let tab = TABS[((x - TAB_LEFT) / TAB_WIDTH) as usize].0;
            return command(Switch(tab));
        }
        if !(309..500).contains(&x) {
            return None;
        }
        if p != Page::Timer && timer::current().alert(timer::now()) {
            return command(Switch(Page::Timer));
        }
        if read(|h| h.notice().is_some()) {
            return if read(|h| h.unsaved) {
                None
            } else {
                command(DismissNotice)
            };
        }
        if (318..390).contains(&x) {
            return match p {
                Page::Calendar => command(Month(if x < 354 { -1 } else { 1 })),
                Page::Ask => command(Extra(Op::Reset)),
                Page::Today => command(Extra(Op::Sync)),
                Page::Clipboard => command(Extra(Op::Clipboard)),
                Page::Shelf => command(Paste),
                Page::Tasks => command(Add),
                Page::Presets => command(Switch(Page::Timer)),
                _ => None,
            };
        }
        return None;
    }
    if x >= DIVIDER {
        return if p == Page::Calendar {
            back()
        } else {
            command(Switch(Page::Calendar))
        };
    }
    if p == Page::Timer {
        return match (x, y) {
            (38..=157, 131..=171) => Some(Action::Primary),
            (159..=280, 131..=171) => {
                if timer::current().timer == timer::Timer::Idle {
                    command(Switch(Page::Presets))
                } else {
                    Some(Action::Clear)
                }
            }
            (282..=404, 131..=171) => Some(Action::Quiet),
            _ => None,
        };
    }
    if p == Page::Music {
        if (202..358).contains(&x) && (123..172).contains(&y) && media::track().active {
            return command(Play(match x {
                ..254 => media::Control::Prev,
                254..306 => media::Control::Toggle,
                _ => media::Control::Next,
            }));
        }
        return None;
    }
    let y = y - BODY_OFFSET;
    if !(45..151).contains(&y) {
        return None;
    }
    if x < 52 {
        return Some(adjacent(-1));
    }
    if x >= 388 {
        return Some(adjacent(1));
    }
    match p {
        Page::Calendar if x < 147 => back(),
        Page::Ask => {
            if y >= 118 {
                command(Extra(if x < 152 {
                    Op::Ask(false)
                } else if x < 272 {
                    Op::Ask(true)
                } else {
                    Op::CopyAnswer
                }))
            } else {
                command(Extra(Op::Scroll(if x < 220 { -1 } else { 1 })))
            }
        }
        Page::Today | Page::Clipboard => {
            if x < 154 {
                if y < 106 {
                    return command(Extra(if p == Page::Today {
                        Op::Notifications
                    } else {
                        Op::Clipboard
                    }));
                }
                return command(Extra(Op::Scroll(if x < 104 { -1 } else { 1 })));
            }
            if p == Page::Clipboard {
                crate::extras::read(|e| {
                    let (top, step) = if e.status.is_empty() {
                        (48, 35)
                    } else {
                        (58, 31)
                    };
                    if y < top {
                        return None;
                    }
                    let index = e.offset * 3 + ((y - top) / step) as usize;
                    if index >= e.clips.len() {
                        return None;
                    }
                    command(Extra(Op::CopyClip(index)))
                })
            } else {
                command(Switch(Page::Calendar))
            }
        }
        Page::Presets => {
            let i = ((y - 45) / 53) * 4 + (x - 52) / 84;
            Some(Action::Preset(timer::PRESETS[i as usize]))
        }
        Page::Widgets => {
            let i = usize::from(x >= 220);
            if y < 77 {
                command(Cycle(i))
            } else {
                command(Tile(i, x >= if i == 0 { 134 } else { 306 }))
            }
        }
        Page::Tasks | Page::Shelf => {
            if p == Page::Shelf && read(Hub::count) == 0 {
                return command(Paste);
            }
            if x < 173 {
                if y >= 112 && read(Hub::count) > 3 {
                    return command(Next(if x < 109 { -1 } else { 1 }));
                }
                if y >= 112 {
                    return command(if p == Page::Tasks { Add } else { Paste });
                }
                return None;
            }
            let i = read(|h| h.offset + ((y - 45) / 36) as usize);
            if i >= read(Hub::count) {
                return None;
            }
            if p == Page::Tasks && i >= read(|h| h.data.tasks.len()) {
                return command(Switch(Page::Calendar));
            }
            command(if x >= 358 {
                Remove(i)
            } else if p == Page::Shelf {
                Copy(i)
            } else if x < 204 {
                Toggle(i)
            } else {
                Edit(i)
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip_reminder_fires_once() {
        let mut d = Data::default();
        d.tasks.push(Task {
            title: "Call Sam – 2 pm".into(),
            due: 1200,
            done: false,
            notified: false,
        });
        d.files.push(PathBuf::from(r"C:\Work files\test.txt"));
        d.widgets = [3, 0];
        d.roll_day(20261217);
        d.cups = 5;
        assert_eq!(d.notify(1199), None);
        let mut saved = Data::decode(&d.encode()).unwrap();
        assert_eq!(saved, d);
        assert_eq!(saved.notify(1500).as_deref(), Some("Call Sam – 2 pm"));
        assert_eq!(Data::decode(&saved.encode()).unwrap().notify(2000), None);
        saved.roll_day(20261218);
        assert_eq!(saved.cups, 0);
    }
    #[test]
    fn reject_invalid_state() {
        for raw in [
            "1 0 0 0 0 0",
            "1 0 1 12 0 0",
            "1 0 1 0 0 0\nF relative.txt",
            "1 1 4 0 0 0\nT false invalid false test",
        ] {
            assert!(Data::decode(raw).is_none());
        }
    }
}
