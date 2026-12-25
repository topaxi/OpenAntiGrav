//! `settings.toml` beside `EBOOT.PBP`: the POWER MODE choice and, in the desktop's own
//! `[race]` and `[ai]` sections, what the RACE page last chose.

use std::string::String;

use oag_raceplay::settings::{Ai, Race};
use psp::sys;
use serde::{Deserialize, Serialize};

use crate::power::Power;

const FILE: &core::ffi::CStr = c"settings.toml";

#[derive(Default, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default)]
    power: String,
    #[serde(default)]
    pub race: Race,
    #[serde(default)]
    pub ai: Ai,
}

impl Settings {
    /// What the card holds; the defaults where there is none to read.
    pub fn kept() -> Self {
        let text = std::fs::read_to_string("settings.toml").unwrap_or_default();
        toml::from_str(&text).unwrap_or_default()
    }

    pub fn power(&self) -> Power {
        if self.power == "battery" {
            Power::Battery
        } else {
            Power::Performance
        }
    }

    pub fn set_power(&mut self, power: Power) {
        self.power = match power {
            Power::Performance => "performance",
            Power::Battery => "battery",
        }
        .into();
    }

    /// Writes the choices to the card. A card that takes nothing leaves them for this run
    /// alone.
    pub fn keep(&self) {
        let previous = std::fs::read_to_string("settings.toml").unwrap_or_default();
        let Some(text) = oag_raceplay::front::merged(&previous, self) else {
            return;
        };
        // SAFETY: the path ends in a nul and the handle is closed.
        unsafe {
            let file = sys::sceIoOpen(
                FILE.as_ptr().cast(),
                sys::IoOpenFlags::WR_ONLY | sys::IoOpenFlags::CREAT | sys::IoOpenFlags::TRUNC,
                0o777,
            );
            if file.0 >= 0 {
                sys::sceIoWrite(file, text.as_ptr().cast(), text.len());
                sys::sceIoClose(file);
            }
        }
    }
}
