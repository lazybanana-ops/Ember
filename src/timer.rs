use std::{
    cell::Cell,
    fs, io,
    time::{SystemTime, UNIX_EPOCH},
};
pub const PRESETS: [u64; 8] = [1, 3, 5, 10, 15, 25, 45, 60];
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Duration(u64);
impl Default for Duration {
    fn default() -> Self {
        Self(5)
    }
}
#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub enum Timer {
    #[default]
    Idle,
    Running(u64),
    Paused(u64),
    Finished,
}
#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub struct State {
    pub timer: Timer,
    duration: Duration,
    pub quiet: bool,
    alert_until: u64,
    pub unsaved: bool,
}
thread_local! {static CURRENT:Cell<State>=Cell::default();}
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
pub fn current() -> State {
    CURRENT.get()
}
impl State {
    pub fn minutes(self) -> u64 {
        self.duration.0
    }
    pub fn length(self) -> u64 {
        self.minutes() * 60_000
    }
    pub fn alert(self, t: u64) -> bool {
        self.timer == Timer::Finished && !self.quiet && t < self.alert_until
    }
    pub fn countdown(self, t: u64) -> Option<String> {
        let seconds = match self.timer {
            Timer::Running(end) => end.saturating_sub(t),
            Timer::Paused(ms) => ms,
            _ => return None,
        }
        .div_ceil(1000);
        Some(format!("{:02}:{:02}", seconds / 60, seconds % 60))
    }
    pub fn delay(self, t: u64, visible: bool, minute: u32) -> Option<u32> {
        match self.timer {
            Timer::Running(end) => {
                let ms = end.saturating_sub(t).max(1);
                Some(if visible {
                    ((ms - 1) % 1000 + 1) as u32
                } else {
                    ms.min(self.length()) as u32
                })
            }
            _ if !visible => None,
            _ if self.alert(t) => Some(minute.min((self.alert_until - t).min(5000) as u32)),
            _ => Some(minute),
        }
    }
    fn advance(&mut self, t: u64, action: Option<super::Action>) {
        use super::Action::*;
        use Timer::*;
        if matches!(self.timer,Running(end) if end<=t) {
            self.timer = Finished;
            if !self.quiet {
                self.alert_until = t + 5000;
            }
            if action != Some(Quiet) {
                return;
            }
        }
        match action {
            Some(Preset(minutes)) if self.timer == Idle && PRESETS.contains(&minutes) => {
                self.duration = Duration(minutes);
            }
            Some(Primary) => {
                self.timer = match self.timer {
                    Idle | Finished => Running(t + self.length()),
                    Running(end) => Paused((end - t).min(self.length())),
                    Paused(ms) => Running(t + ms),
                };
                self.alert_until = 0;
            }
            Some(Clear) => {
                self.timer = Idle;
                self.alert_until = 0;
            }
            Some(Quiet) => {
                self.quiet = !self.quiet;
                self.alert_until = 0;
            }
            _ => {}
        }
    }
    fn encode(self) -> String {
        let (kind, value) = match self.timer {
            Timer::Idle => ("idle", 0),
            Timer::Running(end) => ("run", end),
            Timer::Paused(ms) => ("pause", ms),
            Timer::Finished => ("done", 0),
        };
        format!("2 {} {kind} {value} {}", self.quiet, self.minutes())
    }
    fn decode(s: &str) -> Option<Self> {
        let mut fields = s.split_whitespace();
        let version = fields.next()?;
        let quiet = fields.next()?.parse().ok()?;
        let kind = fields.next()?;
        let ms = fields.next()?.parse().ok()?;
        let minutes = match version {
            "1" => 5,
            "2" => fields.next()?.parse().ok()?,
            _ => return None,
        };
        if !PRESETS.contains(&minutes) {
            return None;
        }
        let timer = match (kind, ms) {
            ("idle", 0) => Timer::Idle,
            ("done", 0) => Timer::Finished,
            ("pause", 1..) if ms <= minutes * 60_000 => Timer::Paused(ms),
            ("run", 1..=253402300799999) => Timer::Running(ms),
            _ => return None,
        };
        fields.next().is_none().then_some(Self {
            timer,
            duration: Duration(minutes),
            quiet,
            ..Self::default()
        })
    }
}
pub fn directory() -> io::Result<std::path::PathBuf> {
    Ok(std::path::PathBuf::from(
        std::env::var_os("LOCALAPPDATA")
            .ok_or_else(|| io::Error::other("Missing app data directory"))?,
    )
    .join("Ember"))
}
pub fn load() {
    if let Ok(dir) = directory() {
        let path = dir.join("timer.txt");
        if let Ok(meta) = path.metadata()
            && meta.len() <= 80
            && let Ok(data) = fs::read_to_string(path)
            && let Some(state) = State::decode(&data)
        {
            CURRENT.set(state)
        }
    }
}
fn save(state: State) -> io::Result<()> {
    if cfg!(test) {
        return Ok(());
    }
    let dir = directory()?;
    fs::create_dir_all(&dir)?;
    let tmp = dir.join("timer.tmp");
    fs::write(&tmp, state.encode())?;
    fs::rename(tmp, dir.join("timer.txt"))
}
pub fn sync(action: Option<super::Action>) {
    let before = current();
    let mut state = before;
    state.advance(now(), action);
    if matches!(before.timer, Timer::Running(_)) && state.timer == Timer::Finished {
        crate::hub::log_focus(state.minutes());
    }
    if before != state || state.unsaved {
        state.unsaved = save(state).is_err();
        CURRENT.set(state)
    }
}

