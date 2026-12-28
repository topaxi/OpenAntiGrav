//! `settings.toml` in the console's own folder on the card: the `[race]` and `[ai]` sections
//! that say what the RACE page last chose, and the `[audio]` and `[controls]` sections the
//! OPTIONS rows write, `[player]` with the name and tag, and `[notices]`. Two copies, written as the records are (`oag_records::copies`).

use n3ds_drive::saving::File;
use oag_raceplay::front::options::Options;
use oag_raceplay::front::{Kept, Offer, Pick};
use oag_raceplay::settings::notices::Section as NoticeSection;
use oag_records::copies;
use oag_ui_screens::player::{Player, Section};

use crate::records::SETTINGS;
use crate::saver;

/// Whether `text` is a settings file.
pub fn reads(text: &str) -> Result<(), String> {
    Kept::read(text)
        .map(|_| ())
        .ok_or_else(|| "not a settings file".to_owned())
}

/// The file's text, as handed to the writing thread or as the card holds it; empty for a card
/// that holds none or does not give it.
fn text() -> String {
    saver::latest(File::Settings).unwrap_or_else(|| {
        copies::text(&mut { SETTINGS }).map_or_else(|_| String::new(), |(text, _)| text)
    })
}

/// What the menu opens on: what the card kept, else the data's first entries.
pub fn opening(offer: &Offer) -> Pick {
    Kept::read(&text()).map_or_else(
        || offer.first(),
        |kept| Pick::kept(offer, &kept.race, &kept.ai),
    )
}

/// The OPTIONS rows the card kept.
pub fn options() -> Options {
    Kept::read(&text()).unwrap_or_default().options
}

/// The name and tag the card kept.
pub fn player() -> Player {
    Section::read(&text())
}

/// Writes the name and tag to the card.
pub fn keep_player(player: &Player) {
    let section = Section {
        player: player.clone(),
    };
    if let Some(text) = oag_raceplay::front::merged(&text(), &section) {
        saver::push(File::Settings, text);
    }
}

/// Whether the player asked not to see the notice `key` again.
pub fn dismissed(key: &str) -> bool {
    NoticeSection::read(&text()).notices.dismissed.contains(key)
}

/// Writes to the card that the notice `key` is not wanted again.
pub fn dismiss(key: String) {
    let previous = text();
    let mut section = NoticeSection::read(&previous);
    section.notices.dismissed.insert(key);
    if let Some(text) = oag_raceplay::front::merged(&previous, &section) {
        saver::push(File::Settings, text);
    }
}

/// Writes `pick` and `options` to the card. A card that takes nothing leaves them for this
/// run alone.
pub fn keep(pick: &Pick, options: &Options) {
    let previous = text();
    let mut kept = Kept::read(&previous).unwrap_or_default();
    pick.store(&mut kept.race, &mut kept.ai);
    kept.options = options.clone();
    if let Some(text) = kept.text_over(&previous) {
        saver::push(File::Settings, text);
    }
}
