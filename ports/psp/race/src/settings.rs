//! `settings.toml` beside `EBOOT.PBP`: the POWER MODE choice and, in the desktop's own
//! sections, what the RACE page last chose (`[race]`, `[ai]`) and what the OPTIONS rows hold
//! (`[audio]`, `[controls]`), and `[player]` with the name and tag. Two copies, written as the records are.

use std::string::String;

use oag_raceplay::front::options::Options;
use oag_raceplay::settings::{Ai, Race};
use oag_records::copies;
use oag_ui_screens::player::Player;
use serde::{Deserialize, Serialize};

use crate::power::Power;
use crate::records::{SETTINGS, Stick};
use crate::report;

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default)]
    power: String,
    #[serde(default)]
    pub race: Race,
    #[serde(default)]
    pub ai: Ai,
    #[serde(flatten)]
    pub options: Options,
    #[serde(default)]
    pub player: Player,
}

impl Settings {
    /// What the card holds; the defaults where there is none to read.
    pub fn kept() -> Self {
        toml::from_str(&text()).unwrap_or_default()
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
        let Some(text) = oag_raceplay::front::merged(&text(), self) else {
            return;
        };
        copies::save(&mut card(), &text).ok();
    }
}

fn card() -> Stick {
    Stick {
        folder: report::folder().unwrap_or_default(),
        name: SETTINGS,
    }
}

/// The file's text; empty for a card that holds none or does not give it.
fn text() -> String {
    copies::text(&mut card()).map_or_else(|_| String::new(), |(text, _)| text)
}