#[cfg(test)]
pub fn expire_for_test() {
    CURRENT.set(State {
        timer: Timer::Running(1),
        ..current()
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Action::*;
    fn restart(state: State) -> State {
        State::decode(&state.encode()).unwrap()
    }
    #[test]
    fn timer_preset_survives_relaunch_and_legacy_data() {
        let mut state = State::decode("1 false pause 60000").unwrap();
        assert_eq!(state.minutes(), 5);
        state.advance(10, Some(Clear));
        state.advance(20, Some(Preset(25)));
        state.advance(30, Some(Primary));
        state.advance(60030, Some(Primary));
        let restored = restart(state);
        assert_eq!(restored.minutes(), 25);
        assert_eq!(restored.countdown(9_999_999).as_deref(), Some("24:00"));
        assert!(State::decode("2 false pause 60001 1").is_none());
    }
    #[test]
    fn sleep_and_relaunch() {
        let mut s = State::default();
        s.advance(1, Some(Primary));
        assert_eq!(s.delay(2, false, 0), Some(299999));
        assert_eq!(s.delay(2, true, 0), Some(999));
        s = restart(s);
        s.advance(900000, None);
        assert!(s.alert(900000));
        s.advance(904999, None);
        assert!(!s.alert(905000));
        s = restart(s);
        assert!(!s.alert(900001));
        assert_eq!(s.timer, Timer::Finished);
        s.advance(910000, Some(Primary));
        assert_eq!(s.timer, Timer::Running(1210000));
        s.advance(910001, Some(Clear));
        assert_eq!(s.timer, Timer::Idle);
    }
    #[test]
    fn pause_resume_quiet() {
        let mut s = State::default();
        s.advance(0, Some(Quiet));
        s.advance(0, Some(Primary));
        s.advance(299600, Some(Primary));
        s = restart(s);
        assert_eq!(s.countdown(600000).unwrap(), "00:01");
        assert_eq!(s.delay(600000, false, 0), None);
        s.advance(600000, Some(Primary));
        s.advance(600400, None);
        assert_eq!(s.timer, Timer::Finished);
        assert!(!s.alert(600400));
        s.advance(600401, Some(Quiet));
        assert!(!s.alert(600401));
        assert!(State::decode("1 false pause 999999").is_none());
    }
}
