//! What a finished race hands the screens: the headline, the Eliminator's and the Zone's
//! tables, and the closing menu's rows.

use super::{EliminationResults, EliminationRow, Headline, MenuOption, ZoneResults};

/// `Line1`'s own headline, off this run's outcome - see
/// `docs/formats/endrace-screens.md`'s "Line1's headline text is
/// mode-driven".
#[must_use]
pub fn headline(mode: oag_race::Mode, place: Option<u8>) -> Headline {
    match mode {
        oag_race::Mode::TimeTrial => Headline::TimeTrial,
        oag_race::Mode::SpeedLap => Headline::SpeedLap,
        // A leg's own headline is its own finishing place - the final
        // standings rank is a `Rewards`/medal fact, not this screen's, per
        // `tournament.md`'s own "the medal-eligible value is the final
        // standings rank... not the last leg's own finishing position"
        // distinction: that distinction is about what earns the medal, not
        // about what this headline reports.
        // `Head2Head` groups with `Race`/`Tournament` here too -
        // `EndRaceResults_OnEnter`'s own mode-shaped switch puts mode `9` in
        // the same `{3,4,9,0x10}`-adjacent family this project's
        // `campaign_medal` already reads a finishing position for, and
        // `docs/ghidra/functions/psp-pulse-usa/endrace-screens.md`'s
        // `lapTerm`/`difficultyMult` grouping names `Race,Tournament,Head2Head`
        // outright.
        // A Zone Battle's place is its zone standing, which the original's board heads
        // (`data/reference/hd-zone-battle/19-final-standings.png`, "8TH PLACE").
        oag_race::Mode::SingleRace
        | oag_race::Mode::Tournament
        | oag_race::Mode::Head2Head
        | oag_race::Mode::ZoneBattle => match place {
            Some(place) => Headline::Position(place),
            None => Headline::NoPosition,
        },
        // Pulse's `Zone`/`Eliminator` never ask for this: each has a table of its
        // own with its own `Line1` (`ZoneResults`, `EliminationResults`).
        oag_race::Mode::Zone => Headline::Zone,
        oag_race::Mode::Eliminator => Headline::Unresolved,
        // HD's results grid writes `ER_ZDETONATOR_COM` into `Line1` for mode `0xe`
        // (`docs/ghidra/functions/ps3-hdfury-eu/endrace-results-grid.md`); the rows beneath
        // it are `FieldResults::detonator` (`crate::results_tables::detonator_results`).
        oag_race::Mode::Detonator => Headline::Detonator,
    }
}

/// `EndRace Menu`'s own option list for this run - see
/// `docs/formats/endrace-screens.md`'s numbered populate list.
/// `ER_SAVE_QUIT` (mid-Tournament save-and-quit) never appears: this engine
/// implements no `Tournament_SaveProgress`/`_LoadProgress` -
/// `RunContext::tournament`'s own doc says why. `ER_SAVE_GHOST`/`MSC_DEL_DATA`
/// never appear either - see the parent module's doc for why.
///
/// **`tournament_next_leg`**: `true` on every leg but a Tournament cell's
/// own last one, offering `ER_NEXT_RACE` first and no `RACE AGAIN` - the
/// last leg "instead resolves to the ordinary `EndRace Menu` options",
/// per `docs/gameplay/race-modes.md#tournament`. `false` for every
/// non-Tournament race, and for a Tournament's own last leg.
#[must_use]
///
/// **`watch_replay`** adds WATCH REPLAY after VIEW RESULTS AGAIN, this build's own row.
pub fn menu_options(
    campaign: bool,
    tournament_next_leg: bool,
    watch_replay: bool,
) -> Vec<MenuOption> {
    let leave = if campaign {
        MenuOption::ReturnToGrid
    } else {
        MenuOption::ReturnToMenu
    };
    let mut options = if tournament_next_leg {
        // `EndRaceMenu_PopulateOptions` adds `ER_NEXT_RACE` first and has no
        // `ER_RACE_AGAIN` mid-Tournament, so the cursor starts on the next
        // leg; a leave row first would end the tournament on a plain confirm.
        vec![MenuOption::NextRace, leave, MenuOption::ViewResultsAgain]
    } else {
        vec![leave, MenuOption::RaceAgain, MenuOption::ViewResultsAgain]
    };
    if watch_replay {
        options.push(MenuOption::WatchReplay);
    }
    options
}

/// Pulse's Eliminator table: one row per craft in the field, in slot order - the
/// ranking is [`EliminationResults::new`]'s. `slot_teams` is the grid roster's team
/// ids in slot order, `None` when the launch named no team (the cells then draw
/// absent); `own` is this machine's slot.
#[must_use]
pub fn elimination_results(
    ships: &[oag_gameplay::Ship],
    slot_teams: Option<&[String]>,
    own: usize,
) -> EliminationResults {
    EliminationResults::new(
        ships
            .iter()
            .enumerate()
            .map(|(slot, ship)| EliminationRow {
                team_name: slot_teams.and_then(|teams| teams.get(slot).cloned()),
                kills: ship.standing.kills,
                deaths: ship.standing.deaths,
                player: slot == own,
            })
            .collect(),
    )
}

/// Pulse's Zone table: the four numbers the world keeps (`zone`, `laps_cleared`,
/// `perfect_laps` and `score`) and the two the race tallies.
#[must_use]
pub fn zone_results(
    state: &oag_race::RaceState,
    perfect_zones: u32,
    top_speed_kmh: u32,
) -> ZoneResults {
    ZoneResults {
        zones_cleared: u32::from(state.zone),
        perfect_zones: Some(perfect_zones),
        laps_cleared: Some(u32::from(state.laps_cleared)),
        perfect_laps: Some(u32::from(state.perfect_laps)),
        top_speed_kmh: Some(top_speed_kmh),
        score: state.score,
    }
}
