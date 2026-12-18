use crate::{
    hub::{self, Page},
    services, tasks, timer,
};
use std::{
    cell::RefCell,
    sync::mpsc::{Receiver, channel},
};
use windows::{
    ApplicationModel::DataTransfer::{Clipboard, ClipboardHistoryItemsResultStatus},
    UI::Notifications::{
        Management::{UserNotificationListener, UserNotificationListenerAccessStatus},
        NotificationKinds,
    },
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
    core::HSTRING,
};
use windows_sys::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{PostMessageW, WM_APP},
};
pub const READY: u32 = WM_APP + 11;
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Op {
    Ask(bool),
    CopyAnswer,
    Reset,
    Clipboard,
    CopyClip(usize),
    Sync,
    Notifications,
    Weather(usize),
    Scroll(i32),
}
#[derive(Default)]
pub struct Extra {
    pub answer: String,
    pub input_pages: Vec<String>,
    pub output_pages: Vec<String>,
    pub target: String,
    pub history: Vec<(String, String)>,
    pub clips: Vec<String>,
    pub notifications: Vec<String>,
    recent: Vec<String>,
    pub events: Vec<(u64, String)>,
    pub sky: Option<(usize, String, String)>,
    pub status: String,
    pub offset: usize,
    pub page: Option<Page>,
    pending: Option<Receiver<Result<Output, String>>>,
    alerted: Vec<(u64, String)>,
    generation: u64,
}
enum Output {
    Chat(String, String, String),
    Clips(Vec<String>),
    Events(Vec<(u64, String)>),
    Notices(Vec<String>),
    Sky(usize, String, String),
}
thread_local! {static STATE:RefCell<Extra>=RefCell::default();}
pub fn read<T>(f: impl FnOnce(&Extra) -> T) -> T {
    STATE.with_borrow(f)
}
fn status(s: &str) {
    STATE.with_borrow_mut(|e| e.status = s.into());
}
pub fn busy() -> bool {
    read(|e| e.pending.is_some())
}
pub fn leave(page: Page) {
    STATE.with_borrow_mut(|e| {
        e.offset = 0;
        e.status.clear();
        if page != Page::Clipboard {
            e.clips.clear()
        }
        if page != Page::Today {
            e.notifications.clear()
        }
        if page != Page::Ask {
            e.answer.clear();
            e.input_pages.clear();
            e.output_pages.clear();
            e.target.clear();
            e.history.clear();
        }
        if e.page != Some(page) {
            e.generation += 1;
        }
    });
}
fn job(hwnd: HWND, f: impl FnOnce() -> Result<Output, String> + Send + 'static) {
    let (tx, rx) = channel();
    let window = hwnd as usize;
    if read(|e| e.pending.is_some()) {
        status("Please wait for the previous request");
        return;
    }
    STATE.with_borrow_mut(|e| {
        e.page = Some(hub::page());
        e.pending = Some(rx);
        e.status = "Loading…".into();
    });
    let id = read(|e| e.generation);
    if std::thread::Builder::new()
        .name("Ember service".into())
        .spawn(move || {
            let result = f();
            if tx.send(result).is_ok() {
                unsafe {
                    PostMessageW(window as HWND, READY, id as usize, 0);
                }
            }
        })
        .is_err()
    {
        STATE.with_borrow_mut(|e| {
            e.pending = None;
            e.status = "Unable to start service".into()
        });
    }
}
pub fn complete(id: usize) {
    STATE.with_borrow_mut(|e| {
        let Some(received) = e.pending.as_ref().and_then(|r| r.try_recv().ok()) else {
            return;
        };
        e.pending = None;
        if id != e.generation as usize {
            e.status.clear();
            return;
        }
        e.offset = 0;
        e.status.clear();
        match received {
            Err(msg) => e.status = msg,
            Ok(Output::Chat(q, lang, a)) => {
                if lang.is_empty() && !q.ends_with('=') {
                    e.history.push((q.clone(), a.clone()));
                    if e.history.len() > 4 {
                        e.history.remove(0);
                    }
                }
                e.input_pages = if lang.is_empty() {
                    Vec::new()
                } else {
                    crate::render::text_pages(&q, true)
                };
                e.output_pages = crate::render::text_pages(&a, !lang.is_empty());
                e.answer = a;
                e.target = lang;
            }
            Ok(Output::Clips(v)) => {
                e.clips = v;
                if e.clips.is_empty() {
                    e.status = "No text clips in Windows history".into()
                }
            }
            Ok(Output::Events(v)) => {
                e.events = v;
                e.alerted.retain(|ev| e.events.contains(ev));
                e.status = format!("{} calendar events this week", e.events.len());
            }
            Ok(Output::Notices(v)) => {
                e.notifications = v;
                e.status = format!("{} recent notifications", e.notifications.len());
            }
            Ok(Output::Sky(i, value, detail)) => e.sky = Some((i, value, detail)),
        }
    });
}
fn windows_data(clips: bool) -> windows::core::Result<Output> {
    let mut entries = Vec::new();
    if clips {
        let result = Clipboard::GetHistoryItemsAsync()?.join()?;
        if result.Status()? != ClipboardHistoryItemsResultStatus::Success {
            return Err(windows::core::Error::from_hresult(windows::core::HRESULT(
                -1,
            )));
        }
        let items = result.Items()?;
        for i in 0..items.Size()?.min(25) {
            let view = items.GetAt(i)?.Content()?;
            if !view.Contains(&HSTRING::from("Text"))? {
                continue;
            }
            if let Ok(s) = view.GetTextAsync().and_then(|op| op.join())
                && s.len() <= 8192
                && !s.is_empty()
            {
                entries.push(s.to_string_lossy());
            }
        }
        return Ok(Output::Clips(entries));
    }
    let listener = UserNotificationListener::Current()?;
    if listener.GetAccessStatus()? != UserNotificationListenerAccessStatus::Allowed {
        return Err(windows::core::Error::from_hresult(windows::core::HRESULT(
            -1,
        )));
    }
    let items = listener
        .GetNotificationsAsync(NotificationKinds::Toast)?
        .join()?;
    for i in 0..items.Size()?.min(24) {
        let Ok(binding) = items
            .GetAt(i)?
            .Notification()?
            .Visual()?
            .GetBinding(&HSTRING::from("ToastGeneric"))
        else {
            continue;
        };
        let text = binding.GetTextElements()?;
        if text.Size()? > 0 {
            entries.push(
                text.GetAt(0)?
                    .Text()?
                    .to_string_lossy()
                    .chars()
                    .take(150)
                    .collect(),
            );
        }
    }
    Ok(Output::Notices(entries))
}
// Windows requires the consent request to start on the UI thread. Keep
// this apartment alive until shutdown and wait for the response off-thread.
struct UiApartment;
impl Drop for UiApartment {
    fn drop(&mut self) {
        unsafe {
            RoUninitialize();
        }
    }
}
fn notifications(hwnd: HWND) {
    use windows::Win32::System::WinRT::RO_INIT_SINGLETHREADED;
    thread_local! {
        static UI: Option<UiApartment> = unsafe { RoInitialize(RO_INIT_SINGLETHREADED) }.ok().map(|_|UiApartment);
    }
    if read(|e| e.pending.is_some()) {
        return;
    }
    let access = UI.with(|apt| {
        apt.as_ref()?;
        UserNotificationListener::Current()
            .ok()?
            .RequestAccessAsync()
            .ok()
    });
    let Some(access) = access else {
        status("Windows alerts need the packaged app and permission");
        return;
    };
    job(hwnd, move || {
        unsafe { RoInitialize(RO_INIT_MULTITHREADED) }
            .map_err(|_| "Windows service unavailable")?;
        let _apt = UiApartment;
        if access.join().ok() != Some(UserNotificationListenerAccessStatus::Allowed) {
            return Err("Windows notification access is off".into());
        }
        windows_data(false).map_err(|_| "Cannot read Windows notifications".into())
    });
}
pub fn run(hwnd: HWND, op: Op) {
    match op {
        Op::Ask(translate) => crate::ask::open(hwnd, translate),
        Op::CopyAnswer | Op::CopyClip(_) => {
            let text = read(|e| {
                if let Op::CopyClip(i) = op {
                    e.clips.get(i).cloned().unwrap_or_default()
                } else {
                    e.answer.clone()
                }
            });
            if !text.is_empty() {
                status(if crate::shelf::text(hwnd, &text) {
                    "Copied"
                } else {
                    "Clipboard busy"
                })
            }
        }
        Op::Reset => STATE.with_borrow_mut(|e| {
            e.answer.clear();
            e.history.clear();
            e.status.clear();
            e.input_pages.clear();
            e.output_pages.clear();
            e.target.clear();
            e.offset = 0;
            e.generation += 1;
        }),
        Op::Weather(i) => job(hwnd, move || {
            services::weather(i).map(|(a, b)| Output::Sky(i, a, b))
        }),
        Op::Sync => job(hwnd, || services::calendar().map(Output::Events)),
        Op::Notifications => notifications(hwnd),
        Op::Clipboard => job(hwnd, move || {
            unsafe { RoInitialize(RO_INIT_MULTITHREADED) }
                .map_err(|_| "Windows service unavailable")?;
            let _apt = UiApartment;
            windows_data(true).map_err(|_| "Enable Windows clipboard history (Win+V)".into())
        }),
        Op::Scroll(direction) => STATE.with_borrow_mut(|e| {
            let n = match hub::page() {
                Page::Ask => e.output_pages.len().max(e.input_pages.len()),
                Page::Today => agenda(e).len().div_ceil(3),
                _ => e.clips.len().div_ceil(3),
            };
            e.offset = (e.offset as i32 + direction).rem_euclid(n.max(1) as i32) as usize;
        }),
    }
}
pub fn submit(hwnd: HWND, q: String, target: String) {
    if target.is_empty() && q.ends_with('=') && !q.contains(|c: char| c.is_ascii_alphabetic()) {
        let a = services::math(&q).unwrap_or_else(|s| s);
        STATE.with_borrow_mut(|e| {
            e.input_pages.clear();
            e.output_pages = vec![a.clone()];
            e.answer = a;
            e.offset = 0;
            e.target.clear();
            e.status.clear();
        });
        return;
    }
    let context = read(|e| e.history.clone());
    job(hwnd, move || {
        let answer = if target.is_empty() && q.ends_with('=') {
            services::currency(&q)?
        } else {
            services::gemini(&q, &target, &context)?
        };
        Ok(Output::Chat(q, target, answer))
    });
}
pub fn record(title: &str) {
    let when = tasks::display(timer::now());
    STATE.with_borrow_mut(|e| {
        e.recent
            .insert(0, format!("{}   {title}", when.get(11..).unwrap_or("")));
        e.recent.truncate(24);
    });
}
pub fn week(e: &Extra) -> Vec<(u64, String)> {
    let now = timer::now();
    let mut events = e
        .events
        .iter()
        .filter(|(start, _)| *start >= now && *start <= now + 604800000)
        .cloned()
        .collect::<Vec<_>>();
    hub::read(|h| {
        for t in &h.data.tasks {
            if !t.done && t.due >= now && t.due <= now + 604800000 {
                events.push((t.due, t.title.clone()));
            }
        }
    });
    events.sort_by_key(|t| t.0);
    events
}
pub fn agenda(e: &Extra) -> Vec<String> {
    let mut list: Vec<String> = week(e)
        .iter()
        .map(|(ms, name)| format!("{}   {}", tasks::display(*ms).get(5..).unwrap_or(""), name))
        .collect();
    list.extend(e.notifications.iter().map(|t| format!("•   {t}")));
    list.extend(e.recent.iter().map(|t| format!("•   {t}")));
    list
}
pub fn deadline() -> Option<u64> {
    read(|e| {
        e.events
            .iter()
            .filter(|event| !e.alerted.contains(event))
            .map(|t| t.0.saturating_sub(600000))
            .min()
    })
}
pub fn reminder(now: u64) -> Option<String> {
    STATE.with_borrow_mut(|e| {
        let mut note = None;
        for ev in &e.events {
            if ev.0 <= now + 600000 && !e.alerted.contains(ev) {
                if ev.0 > now {
                    note = Some(ev.1.clone());
                }
                e.alerted.push(ev.clone());
            }
        }
        note
    })
}

#[cfg(test)]
#[test]
fn calendar_rows_and_reminders() {
    use crate::hub::{Cmd, Page};
    use std::ptr::null_mut;
    let now = timer::now();
    let start = now + 900_000;
    STATE.with_borrow_mut(|e| e.events.push((start, "Team sync".into())));
    assert_eq!(deadline(), Some(start - 600_000));
    assert_eq!(reminder(now), None);
    assert_eq!(reminder(now + 300_000).as_deref(), Some("Team sync"));
    assert_eq!(reminder(now + 300_001), None);
    assert!(read(|e| agenda(e)[0].contains("Team sync")));
    hub::switch(null_mut(), Page::Tasks);
    assert_eq!(hub::read(|h| h.count()), 1);
    assert_eq!(
        hub::hit(370, 60),
        Some(crate::Action::Activity(Cmd::Switch(Page::Calendar)))
    );
}
