use std::{cell::RefCell, fs, io, path::Path, rc::Rc};
use windows::{
    Win32::{Foundation::GENERIC_READ, Graphics::Imaging::*, System::Com::*},
    core::HSTRING,
};

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Look {
    pub theme: u8,
    pub style: u8,
    pub effect: u8,
    pub accent: u8,
    pub opacity: u8,
    pub radius: u8,
    pub wide: u8,
    pub mode: u8,
    pub right: u8,
    pub size: u8,
    pub zoom: u8,
    pub x: u8,
    pub y: u8,
    pub art: Option<Rc<Art>>,
}
#[derive(PartialEq, Debug)]
pub struct Art {
    pub w: usize,
    pub h: usize,
    pub pixels: Vec<u8>,
}
pub const EMBER_ACCENT: u8 = 3;
thread_local! {static ACTIVE:RefCell<Look>=RefCell::new(Look {accent:EMBER_ACCENT,..Look::default()});}
pub fn get() -> Look {
    ACTIVE.with_borrow(Clone::clone)
}
pub fn preview(look: Look) {
    ACTIVE.replace(look);
}
#[cfg(not(test))]
use crate::timer::directory;
#[cfg(test)]
pub fn directory() -> io::Result<std::path::PathBuf> {
    Ok(std::env::temp_dir().join(format!("ember-look-test-{}", std::process::id())))
}
pub fn load() {
    if let Ok(dir) = directory() {
        let path = dir.join("look.bin");
        if path.metadata().is_ok_and(|m| m.len() <= 16 + 192 * 192 * 4)
            && let Ok(bytes) = fs::read(path)
            && let Some(look) = Look::decode(&bytes)
        {
            preview(look)
        }
    }
}
pub fn save() -> io::Result<()> {
    let dir = directory()?;
    fs::create_dir_all(&dir)?;
    let tmp = dir.join("look.tmp");
    fs::write(&tmp, get().encode())?;
    fs::rename(tmp, dir.join("look.bin"))
}
impl Look {
    fn encode(&self) -> Vec<u8> {
        let mut data = vec![
            1,
            self.theme + 3 * self.style + 9 * self.effect,
            self.accent,
            self.opacity,
            self.radius,
            self.wide,
            self.mode,
            self.right,
            self.size,
            self.zoom,
            self.x,
            self.y,
        ];
        if let Some(a) = &self.art {
            data.extend([a.w as u8, a.h as u8]);
            data.extend_from_slice(&a.pixels)
        }
        data
    }
    fn decode(bytes: &[u8]) -> Option<Self> {
        let &[
            1,
            theme @ 0..=26,
            accent @ 0..=3,
            opacity @ 0..=2,
            radius @ 0..=2,
            wide @ 0..=1,
            mode @ 0..=3,
            right @ 0..=1,
            size @ 0..=2,
            zoom @ 0..=2,
            x @ 0..=2,
            y @ 0..=2,
            ref tail @ ..,
        ] = bytes
        else {
            return None;
        };
        let art = match tail {
            [] if mode != 2 => None,
            [w @ 1..=192, h @ 1..=192, pixels @ ..]
                if pixels.len() == *w as usize * *h as usize * 4 =>
            {
                Some(Rc::new(Art {
                    w: *w as usize,
                    h: *h as usize,
                    pixels: pixels.to_vec(),
                }))
            }
            _ => return None,
        };
        Some(Self {
            theme: theme % 3,
            style: (theme / 3) % 3,
            effect: theme / 9,
            accent,
            opacity,
            radius,
            wide,
            mode,
            right,
            size,
            zoom,
            x,
            y,
            art,
        })
    }
    pub fn palette(&self) -> (u32, u32, u32, u32) {
        let (bg, fg, button, colors) = match self.theme {
            1 => (
                0xf6f8fb,
                0x181920,
                0xe2e6ed,
                [0x08743e, 0x006499, 0x5539a0, 0xa33906],
            ),
            2 => (
                0,
                0xffffff,
                0x333333,
                [0xffff00, 0x00ffff, 0xffffff, 0xffc960],
            ),
            _ => (
                0x000000,
                0xffffff,
                0x1c1c1e,
                [0x30c759, 0x53caff, 0xb499ff, 0xff984f],
            ),
        };
        (bg, fg, button, colors[self.accent as usize])
    }
    pub fn import(&mut self, path: &Path) -> Option<()> {
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        let meta = path.metadata().ok()?;
        if !meta.is_file()
            || meta.len() > 2 * 1024 * 1024
            || !matches!(ext.as_str(), "png" | "webp")
        {
            return None;
        }
        let art = decode_image(path, &ext)?;
        self.art = Some(Rc::new(art));
        self.mode = 2;
        self.x = 0;
        self.y = 0;
        self.zoom = 0;
        Some(())
    }
}
struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}
fn decode_image(path: &Path, ext: &str) -> Option<Art> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().ok()?;
        let _apartment = Apartment;
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let decoder = factory
            .CreateDecoderFromFilename(
                &HSTRING::from(path.as_os_str()),
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )
            .ok()?;
        if decoder.GetContainerFormat().ok()?
            != if ext == "png" {
                GUID_ContainerFormatPng
            } else {
                GUID_ContainerFormatWebp
            }
        {
            return None;
        }
        let frame = decoder.GetFrame(0).ok()?;
        let (mut w, mut h) = (0, 0);
        frame.GetSize(&mut w, &mut h).ok()?;
        if w == 0 || h == 0 || w.max(h) > 1024 || w * h > 524288 {
            return None;
        }
        let longest = w.max(h).max(192);
        let (w, h) = ((w * 192 / longest).max(1), (h * 192 / longest).max(1));
        let scaler = factory.CreateBitmapScaler().ok()?;
        scaler
            .Initialize(&frame, w, h, WICBitmapInterpolationModeFant)
            .ok()?;
        let source = WICConvertBitmapSource(&GUID_WICPixelFormat32bppBGRA, &scaler).ok()?;
        let mut pixels = vec![0; (w * h * 4) as usize];
        source
            .CopyPixels(std::ptr::null(), w * 4, &mut pixels)
            .ok()?;
        #[cfg(test)]
        crate::tests::sample_surface();
        Some(Art {
            w: w as usize,
            h: h as usize,
            pixels,
        })
    }
}

#[test]
fn reject_invalid_layouts() {
    for bytes in [
        vec![],
        vec![9; 12],
        vec![1, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0],
        vec![1, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 192, 192, 0],
    ] {
        assert!(Look::decode(&bytes).is_none());
    }
}
