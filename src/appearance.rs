use std::{cell::RefCell, fs, io};

#[derive(Clone, PartialEq, Debug)]
pub struct Look {
    pub theme: u8,
    pub style: u8,
    pub effect: u8,
    pub accent: u8,
    pub opacity: u8,
    pub radius: u8,
    pub wide: u8,
}

pub const EMBER_ACCENT: u8 = 3;
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: 0,
            style: 0,
            effect: 0,
            accent: EMBER_ACCENT,
            opacity: 0,
            radius: 0,
            wide: 0,
        }
    }
}
thread_local! { static ACTIVE: RefCell<Look> = RefCell::default(); }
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
    if let Ok(dir) = directory()
        && let Ok(bytes) = fs::read(dir.join("look.bin"))
        && let Some(look) = Look::decode(&bytes)
    {
        preview(look);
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
        vec![
            1,
            self.theme + 3 * self.style + 9 * self.effect,
            self.accent,
            self.opacity,
            self.radius,
            self.wide,
            0,
            0,
            0,
            0,
            0,
            0,
        ]
    }
    fn decode(bytes: &[u8]) -> Option<Self> {
        let &[
            1,
            theme @ 0..=26,
            accent @ 0..=3,
            opacity @ 0..=2,
            radius @ 0..=2,
            wide @ 0..=1,
            ..,
        ] = bytes
        else {
            return None;
        };
        Some(Self {
            theme: theme % 3,
            style: (theme / 3) % 3,
            effect: theme / 9,
            accent,
            opacity,
            radius,
            wide,
        })
    }
    pub fn palette(&self) -> (u32, u32, u32, u32) {
        let (bg, fg, card, colors) = match self.theme {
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
                0,
                0xffffff,
                0x1c1c1e,
                [0x30c759, 0x53caff, 0xb499ff, 0xff984f],
            ),
        };
        (bg, fg, card, colors[self.accent as usize])
    }
}
