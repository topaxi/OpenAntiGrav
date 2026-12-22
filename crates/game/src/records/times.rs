//! Which modes store lap and race times and announce a record against them: the original's
//! stored-lap getter has a slot for Single Race, Tournament, Time Trial and Speed Lap only
//! (`docs/gameplay/race-modes.md`, "What a run records").

use super::{FREE_PLAY_MODE, Key};

impl Key {
    /// This key for a race launched from the campaign cell named `cell`: a Pure Free Play race
    /// runs as a Single Race and takes [`FREE_PLAY_MODE`], which keeps no time.
    #[must_use]
    pub fn filed_for_cell(mut self, cell: Option<&str>) -> Self {
        if cell.is_some_and(oag_tables::pure_campaign::is_free_play) {
            self.mode = FREE_PLAY_MODE.to_string();
        }
        self
    }
}

/// Whether a finished run of `mode` files its length as a race total. A speed lap runs until it
/// is ended, so its length is none (`docs/gameplay/race-modes.md`, "Speed lap").
pub(super) fn files_total(mode: &str) -> bool {
    mode != oag_race::Mode::SpeedLap.name()
}

#[cfg(test)]
mod tests {
    use super::super::{Observation, PersonalBest, Record, Store, keeps_times};
    use super::*;

    fn run() -> Observation {
        Observation {
            finished: true,
            place: Some(1),
            laps_completed: 3,
            tick: 6000,
            best_lap_ticks: Some(1900),
            campaign_medal: None,
            campaign_difficulty: None,
            zone: None,
        }
    }

    fn key(mode: &str) -> Key {
        Key::new("pulse", Some("16_track"), mode, "venom")
    }

    fn free_play_key() -> Key {
        key("single_race").filed_for_cell(Some("freeplay/16_track/Venom"))
    }

    fn row(store: &Store, key: &Key) -> Record {
        store.get(key).expect("a row").clone()
    }

    #[test]
    fn eliminator_head_to_head_and_free_play_store_no_time_and_announce_no_record() {
        for key in [key("eliminator"), key("head_to_head"), free_play_key()] {
            assert!(!keeps_times(&key.mode), "{}", key.mode);
            let mut store = Store::default();
            store.record(key.clone(), run());
            let held = row(&store, &key);
            assert_eq!(held.best_lap_ticks, None, "{}", key.mode);
            assert_eq!(held.best_total_ticks, None, "{}", key.mode);
            assert_eq!(held.last_best_lap_ticks, None, "{}", key.mode);
            let pb = PersonalBest::compare(&key.mode, None, &run());
            assert!(!pb.lap_improved && !pb.total_improved, "{}", key.mode);
            assert_eq!((pb.best_lap_ticks, pb.best_total_ticks), (None, None));
        }
    }

    #[test]
    fn single_race_time_trial_speed_lap_and_tournament_still_record() {
        for mode in ["single_race", "time_trial", "speed_lap", "tournament"] {
            assert!(keeps_times(mode), "{mode}");
            let key = key(mode);
            let mut store = Store::default();
            store.record(key.clone(), run());
            let held = row(&store, &key);
            assert_eq!(held.best_lap_ticks, Some(1900), "{mode}");
            // A speed lap runs until it is ended, so its length is no race time.
            let total = mode != "speed_lap";
            assert_eq!(held.best_total_ticks, total.then_some(6000), "{mode}");
            let pb = PersonalBest::compare(mode, None, &run());
            assert!(pb.lap_improved, "{mode}");
            assert_eq!(pb.total_improved, total, "{mode}");
        }
    }

    #[test]
    fn a_free_play_cell_files_apart_and_a_plain_race_does_not() {
        assert_eq!(free_play_key().mode, FREE_PLAY_MODE);
        assert_eq!(
            key("single_race").filed_for_cell(Some("arcade/3")),
            key("single_race")
        );
        assert_eq!(key("single_race").filed_for_cell(None), key("single_race"));
    }

    #[test]
    fn a_file_that_holds_times_for_a_mode_that_keeps_none_loses_them() {
        let text = "[[records]]\ntitle = \"pulse\"\ntrack = \"16_track\"\nmode = \"eliminator\"\n\
                    class = \"venom\"\nbest_lap_ticks = 1500\nbest_total_ticks = 9000\n\
                    last_best_lap_ticks = 1500\n";
        let (store, _) = crate::records::parse(text).expect("parses");
        let held = row(&store, &key("eliminator"));
        assert_eq!(held.best_lap_ticks, None);
        assert_eq!(held.best_total_ticks, None);
    }
}
