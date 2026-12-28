//! What a finished race says on Wipeout Pure's end-of-race pages
//! (`oag_title::EndRaceDialect::Pure`), for the desktop and the ports. The model and the drawing
//! are [`oag_ui_screens::endrace::pure`], the disc is read by
//! [`oag_ui_screens::shell::endrace::pure`].

use oag_ui::language::StringTable;
use oag_ui_screens::endrace::pure::{Leg, Model, Plan, Row};

/// What a finished race hands [`model`].
#[derive(Debug)]
pub struct Facts<'a> {
    /// The race's board, `None` before it is captured.
    pub board: Option<&'a crate::scoreboard::Board>,
    /// The grid's team ids in slot order.
    pub roster: &'a [String],
    /// The source's teams, which name a roster id that its own key does not (a pack's).
    pub teams: &'a [crate::catalogue::Team],
    /// The player's lap times, in ticks, first lap first.
    pub laps: &'a [u32],
    /// A Zone run's own numbers.
    pub zone: Option<oag_ui_screens::endrace::ZoneResults>,
    /// The run's Tournament, when this race is one of its legs.
    pub tournament: Option<&'a crate::tournament::Progress>,
    /// The medal the race (or, on a Tournament's last leg, the series) earned.
    pub medal: Option<oag_tables::race_campaign::Medal>,
}

/// The medal the results page shows. `event` is `Some` for a campaign event's race and holds
/// what that event's own cell awarded, which stands even where it is nothing; any other race
/// shows [`unrecorded_medal`].
#[must_use]
pub fn shown_medal(
    event: Option<Option<oag_tables::race_campaign::Medal>>,
    core: &crate::SimRace,
    title: &oag_title::Title,
    stats: Option<&oag_tables::track_stats::TrackStats>,
    class: &str,
) -> Option<oag_tables::race_campaign::Medal> {
    event.unwrap_or_else(|| unrecorded_medal(core, title, stats, class))
}

/// The medal a finished race outside a campaign event shows on its results page: a Single Race
/// or Head2Head by the place (1st to 3rd), a Time Trial and a Zone run by the circuit's own
/// `stats.xml` figures, judged as a campaign event is. For show: nothing is recorded, so no
/// medal, unlock or loyalty follows. A campaign event's race shows its own cell's medal
/// instead (`docs/formats/pure-campaign.md`, "The cup on the results page").
#[must_use]
fn unrecorded_medal(
    core: &crate::SimRace,
    title: &oag_title::Title,
    stats: Option<&oag_tables::track_stats::TrackStats>,
    class: &str,
) -> Option<oag_tables::race_campaign::Medal> {
    use oag_tables::race_campaign::Mode;
    let mode = match core.sim.world.mode() {
        oag_race::Mode::SingleRace => Mode::Race,
        oag_race::Mode::Head2Head => Mode::Head2Head,
        oag_race::Mode::TimeTrial => Mode::TimeTrial,
        oag_race::Mode::Zone => Mode::Zone,
        _ => return None,
    };
    let cell = oag_tables::pure_campaign::unrecorded_cell(
        &mode,
        class,
        stats.and_then(|stats| stats.pure_medals.as_ref()),
    )?;
    crate::campaign::filing::cell_tier(
        core,
        &cell,
        oag_tables::race_campaign::Difficulty::Medium,
        &crate::campaign::value::Facts {
            counting: title.campaign.counting_modes,
            mod_targets: false,
            finished: core.observation().finished,
            best_lap_ticks: core.player_standing().best_lap_ticks,
            tournament_rank: None,
        },
    )
}

/// The string of lap `n`'s label: the disc authors `Lap 1` to `Lap 5` and the table has five rows.
const LAP_ROWS: usize = 5;

/// A time as the pages print it. A lap is a duration, and the board's finish is on the racing
/// clock ([`crate::scoreboard::Row::finish_tick`]): neither holds the countdown.
fn time(ticks: u64) -> String {
    oag_ui_screens::endrace::draw::format_ticks(ticks)
}

