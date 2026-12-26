//! Pulse's team loyalty law, `Race_ComputeLoyaltyAward`: what a finished race banks for the
//! team flown (`docs/ghidra/functions/psp-pulse-usa/endrace-screens.md`). HD's is its own.

use crate::SimRace;

/// The lap, perfect-lap and perfect-zone terms of [`LoyaltyInputs`] for one craft's race: a
/// Zone run's own tallies (the results block `Race_ComputeLoyaltyAward` reads at `+0x1140`,
/// `+0x1144` and `+0x1138` is copied from `Zone_Update`'s `+0x1a14`, `+0x1a16` and `+0x1a12`,
/// `docs/ghidra/functions/psp-pulse-usa/endrace-screens.md`); any other mode pays `laps_flown`
/// and no perfect-lap or perfect-zone tally, which this build keeps for Zone only.
#[must_use]
pub fn loyalty_lap_terms(
    state: &oag_race::RaceState,
    laps_flown: u32,
    perfect_zones: u32,
) -> (u32, u32, u32) {
    if state.mode == oag_race::Mode::Zone {
        (
            u32::from(state.laps_cleared),
            u32::from(state.perfect_laps),
            perfect_zones,
        )
    } else {
        (laps_flown, 0, 0)
    }
}

/// The bonus reasons `EndRace Rewards` shows in turn, one per unit earned, in
/// `EndRaceRewards_Update`'s order (`0x088dd2b8`). The multiplier and suggested
/// ship reasons are not listed: [`loyalty_award`] applies neither here.
#[must_use]
pub fn loyalty_reasons(inputs: LoyaltyInputs) -> Vec<&'static str> {
    use oag_race::Mode;
    let (lap, perfect_lap) = match inputs.mode {
        Mode::SingleRace | Mode::Tournament | Mode::Head2Head => {
            ("MSC_LOY_LAP15", "MSC_LOY_PLAP25")
        }
        Mode::TimeTrial | Mode::SpeedLap => ("MSC_LOY_LAP30", "MSC_LOY_PLAP50"),
        Mode::Zone | Mode::Eliminator | Mode::Detonator | Mode::ZoneBattle => {
            ("MSC_LOY_LAP10", "MSC_LOY_PLAP20")
        }
    };
    let kill = if inputs.mode == Mode::Eliminator {
        "MSC_LOY_ELIM30"
    } else {
        "MSC_LOY_ELIM15"
    };
    [
        (lap, inputs.laps),
        (perfect_lap, inputs.perfect_laps),
        (kill, inputs.kills),
        ("MSC_LOY_ZONE10", inputs.zones),
        ("MSC_LOY_PZONE20", inputs.perfect_zones),
    ]
    .into_iter()
    .flat_map(|(id, count)| std::iter::repeat_n(id, count as usize))
    .collect()
}

/// What this race's own outcome feeds `loyalty_award` - one field per term
/// `Race_ComputeLoyaltyAward` reads. `perfect_laps` and `perfect_zones` are
/// filled for a Zone run only, from `RaceState::perfect_laps` and
/// `RunStats::perfect_zones`; outside Zone no per-lap "was this one perfect"
/// accumulator feeds them yet (`docs/formats/endrace-screens.md`), so they are
/// `0`. `suggested_ship` is always `false` - `docs/ui/campaign-screens.md`'s
/// own "Not launched from a cell: the AI difficulty curve" already records
/// that this project implements no per-cell suggested-ship mechanism at all.
#[derive(Debug, Clone, Copy)]
pub struct LoyaltyInputs {
    pub mode: oag_race::Mode,
    pub laps: u32,
    pub perfect_laps: u32,
    pub kills: u32,
    pub zones: u32,
    pub perfect_zones: u32,
    /// `0`/`1`/`2` (easy/medium/hard) - `None` when this project has no
    /// honest mapping to offer. See [`loyalty_award`]'s own doc on why this
    /// is `None` for every race today.
    pub difficulty: Option<u8>,
    pub suggested_ship: bool,
}

