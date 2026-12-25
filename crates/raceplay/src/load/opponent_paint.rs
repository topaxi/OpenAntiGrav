//! What each opponent wears, on a title that paints its field
//! ([`oag_title::RaceDefaults::opponent_paint`], `docs/gameplay/player-skins.md`, "Opponents").
//!
//! Nothing here reads or writes the simulation's generator, and a paint never reaches the
//! simulation. The hull [`field_hull`] picks does: its `Ship Muzzle` is where that craft's
//! Plasma bolt is released (`load/muzzle.rs`). A network race is left alone, since nobody else
//! has this machine's choice or files.

use oag_display::display::OpponentPaint;
use oag_race::Mode;

/// The craft model the field flies besides its paint: the player's, under the original's rule
/// (`Ship_LoadModel` reads `FE_TeamModel` for every craft it builds). `None` is each team's own.
/// A team that ships no such hull keeps its own, which the caller checks.
pub(super) fn field_hull<'a>(
    title: &oag_title::Title,
    options: &crate::Options,
    players: Option<&'a str>,
) -> Option<&'a str> {
    players.filter(|_| follows(title, options))
}

/// Whether the field takes the player's picks: the original's rule, in a race that does not set
/// every craft's paint itself.
fn follows(title: &oag_title::Title, options: &crate::Options) -> bool {
    title.race.opponent_paint.is_some()
        && options.opponent_paint == OpponentPaint::Original
        && !options.network
        && !mode_paints(title, options.mode)
}

/// Whether `mode` dresses every craft itself.
fn mode_paints(title: &oag_title::Title, mode: Mode) -> bool {
    matches!(mode, Mode::Zone | Mode::Detonator)
        || (mode == Mode::Eliminator && title.race.eliminator_skin.is_some())
}

/// Whether `slot` is one no person flies.
pub(super) fn is_opponent(slot: usize, options: &crate::Options) -> bool {
    slot > options.seat_picks.len()
}

#[cfg(feature = "view")]
pub(super) use drawn::{Chosen, field};

#[cfg(feature = "view")]
mod drawn;
