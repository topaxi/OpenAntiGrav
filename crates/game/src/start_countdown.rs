//! What the HUD shows for a race start, which is nothing where the circuit's own
//! gantry counts it down. The window (`app::race_stage`) and a `--screenshot`
//! (`race_capture`) both ask here (`docs/rendering/start-gantry.md`, "A start
//! with no gantry").

use oag_race::RaceState;
use oag_raceplay::countdown::{GO_TICK, READY_TICK};

use crate::pause::{ART_CLOCK_START, Count, GO_LINGER};

/// Where the title's countdown art ([`crate::hud_countdown`]) is on its own clock
/// at `tick`, `clock` seconds into the race: while the start gate holds, on a
/// circuit with no gantry.
#[must_use]
pub fn art_seconds(tick: u64, clock: f32, draws_gantry: bool) -> Option<f32> {
    (!draws_gantry && RaceState::thrust_gated(tick)).then_some(clock)
}

/// The count as text, for a title whose HUD has no countdown digits
/// (`oag_title::HudArt::start_countdown_text`): `3` with the `ready` cue, one
/// second a digit, `go` with the `go` cue and for [`GO_LINGER`] after.
#[must_use]
pub fn word(tick: u64, draws_gantry: bool, text: bool, go: &str) -> Option<&str> {
    if draws_gantry || !text || tick < READY_TICK || !counting(tick) {
        return None;
    }
    let seconds = (tick - READY_TICK) as f32 / 60.0;
    Some(Count::at(ART_CLOCK_START + seconds).text(go))
}

/// Whether `tick` is still inside the start's count, `go`'s linger included.
#[must_use]
pub fn counting(tick: u64) -> bool {
    tick < GO_TICK + (GO_LINGER * 60.0) as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_word_runs_from_ready_to_past_go() {
        let said = |tick| word(tick, false, true, "GO");
        assert_eq!(said(READY_TICK - 1), None);
        assert_eq!(said(READY_TICK), Some("3"));
        assert_eq!(said(READY_TICK + 60), Some("2"));
        assert_eq!(said(READY_TICK + 120), Some("1"));
        assert_eq!(said(GO_TICK), Some("GO"));
        assert_eq!(said(GO_TICK + 89), Some("GO"));
        assert_eq!(said(GO_TICK + 90), None);
    }

    #[test]
    fn a_gantry_stands_both_forms_down() {
        assert_eq!(art_seconds(100, 1.5, true), None);
        assert_eq!(word(100, true, true, "GO"), None);
        assert_eq!(art_seconds(100, 1.5, false), Some(1.5));
        assert_eq!(art_seconds(oag_race::COUNTDOWN_TICKS, 4.6, false), None);
    }
}