/// `Race_ComputeLoyaltyAward` (`0x0880ac50`), confidence 95, confirmed on
/// two independent live `Time Trial` races -
/// `docs/ghidra/functions/psp-pulse-usa/endrace-screens.md`. The
/// `SingleRace`/Tournament/Head2Head branch (the only one with a difficulty
/// multiplier) and the `Zone`/`Eliminator` branch are decompiled under the
/// same page but not independently live-verified - `oag_ui_screens::endrace::Loyalty`
/// carries no flag for this, so `docs/ui/endrace-screens.md` states the
/// caveat in prose rather than on screen, the same way this project already
/// treats every other confidence gap that does not change what draws.
///
/// **`inputs.difficulty` is always `None` in this build**: the original's
/// own `easy`/`medium`/`hard` three-tier scale is a campaign cell's own
/// `skill`/`skillEasy`/`skillHard` (`AI_ResolveSkillScale`, not implemented -
/// see `docs/ui/campaign-screens.md`), not this project's four-tier
/// `[ai] difficulty` (`novice`/`skilled`/`elite`/`ace`) - the two scales do
/// not correspond, so mapping one onto the other would be inventing a
/// correspondence the disc does not author. `None` reads as `SingleRace`'s
/// own multiplier defaulting to `1` (no multiplier) - a real absence, not a
/// guessed "medium".
#[must_use]
pub fn loyalty_award(inputs: LoyaltyInputs) -> u32 {
    let (lap_rate, perfect_lap_rate) = match inputs.mode {
        // The same branch the original's own decompile puts Head2Head in
        // too - see this function's own doc comment.
        oag_race::Mode::SingleRace | oag_race::Mode::Tournament | oag_race::Mode::Head2Head => {
            (15, 25)
        }
        oag_race::Mode::TimeTrial | oag_race::Mode::SpeedLap => (30, 50),
        // Pulse has no Detonator; a title that offers it pays HD's law instead.
        // Zone Battle: HD's own law, through `hd_loyalty`; this Pulse table is not read for it.
        oag_race::Mode::Zone
        | oag_race::Mode::Eliminator
        | oag_race::Mode::Detonator
        | oag_race::Mode::ZoneBattle => (10, 20),
    };
    let lap_term = inputs.laps * lap_rate + inputs.perfect_laps * perfect_lap_rate;
    let kill_rate = if inputs.mode == oag_race::Mode::Eliminator {
        30
    } else {
        15
    };
    let kill_term = inputs.kills * kill_rate;
    let zone_term = inputs.zones * 10 + inputs.perfect_zones * 20;

    let mut multiplier = 1;
    if matches!(
        inputs.mode,
        oag_race::Mode::SingleRace | oag_race::Mode::Tournament | oag_race::Mode::Head2Head
    ) {
        multiplier = match inputs.difficulty {
            Some(0) => 2,
            Some(1) => 3,
            Some(2) => 4,
            // No honest mapping - see this function's own doc.
            _ => 1,
        };
    }
    if inputs.suggested_ship {
        multiplier *= 2;
    }

    multiplier * (lap_term + kill_term + zone_term)
}

/// The laps a finished race pays for. A Detonator run destroyed in stage 5 reads `finished`,
/// which pads the observation's laps to the target (14), where the original pays on the laps
/// completed (4): the scoreboard's row keeps that count.
#[must_use]
pub fn laps_flown(core: &SimRace, observed: &oag_records::Observation) -> u32 {
    match (
        core.sim.world.mode(),
        core.results()
            .and_then(|board| board.row_of(core.player_slot())),
    ) {
        (oag_race::Mode::Detonator, Some(row)) => row.laps_completed,
        _ => observed.laps_completed,
    }
}

/// This race's inputs to [`loyalty_award`]. `difficulty` and `suggested_ship` are what this
/// build can say about them (see [`loyalty_award`]).
#[must_use]
pub fn inputs(core: &SimRace, laps_flown: u32) -> LoyaltyInputs {
    let slot = core.player_slot();
    let world = &core.sim.world;
    let state = &world.race[slot];
    let (laps, perfect_laps, perfect_zones) =
        loyalty_lap_terms(state, laps_flown, core.run_stats().perfect_zones);
    LoyaltyInputs {
        mode: world.mode(),
        laps,
        perfect_laps,
        kills: world.ships[slot].standing.kills,
        zones: u32::from(state.zone),
        perfect_zones,
        difficulty: None,
        suggested_ship: false,
    }
}

/// Banks `team`'s award for a finished race where `title` banks on its end screens, as the
/// desktop's `EndRace Rewards` does: a wreck out of the race banks nothing but keeps the row.
/// The award and the team's new total, `None` where the title does not bank there.
pub fn bank_endrace(
    store: &mut oag_records::Store,
    title: &oag_title::Title,
    team: &str,
    core: &SimRace,
) -> Option<(u32, u32)> {
    title.loyalty.filter(|earning| earning.banked_by_endrace)?;
    let observed = core.observation();
    let award = if core.result_forfeited() {
        0
    } else {
        loyalty_award(inputs(core, laps_flown(core, &observed)))
    };
    Some((award, store.record_loyalty(title, team, award)))
}

#[cfg(test)]
mod tests;
