//! `settings.toml` beside `EBOOT.PBP`: the POWER MODE choice and, in the desktop's own
//! sections, what the RACE page last chose (`[race]`, `[ai]`) and what the OPTIONS rows hold
//! (`[audio]`, `[controls]`), `[player]` with the name and tag, and `[notices]`. Two copies, written as the records are.

use std::string::String;

use oag_raceplay::front::options::Options;
use oag_raceplay::settings::notices::Notices;
use oag_raceplay::settings::{Ai, Race};
use oag_records::copies;
use oag_ui_screens::player::Player;
use serde::{Deserialize, Serialize};

use n3ds_drive::saving::File;

use crate::power::Power;
use crate::records::{SETTINGS, Stick};
use crate::{report, saver};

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
    #[serde(default, skip_serializing_if = "Notices::is_empty")]
    pub notices: Notices,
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

    /// Hands the choices to the writing thread. A card that takes nothing leaves them for
    /// this run alone, and says so.
    pub fn keep(&self) {
        let Some(text) = oag_raceplay::front::merged(&text(), self) else {
            return;
        };
        saver::push(File::Settings, text);
    }
}

fn card() -> Stick {
    Stick {
        folder: report::folder().unwrap_or_default(),
        name: SETTINGS,
    }
}

/// The file's text, as handed to the writing thread where it has not taken it; empty for a card
/// that holds none or does not give it.
fn text() -> String {
    if let Some(held) = saver::latest(File::Settings) {
        return held;
    }
    copies::text(&mut card()).map_or_else(|_| String::new(), |(text, _)| text)
}
