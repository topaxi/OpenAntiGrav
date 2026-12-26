//! `settings.toml` in the console's own folder on the card: the `[race]` and `[ai]` sections
//! that say what the RACE page last chose, and the `[audio]` and `[controls]` sections the
//! OPTIONS rows write. Two copies, written as the records are (`oag_records::copies`).

use oag_raceplay::front::options::Options;
use oag_raceplay::front::{Kept, Offer, Pick};
use oag_records::copies;

use crate::records::SETTINGS;

/// Whether `text` is a settings file.
pub fn reads(text: &str) -> Result<(), String> {
    Kept::read(text)
        .map(|_| ())
        .ok_or_else(|| "not a settings file".to_owned())
}

/// The file's text; empty for a card that holds none or does not give it.
fn text() -> String {
    copies::text(&mut { SETTINGS }).map_or_else(|_| String::new(), |(text, _)| text)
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

/// Writes `pick` and `options` to the card. A card that takes nothing leaves them for this
/// run alone.
pub fn keep(pick: &Pick, options: &Options) {
    let previous = text();
    let mut kept = Kept::read(&previous).unwrap_or_default();
    pick.store(&mut kept.race, &mut kept.ai);
    kept.options = options.clone();
    if let Some(text) = kept.text_over(&previous) {
        copies::save(&mut { SETTINGS }, &text).ok();
    }
}
