//! A grid cell's race: what its launch writes on the load's [`Options`] and what is applied to
//! the loaded race before its first tick. The desktop and a console port launch a cell alike.

use oag_tables::race_campaign::{Cell, Difficulty};
use oag_tables::track_stats::TrackStats;

use super::launch::CellPlan;
use crate::{Options, RaceSim};

#[cfg(test)]
mod tests;

/// The integer rung a campaign cell races at, the original's `g_skill_level` (Easy `0`, Medium
/// `1`, Hard `2`, `race-campaign.md`, `CellSelection_CommitSelection`): a mod event's own, else
/// the cell's rung, else Medium (**chosen, not measured**: a cell that authors none).
#[must_use]
pub fn campaign_level(custom: Option<usize>, rung: Option<Difficulty>) -> usize {
    custom.unwrap_or_else(|| {
        rung.map_or(1, |rung| match rung {
            Difficulty::Easy => 0,
            Difficulty::Medium => 1,
            Difficulty::Hard => 2,
        })
    })
}

/// The rung a launch names for the shield pools: a campaign cell's, `None` for any other launch
/// (which takes `[ai] difficulty`).
#[must_use]
pub fn campaign_skill_level(
    campaign: bool,
    custom: Option<usize>,
    rung: Option<Difficulty>,
) -> Option<u8> {
    campaign.then(|| u8::try_from(campaign_level(custom, rung)).unwrap_or(u8::MAX))
}

/// Writes `cell`'s race on `options` as `plan` resolved it, at `difficulty`'s rung: everything
/// the cell decides, over whatever an earlier launch left there.
pub fn apply_cell(
    options: &mut Options,
    cell: &Cell,
    plan: &CellPlan,
    difficulty: Option<Difficulty>,
) {
    let rung = difficulty.unwrap_or(Difficulty::Easy);
    options.track = plan.leg_entries.first().cloned();
    options.mode = plan.mode;
    options.class.clone_from(&plan.class);
    options.no_driver_for_class = false;
    options.weapons_override = None;
    options.eliminator_kill_target = plan.eliminator_kill_target;
    options.eliminator_rules = Default::default();
    // A score Eliminator's cell authors its target per rung, `SPElimination_UpdateTarget`'s
    // `cell+0xd4 + difficulty * 4` (`docs/ghidra/functions/ps3-hdfury-eu/eliminator-score.md`).
    options.eliminator_score_target = cell
        .nitro_elimination_target_for_difficulty(rung)
        .and_then(|target| u32::try_from(target).ok());
    // A Zone Battle cell's target is the same per-rung triple: the HD cell screen heads a
    // `NitroBattle` cell `TARGET 15 (SKILLED)` over `NitroElimSkilled Target="15"`
    // (`docs/ui/campaign-screens.md`). The cell-to-`g_GameState+0xee` path is unread.
    options.zone_battle_target = (plan.mode == oag_race::Mode::ZoneBattle)
        .then(|| cell.nitro_elimination_target_for_difficulty(rung))
        .flatten()
        .and_then(|target| u16::try_from(target).ok())
        .filter(|target| *target > 0);
    options.laps_override = plan.laps_override;
}

/// `cell` as its race reads it: a timed cell's flat targets are its rung's, which the HUD's pace
/// and the medal read.
#[must_use]
pub fn raced_cell(cell: &Cell, mode: oag_race::Mode, difficulty: Option<Difficulty>) -> Cell {
    match difficulty {
        Some(rung) if matches!(mode, oag_race::Mode::TimeTrial | oag_race::Mode::SpeedLap) => {
            cell.at_difficulty(rung)
        }
        _ => cell.clone(),
    }
}

/// `AI_ResolveSkillScale`'s campaign value for `cell` at `difficulty` on the circuit `stats`
/// describes (`docs/ghidra/functions/psp-pulse-usa/race-campaign.md`, `0x08834df4`), `None`
/// where the cell authors no rung.
#[must_use]
pub fn skill_scale(
    cell: &Cell,
    difficulty: Option<Difficulty>,
    stats: Option<&TrackStats>,
) -> Option<f32> {
    oag_tables::track_stats::resolve_skill_scale(cell, difficulty?, stats)
}

/// Sets the opponents of a loaded cell race up as the desktop does before the first tick: the
/// cell's own skill over the ambient one, and the original's driver unless `ours`.
pub fn start_opponents(
    sim: &mut RaceSim,
    scale: Option<f32>,
    difficulty: Option<Difficulty>,
    ours: bool,
) {
    if let Some(scale) = scale {
        sim.apply_campaign_skill(scale);
    }
    if !ours {
        sim.use_original_ai(scale, campaign_level(None, difficulty));
    }
}
