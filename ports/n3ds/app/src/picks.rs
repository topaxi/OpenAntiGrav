//! `settings.toml` in the console's own folder on the card: the `[race]` and `[ai]` sections
//! that say what the RACE page last chose.

use oag_raceplay::front::{Kept, Offer, Pick};

const FILE: &str = "sdmc:/oag-n3ds/settings.toml";

fn text() -> String {
    std::fs::read_to_string(FILE).unwrap_or_default()
}

/// What the menu opens on: what the card kept, else the data's first entries.
pub fn opening(offer: &Offer) -> Pick {
    Kept::read(&text()).map_or_else(
        || offer.first(),
        |kept| Pick::kept(offer, &kept.race, &kept.ai),
    )
}

/// Writes `pick` to the card. A card that takes nothing leaves it for this run alone.
pub fn keep(pick: &Pick) {
    let previous = text();
    let mut kept = Kept::read(&previous).unwrap_or_default();
    pick.store(&mut kept.race, &mut kept.ai);
    if let Some(text) = kept.text_over(&previous) {
        std::fs::write(FILE, text).ok();
    }
}