/// The pages' words off a finished race, in the disc's own strings (`title`'s team keys).
#[must_use]
pub fn model(facts: &Facts<'_>, title: &oag_title::Title, strings: &StringTable) -> Model {
    let keys: Vec<String> = facts.roster.iter().map(|id| title.team_key(id)).collect();
    let team = |slot: u8| {
        keys.get(usize::from(slot))
            .map(|key| {
                let named = facts.teams.iter().find(|team| &team.id == key);
                named.map_or_else(
                    || strings.get_or_id(key).to_string(),
                    |team| team.label(strings).to_string(),
                )
            })
            .unwrap_or_default()
    };
    let player = facts.board.and_then(|board| board.player());
    let plan = Plan {
        zone: facts.zone.is_some(),
        field: facts.board.is_some_and(|board| board.rows.len() > 1) && facts.zone.is_none(),
        tournament: facts.tournament.map(|progress| {
            if progress.is_last_leg() {
                Leg::Last
            } else {
                Leg::HasNext
            }
        }),
    };
    let laps = facts
        .laps
        .iter()
        .take(LAP_ROWS)
        .enumerate()
        .map(|(index, ticks)| Row {
            root: strings.get_or_id(&format!("Lap {}", index + 1)).to_string(),
            value: time(u64::from(*ticks)),
            ..Row::default()
        })
        .collect();
    let total = player.and_then(|row| row.finish_tick).map(|tick| Row {
        root: strings.get_or_id("Total Time").to_string(),
        value: time(tick),
        ..Row::default()
    });
    let zone = facts
        .zone
        .as_ref()
        .map(|zone| {
            [
                ("Total Zones Clear", Some(zone.zones_cleared)),
                ("Total Laps Clear", zone.laps_cleared),
                ("Perfect Laps", zone.perfect_laps),
            ]
            .into_iter()
            .filter_map(|(id, count)| {
                Some(Row {
                    root: strings.get_or_id(id).to_string(),
                    value: count?.to_string(),
                    ..Row::default()
                })
            })
            .collect()
        })
        .unwrap_or_default();
    let field = facts
        .board
        .map(|board| {
            board
                .rows
                .iter()
                .map(|row| Row {
                    root: team(row.slot),
                    value: row
                        .finish_tick
                        .map_or_else(|| strings.get_or_id("DNF").to_string(), time),
                    extra: row
                        .best_lap_ticks
                        .map(|ticks| time(u64::from(ticks)))
                        .unwrap_or_default(),
                    ..Row::default()
                })
                .collect()
        })
        .unwrap_or_default();
    let (race_standing, tournament_standing) = match (facts.board, facts.tournament) {
        (Some(board), Some(progress)) => {
            let leg = board
                .rows
                .iter()
                .map(|row| Row {
                    root: row.place.to_string(),
                    value: team(row.slot),
                    time: row.finish_tick.map(time).unwrap_or_default(),
                    extra: oag_race::tournament::points_for_place(row.place, row.in_the_race())
                        .to_string(),
                })
                .collect();
            let mut slots: Vec<u8> = board.rows.iter().map(|row| row.slot).collect();
            slots.sort_by_key(|&slot| progress.rank(usize::from(slot)));
            let totals = slots
                .into_iter()
                .enumerate()
                .map(|(index, slot)| Row {
                    root: (index + 1).to_string(),
                    value: team(slot),
                    extra: progress.points(usize::from(slot)).to_string(),
                    ..Row::default()
                })
                .collect();
            (leg, totals)
        }
        _ => (Vec::new(), Vec::new()),
    };
    Model {
        plan,
        outcome: Some(match player.and_then(|row| row.finish_tick) {
            Some(_) => "Race Complete",
            None => "Ship Destroyed",
        }),
        laps,
        total,
        zone,
        field,
        race_standing,
        tournament_standing,
        medal: facts.medal,
        progress: facts
            .tournament
            .map(|progress| format!("{}/{}", progress.leg_number(), progress.leg_count())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scoreboard::{Craft, build};

    /// Laps, the total and the field's columns print the times they are given: a lap never
    /// held the countdown, and the board's finish is already on the racing clock.
    #[test]
    fn no_time_on_a_page_loses_the_countdown() {
        let craft = Craft {
            slot: 0,
            person: true,
            place: 1,
            lap: 4,
            finish_tick: Some(8_912),
            best_lap_ticks: Some(2_884),
            points: None,
        };
        let board = build(&[craft], Some(3), 8_912);
        let words = model(
            &Facts {
                board: Some(&board),
                roster: &[],
                teams: &[],
                laps: &[2_963, 2_889, 2_884],
                zone: None,
                tournament: None,
                medal: None,
            },
            oag_pulse::TITLE,
            &StringTable::default(),
        );
        let laps: Vec<&str> = words.laps.iter().map(|row| row.value.as_str()).collect();
        assert_eq!(laps, ["0.49.38", "0.48.15", "0.48.06"]);
        assert_eq!(
            words.total.expect("a finisher has a total").value,
            "2.28.53"
        );
        assert_eq!(words.field[0].value, "2.28.53");
        assert_eq!(words.field[0].extra, "0.48.06");
    }
}
