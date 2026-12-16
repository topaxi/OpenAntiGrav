//! What a Zone run leaves behind: the zone reached, the perfect zones and the score, and no
//! lap or race time (`docs/gameplay/race-modes.md`, "What a Zone run records").
//!
//! The original's `Zone Records` grid and track panel are keyed on the circuit alone, with no
//! speed class, so a best is read across every class row of the title, circuit and mode. Each of
//! the three is kept as a best of its own (chosen, not measured: the original ranks whole runs).

use super::{Key, Record, Store};

/// [`oag_race::Mode::Zone`]'s name, the [`Key::mode`] of a Zone row.
const ZONE_MODE: &str = "zone";

/// The [`Key::mode`] of a Pure Free Play race, which runs as a Single Race and files apart from
/// it because it records nothing.
pub const FREE_PLAY_MODE: &str = "free_play";

/// Whether rows of `mode` are Zone rows, which hold the zone, perfect zones and score.
#[must_use]
pub fn is_zone_row(mode: &str) -> bool {
    mode == ZONE_MODE
}

/// Whether rows of `mode` keep lap and race times, and a lap beating one is announced. The
/// original's stored lap has slots for Single Race, Tournament, Time Trial and Speed Lap only
/// (`Profile_GetStoredLapRecord`, [`oag_race::Mode::keeps_times`]), so a Zone, Eliminator, Head
/// to Head or Free Play row keeps none.
#[must_use]
pub fn keeps_times(mode: &str) -> bool {
    mode != FREE_PLAY_MODE
        && oag_race::Mode::from_name(mode).is_none_or(oag_race::Mode::keeps_times)
}

/// One Zone run's numbers, or the bests of a circuit; `0` is none.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ZoneRun {
    /// The zone reached.
    pub zones: u32,
    /// Zones cleared without touching anything.
    pub perfect_zones: u32,
    /// The run's score.
    pub score: u32,
}

impl Record {
    /// Drops the times a Zone row must not hold, read from a file that has them.
    pub(super) fn drop_unkept_times(&mut self) {
        if !keeps_times(&self.mode) {
            self.best_lap_ticks = None;
            self.last_best_lap_ticks = None;
            self.best_total_ticks = None;
        }
    }

    pub(super) fn keep_zone_run(&mut self, run: ZoneRun) {
        let best = |held: Option<u32>, new: u32| held.max((new > 0).then_some(new));
        self.best_zone = best(self.best_zone, run.zones);
        self.best_perfect_zones = best(self.best_perfect_zones, run.perfect_zones);
        self.best_score = best(self.best_score, run.score);
    }
}

impl Store {
    /// The Zone bests of `title`'s circuit `track`, across speed classes.
    #[must_use]
    pub fn zone_best(&self, title: &str, track: Option<&str>) -> ZoneRun {
        let key = Key::new(title, track, ZONE_MODE, "");
        ZoneRun {
            zones: self.best_of(&key, |row| row.best_zone),
            perfect_zones: self.best_of(&key, |row| row.best_perfect_zones),
            score: self.best_of(&key, |row| row.best_score),
        }
    }

