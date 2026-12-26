//! The medal a Zone or Speed Lap race has earned so far, and what the HUD
//! says about it.
//!
//! **Chosen, not measured.** Pulse evaluates a medal nowhere in its race HUD
//! (`Cell_EvaluateMedal`'s callers are `Race_RecordResult` and two menus), so
//! what a race shows mid-race here is this build's own, added because
//! a Zone run or a Speed Lap goes on after gold and the player could
//! not tell which medal was already safe. **HD does raise one, in Speed Lap**: on
//! every lap that is a new race-best and inside a tier, with a 3D trophy and a
//! voice (`docs/ghidra/functions/ps3-hdfury-eu/hud-message-triggers.md`). A title
//! that names that rule ([`oag_title::lap_hud::SpeedLapMedal`], HD) gets it here
//! as measured, voice included and trophy not drawn; every other title's watch
//! raises on a tier improvement only (chosen). Two things come of it:
//!
//! - the tick a tier is first reached (and again on each better tier), a
//!   four-second line through the HUD's own message slots
//!   (`oag_hud::messages`) saying the disc's own end-of-race phrase
//!   (`ER_GMA`/`ER_SMA`/`ER_BMA`);
//! - a **standing** line in the last of those slots, which stays for the rest
//!   of the race in the layout's own text colour: the words name the tier, so
//!   no colour of this build's own is added to them.
//!
//! The test is the same `Cell_EvaluateMedal` law the results use
//! ([`oag_tables::race_campaign::Cell::evaluate_medal_for_difficulty`]) over
//! the race's own value, so the HUD can never promise a medal the results then
//! withhold. It lives here, below the window and the GPU, so the windowed
//! session and a headless capture call the same function - a test that drives
//! a race through it fails when the call is dropped from either.

use oag_raceplay::Race;
use oag_raceplay::campaign::value::{live_value, ticks_to_centiseconds};
use oag_tables::race_campaign::{Cell, Difficulty, Medal, Mode};

/// The language-table id of a tier's end-of-race phrase.
#[must_use]
pub fn phrase(medal: Medal) -> &'static str {
    match medal {
        Medal::Gold => "ER_GMA",
        Medal::Silver => "ER_SMA",
        _ => "ER_BMA",
    }
}

/// `now` where it beats `had` (gold beats silver beats bronze, anything beats
/// nothing), else `None`: a medal only ever improves, and the same one twice is
/// not news.
#[must_use]
pub fn improvement(had: Option<Medal>, now: Option<Medal>) -> Option<Medal> {
    let now = now?;
    had.is_none_or(|had| now < had).then_some(now)
}

/// Hands a Zone or Detonator cell's targets to the race, for the HUD's medal widgets
/// (`detonator-hud.md`; `docs/rendering/2048-zone-frame.md`). A capture of zero ticks calls
/// this alone.
pub fn arm(cell: &Cell, difficulty: Difficulty, race: &mut Race) {
    if cell.mode == Mode::Zone
        || cell.mode == Mode::Other(oag_raceplay::campaign::DETONATOR_CELL_MODE.to_string())
    {
        race.set_medal_targets(Some(cell.targets_for_difficulty(difficulty)), difficulty);
    }
}

/// One tick of the watch, after `Race::tick`: if the race has just earned a
/// better medal than `earned`, records it, raises the four-second line and
/// updates the standing one. Returns the new tier.
///
/// `counting` is the title's [`oag_title::Campaign::counting_modes`]. Only a Zone or Speed Lap
/// race is watched (a Detonator cell only has its targets handed to the race, for the HUD's medal): an Eliminator cell's medal is its place on the end-of-race board, which
/// does not exist mid-race (the original records only at the end).
pub fn tick(
    cell: &Cell,
    difficulty: Difficulty,
    counting: &[&str],
    earned: &mut Option<Medal>,
    race: &mut Race,
) -> Option<Medal> {
    arm(cell, difficulty, race);
    if cell.mode == Mode::Other(oag_raceplay::campaign::DETONATOR_CELL_MODE.to_string()) {
        // The line and the cue are Zone's and Speed Lap's own, so nothing is raised.
        return None;
    }
    if cell.mode == Mode::SpeedLap && race.speed_lap_medal_rule().is_some() {
        return every_best_lap(cell, difficulty, counting, earned, race);
    }
    let value = live_value(&cell.mode, &race.core)?;
    let now = cell.evaluate_medal_for_difficulty(value, difficulty, counting);
    let better = improvement(*earned, now)?;
    *earned = Some(better);
    race.raise_message(phrase(better), true);
    race.set_standing_message(phrase(better));
    Some(better)
}

/// HD's Speed Lap block (`Craft_UpdateLapProgress` `0x000e553c`): every lap that
/// is a new race-best and inside a tier raises the tier's line and plays its
/// jingle, whether or not the tier improved. The standing line still follows
/// the best tier (chosen, not measured; the original shows a 3D trophy there).
fn every_best_lap(
    cell: &Cell,
    difficulty: Difficulty,
    counting: &[&str],
    earned: &mut Option<Medal>,
    race: &mut Race,
) -> Option<Medal> {
    let ticks = race.take_new_best_lap()?;
    let value = ticks_to_centiseconds(u64::from(ticks));
    let now = cell.evaluate_medal_for_difficulty(value, difficulty, counting)?;
    race.raise_message(phrase(now), true);
    race.core.raise_cue(voice(now));
    if improvement(*earned, Some(now)).is_some() {
        *earned = Some(now);
        race.set_standing_message(phrase(now));
    }
    Some(now)
}

/// The cue a tier's jingle is.
#[must_use]
pub fn voice(medal: Medal) -> oag_gameplay::cue::Cue {
    use oag_gameplay::cue::Cue;
    match medal {
        Medal::Gold => Cue::SpeedLapGold,
        Medal::Silver => Cue::SpeedLapSilver,
        _ => Cue::SpeedLapBronze,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bronze on the first Speed Lap, silver on a better one, gold on the best:
    /// three announcements. A slower lap, or the same tier again, raises nothing.
    #[test]
    fn only_a_better_medal_is_announced() {
        let (g, s, b) = (Medal::Gold, Medal::Silver, Medal::Bronze);
        assert_eq!(improvement(None, None), None);
        assert_eq!(improvement(None, Some(b)), Some(b));
        assert_eq!(improvement(Some(b), Some(b)), None);
        assert_eq!(improvement(Some(b), Some(s)), Some(s));
        assert_eq!(improvement(Some(s), Some(b)), None);
        assert_eq!(improvement(Some(s), Some(g)), Some(g));
        assert_eq!(improvement(Some(g), Some(g)), None);
        assert_eq!(improvement(Some(g), None), None);
    }

    #[test]
    fn each_tier_names_its_own_end_of_race_phrase() {
        assert_eq!(phrase(Medal::Gold), "ER_GMA");
        assert_eq!(phrase(Medal::Silver), "ER_SMA");
        assert_eq!(phrase(Medal::Bronze), "ER_BMA");
    }
}
