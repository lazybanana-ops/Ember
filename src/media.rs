//! Resolve the active Windows media session off the UI thread, only on the Music tab.
use std::{
    cell::RefCell,
    sync::Arc,
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    time::Duration,
};
use windows::{
    Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    },
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
};
use windows_sys::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{PostMessageW, WM_APP},
};
pub const CHANGED: u32 = WM_APP + 9;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Control {
    Prev,
    Toggle,
    Next,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Track {
    pub duration: i64,
    pub position: i64,
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub active: bool,
    pub warning: bool,
    pub cover: Option<Arc<[u8]>>,
}
struct Player {
    tx: Sender<Control>,
    rx: Receiver<Track>,
    current: Track,
}
thread_local! {static PLAYER:RefCell<Option<Player>>=const{RefCell::new(None)};}
pub fn track() -> Track {
    PLAYER.with_borrow(|p| p.as_ref().map(|p| p.current.clone()).unwrap_or_default())
}
pub fn request(_hwnd: HWND, c: Control) {
    PLAYER.with_borrow(|p| {
        if let Some(player) = p {
            let _ = player.tx.send(c);
        }
    });
}
pub fn leave(_hwnd: HWND) {
    PLAYER.take();
}
pub fn refresh() -> bool {
    PLAYER.with_borrow_mut(|p| {
        let Some(p) = p else { return false };
        let Some(next) = p.rx.try_iter().last() else {
            return false;
        };
        if p.current == next {
            return false;
        }
        p.current = next;
        true
    })
}
// Read only the active session's thumbnail, on the media thread. Keep one
// small square of pixels and release the stream and decoder immediately.
fn cover_art(
    props: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties,
) -> Option<Arc<[u8]>> {
    use windows::{
        Storage::Streams::DataReader,
        Win32::{Graphics::Imaging::*, System::Com::*},
    };
    let stream = props.Thumbnail().ok()?.OpenReadAsync().ok()?.join().ok()?;
    let count = stream.Size().ok()?;
    if !(1..=4_194_304).contains(&count) {
        return None;
    }
    let reader = DataReader::CreateDataReader(&stream).ok()?;
    if reader.LoadAsync(count as u32).ok()?.join().ok()? != count as u32 {
        return None;
    }
    let mut bytes = vec![0; count as usize];
    reader.ReadBytes(&mut bytes).ok()?;
    unsafe {
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let input = factory.CreateStream().ok()?;
        input.InitializeFromMemory(&bytes).ok()?;
        let decoder = factory
            .CreateDecoderFromStream(&input, std::ptr::null(), WICDecodeMetadataCacheOnDemand)
            .ok()?;
        let frame = decoder.GetFrame(0).ok()?;
        let (mut w, mut h) = (0, 0);
        frame.GetSize(&mut w, &mut h).ok()?;
        if w.min(h) == 0 || w.max(h) > 4096 {
            return None;
        }
        let n = w.min(h);
        let crop = factory.CreateBitmapClipper().ok()?;
        crop.Initialize(
            &frame,
            &WICRect {
                X: ((w - n) / 2) as i32,
                Y: ((h - n) / 2) as i32,
                Width: n as i32,
                Height: n as i32,
            },
        )
        .ok()?;
        let side = crate::render::ART_SIDE as u32;
        let scaler = factory.CreateBitmapScaler().ok()?;
        scaler
            .Initialize(&crop, side, side, WICBitmapInterpolationModeFant)
            .ok()?;
        let source = WICConvertBitmapSource(&GUID_WICPixelFormat32bppBGRA, &scaler).ok()?;
        let mut pixels = vec![0; (side * side * 4) as usize];
        source
            .CopyPixels(std::ptr::null(), side * 4, &mut pixels)
            .ok()?;
        Some(pixels.into())
    }
}

fn read(
    manager: &Manager,
    command: Option<Control>,
    previous: &Track,
) -> windows::core::Result<Track> {
    let session = manager.GetCurrentSession()?;
    let warning = if let Some(c) = command {
        let op = match c {
            Control::Prev => session.TrySkipPreviousAsync(),
            Control::Next => session.TrySkipNextAsync(),
            Control::Toggle => session.TryTogglePlayPauseAsync(),
        };
        !op.and_then(|o| o.join()).unwrap_or(false)
    } else {
        false
    };
    let info = session.GetPlaybackInfo()?;
    let (duration, position) = session
        .GetTimelineProperties()
        .ok()
        .and_then(|t| {
            let start = t.StartTime().ok()?.Duration;
            let duration = t.EndTime().ok()?.Duration.checked_sub(start)? / 10_000_000;
            if !(1..=86400).contains(&duration) {
                return None;
            }
            Some((
                duration,
                (t.Position().ok()?.Duration.saturating_sub(start) / 10_000_000).clamp(0, duration),
            ))
        })
        .unwrap_or_default();
    let playing = info.PlaybackStatus()? == Status::Playing;
    let props = session.TryGetMediaPropertiesAsync().and_then(|o| o.join());
    let short =
        |s: windows::core::HSTRING| s.to_string_lossy().chars().take(160).collect::<String>();
    let title = props
        .as_ref()
        .ok()
        .and_then(|p| p.Title().ok())
        .map(short)
        .unwrap_or_default();
    let artist = props
        .as_ref()
        .ok()
        .and_then(|p| p.Artist().ok())
        .map(short)
        .unwrap_or_default();
    let cover = if previous.active
        && previous.title == title
        && previous.artist == artist
        && previous.duration == duration
        && previous.cover.is_some()
    {
        previous.cover.clone()
    } else {
        props.as_ref().ok().and_then(cover_art)
    };
    Ok(Track {
        cover,
        duration,
        position,
        title: if title.is_empty() {
            "Media session".into()
        } else {
            title
        },
        artist,
        playing,
        active: true,
        warning,
    })
}
fn worker(hwnd: usize, commands: Receiver<Control>, tx: Sender<Track>) {
    let publish = |track| {
        if tx.send(track).is_err() {
            return false;
        }
        unsafe {
            PostMessageW(hwnd as HWND, CHANGED, 0, 0);
        }
        true
    };
    let unavailable = || Track {
        title: "Media unavailable".into(),
        artist: "Windows could not connect".into(),
        ..Default::default()
    };
    if unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_err() {
        publish(unavailable());
        return;
    }
    if let Ok(manager) = Manager::RequestAsync().and_then(|o| o.join()) {
        let mut command = None;
        let mut previous = Track::default();
        loop {
            let track = read(&manager, command, &previous).unwrap_or_else(|_| Track {
                title: "No active player".into(),
                artist: "Start playback in a media app".into(),
                ..Default::default()
            });
            previous = track.clone();
            if !publish(track) {
                break;
            }
            command = match commands.recv_timeout(Duration::from_secs(if command.is_some() {
                1
            } else {
                4
            })) {
                Ok(c) => Some(c),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => break,
            };
        }
    } else {
        publish(unavailable());
    }
    unsafe {
        RoUninitialize();
    }
}
pub fn enter(hwnd: HWND) {
    let (tx, commands) = mpsc::channel();
    let (publish, rx) = mpsc::channel();
    let window = hwnd as usize;
    let started = std::thread::Builder::new()
        .name("Ember media".into())
        .spawn(move || worker(window, commands, publish))
        .is_ok();
    let current = Track {
        title: if started {
            "Finding player…"
        } else {
            "Media unavailable"
        }
        .into(),
        ..Default::default()
    };
    PLAYER.replace(Some(Player { tx, rx, current }));
}