    /// The zone a 2048 Zone event's HUD counts towards, by what the player holds on it
    /// ([`oag_2048::campaign::zone_goal`]). The original keeps a best zone per event and this
    /// store one per circuit, which is what an event at its elite pass gets.
    #[must_use]
    pub(crate) fn zone_event_goal(
        &self,
        key: &Key,
        campaign_title: Option<&str>,
        event: &oag_raceplay::Campaign2048Progress,
    ) -> Option<u32> {
        use oag_2048::campaign::{EventKind, Tier, zone_goal};
        let bars = event
            .objectives
            .filter(|bars| bars.kind == EventKind::Zone)?;
        let held = self
            .campaign_medal(campaign_title.unwrap_or(&key.title), &event.name)
            .and_then(|row| row.best_medal)
            .map(|medal| match medal {
                super::Medal::Gold => Tier::Elite,
                super::Medal::Silver | super::Medal::Bronze => Tier::Pass,
            });
        let best = self.zone_best(&key.title, Some(&key.track)).zones;
        zone_goal(&bars, held, (best > 0).then_some(best))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::records::{Medal, Observation, PersonalBest, parse};

    fn key(class: &str) -> Key {
        Key::new("Pulse", Some("16_track"), ZONE_MODE, class)
    }

    fn run(zones: u32, perfect_zones: u32, score: u32) -> Observation {
        Observation {
            finished: true,
            place: Some(1),
            laps_completed: 3,
            tick: 9000,
            best_lap_ticks: Some(1500),
            campaign_medal: None,
            campaign_difficulty: None,
            zone: Some(ZoneRun {
                zones,
                perfect_zones,
                score,
            }),
        }
    }

    /// Fails if the goal stays on the pass bar of an event the player holds.
    #[test]
    fn a_held_zone_event_aims_past_its_pass_bar() {
        use oag_2048::campaign::{EventKind, EventObjectives, ObjectiveRule};
        let rule = |target| ObjectiveRule {
            objective_type: None,
            target: Some(target),
        };
        let event = oag_raceplay::Campaign2048Progress {
            name: "2048 - Event 3-2".to_string(),
            objectives: Some(EventObjectives {
                kind: EventKind::Zone,
                pass: rule(15),
                elite: rule(25),
            }),
            ai: None,
            xp_awards: None,
            xp_ranks: None,
            xp_column: oag_tables::xp::Column::Zone,
        };
        let key = key("");
        let mut store = Store::default();
        assert_eq!(store.zone_event_goal(&key, None, &event), Some(15));
        for (medal, goal) in [(Medal::Bronze, 25), (Medal::Gold, 31)] {
            store.record(key.clone(), run(31, 0, 0));
            store.record_campaign(&key.title, &event.name, Some(medal), None);
            assert_eq!(store.zone_event_goal(&key, None, &event), Some(goal));
        }
    }

    #[test]
    fn the_mode_name_is_the_races_own() {
        assert_eq!(oag_race::Mode::Zone.name(), ZONE_MODE);
        assert!(keeps_times(oag_race::Mode::TimeTrial.name()));
    }

    #[test]
    fn a_zone_run_keeps_no_lap_and_no_total_and_says_no_lap_record() {
        let mut store = Store::default();
        let observation = run(20, 4, 9000);
        let best = PersonalBest::compare("zone", store.get(&key("venom")), &observation);
        assert_eq!(best, PersonalBest::default());
        store.record(key("venom"), observation);
        let row = store.get(&key("venom")).expect("recorded");
        assert_eq!(row.best_lap_ticks, None);
        assert_eq!(row.last_best_lap_ticks, None);
        assert_eq!(row.best_total_ticks, None);
        assert_eq!(row.last_laps_completed, 3);
    }

    #[test]
    fn the_zone_bests_are_the_circuits_across_classes_and_never_shrink() {
        let mut store = Store::default();
        store.record(key("venom"), run(20, 4, 9000));
        store.record(key("flash"), run(15, 9, 12_000));
        store.record(key("venom"), run(3, 0, 10));
        assert_eq!(
            store.zone_best("pulse", Some("16_track")),
            ZoneRun {
                zones: 20,
                perfect_zones: 9,
                score: 12_000
            }
        );
        assert_eq!(
            store.zone_best("pulse", Some("17_track")),
            ZoneRun::default()
        );
    }

    /// A file written with Zone lap times on it loads without them, and a lap
    /// row of another mode keeps its own.
    #[test]
    fn a_stored_zone_lap_is_dropped_on_load() {
        let row = |mode: &str| {
            format!(
                "[[records]]\ntitle = \"pulse\"\ntrack = \"16_track\"\nmode = \"{mode}\"\n\
                 class = \"venom\"\nbest_lap_ticks = 1500\nbest_total_ticks = 9000\n\
                 last_best_lap_ticks = 1500\nbest_score = 40\n"
            )
        };
        let text = format!("{}{}", row("zone"), row("time_trial"));
        let (store, _) = parse(&text).expect("parses");
        let zone = store.get(&key("venom")).expect("kept");
        assert_eq!(
            (
                zone.best_lap_ticks,
                zone.last_best_lap_ticks,
                zone.best_total_ticks
            ),
            (None, None, None)
        );
        assert_eq!(zone.best_score, Some(40));
        let timed = store
            .get(&Key::new("pulse", Some("16_track"), "time_trial", "venom"))
            .expect("kept");
        assert_eq!(timed.best_lap_ticks, Some(1500));
        assert_eq!(timed.best_total_ticks, Some(9000));
    }
}
