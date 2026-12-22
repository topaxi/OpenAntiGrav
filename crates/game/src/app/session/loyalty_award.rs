//! The team loyalty paid on a finished race by the titles whose end screens do not bank it
//! (Pure, 2048 and Omega), under the law their `Title::loyalty` names. Pulse and HD bank theirs
//! as their results screen is built (`Session::build_endrace`).

use crate::app::race_stage::RaceStage;
use crate::app::race_stage::hd_loyalty::{HdRace, earned};
use crate::endrace::own::OwnRun;
use crate::records::Store;

/// [`bank`] for the race on screen, on this machine's own craft and in the race's own mode.
pub(super) fn bank_race(
    records: &mut Store,
    title: &oag_title::Title,
    team: Option<&str>,
    stage: &RaceStage,
    laps: u32,
) {
    let own = OwnRun::of(&stage.race);
    bank(
        records,
        title,
        team,
        stage.race.core.result_forfeited(),
        HdRace {
            mode: stage.race.core.sim.world.mode(),
            laps,
            kills: own.standing.kills,
            zones: own.zones(),
            difficulty: stage.run.campaign_difficulty,
        },
    );
}

/// Banks `team`'s award for `race` and answers it. `None` where this title banks on its end
/// screens or has no loyalty, no team was named, or the craft was destroyed out of the race.
pub(super) fn bank(
    records: &mut Store,
    title: &oag_title::Title,
    team: Option<&str>,
    forfeited: bool,
    race: HdRace,
) -> Option<u32> {
    let earning = title.loyalty.filter(|earning| !earning.banked_by_endrace)?;
    let team = team.filter(|_| !forfeited)?;
    let award = earned(earning, race);
    let total = records.record_loyalty(title, team, award);
    log::info!("loyalty: {team} +{award} (total {total})");
    Some(award)
}

#[cfg(test)]
mod tests;
