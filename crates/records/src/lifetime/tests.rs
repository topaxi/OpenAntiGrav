//! The lifetime counters, through the pure functions only.

use super::*;
use crate::{Key, Observation, parse};

fn race(store: &mut Store, mode: &str, ticks: u64, laps: u32) {
    store.record(
        Key::new("pulse", Some("16_track"), mode, "venom"),
        Observation {
            finished: true,
            place: Some(1),
            laps_completed: laps,
            tick: ticks,
            best_lap_ticks: None,
            campaign_medal: None,
            campaign_difficulty: None,
            zone: None,
        },
    );
}

#[test]
fn a_recorded_race_adds_its_laps_and_its_time_to_its_mode() {
    let mut store = Store::default();
    race(&mut store, "speed_lap", 3600, 2);
    race(&mut store, "speed_lap", 1800, 1);
    race(&mut store, "zone", 600, 0);
    let view = store.lifetime("Pulse");
    assert_eq!(view.general(2), 3.0, "laps");
    assert_eq!(view.general(13), 90.0, "speed lap seconds");
    assert_eq!(view.general(8), 10.0, "zone seconds");
    assert_eq!(view.general(6), 0.0, "a mode never raced");
    assert_eq!(
        view.general(5),
        100.0,
        "total time is every race and the menus"
    );
    store.count_menu_seconds("pulse", 25.0);
    assert_eq!(store.lifetime("pulse").general(5), 125.0);
    assert_eq!(store.lifetime("pulse").general(85), 25.0);
    assert_eq!(
        store.lifetime("pure").general(2),
        0.0,
        "another title is untouched"
    );
}

#[test]
fn the_favourite_song_is_the_most_played_and_the_first_on_a_tie() {
    let mut store = Store::default();
    assert_eq!(store.lifetime("pulse").favourite(3), None);
    for song in ["Zeta", "Alpha", "Alpha", "Zeta"] {
        store.count_song("pulse", song);
    }
    assert_eq!(store.lifetime("pulse").general(69), 4.0);
    assert_eq!(
        store.lifetime("pulse").favourite(3).as_deref(),
        Some("Alpha")
    );
    store.count_song("pulse", "Zeta");
    assert_eq!(
        store.lifetime("pulse").favourite(3).as_deref(),
        Some("Zeta")
    );
    assert_eq!(
        store.lifetime("pulse").favourite(0),
        None,
        "only member 3 is the music"
    );
    store.count_song(
        "pulse",
        "A track whose name is longer than thirty characters",
    );
    store.count_song(
        "pulse",
        "A track whose name is longer than thirty characters",
    );
    store.count_song(
        "pulse",
        "A track whose name is longer than thirty characters",
    );
    assert_eq!(
        store
            .lifetime("pulse")
            .favourite(3)
            .unwrap()
            .chars()
            .count(),
        30,
        "the original copies the name into a 30 character field"
    );
}

#[test]
fn the_counters_survive_the_file_and_an_old_file_has_none() {
    let mut store = Store::default();
    race(&mut store, "single_race", 7200, 3);
    store.count_song("pulse", "Fenix Funk 5");
    store.count_menu_seconds("pulse", 61.5);
    let text = toml::to_string_pretty(&store).expect("serialises");
    let (back, notes) = parse(&text).expect("parses");
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(back.lifetime("pulse").general(6), 120.0);
    assert_eq!(back.lifetime("pulse").general(69), 1.0);
    assert_eq!(back.lifetime("pulse").general(85), 61.5);
    let (old, notes) = parse("xp = 4\n").expect("parses");
    assert!(notes.is_empty());
    assert_eq!(old.lifetime("pulse").events(), 0);
}

#[test]
fn a_song_or_menu_time_marks_the_counters_unsaved_until_taken() {
    let mut store = Store::default();
    assert!(!store.take_lifetime_unsaved());
    store.count_menu_seconds("pulse", 1.0);
    assert!(store.take_lifetime_unsaved());
    assert!(!store.take_lifetime_unsaved());
}

#[test]
fn a_run_filed_at_each_pause_is_counted_once() {
    let mut store = Store::default();
    let mut counted = Counted::default();
    // The last reading has a lap fewer, as after a craft crosses the line backwards.
    for (ticks, laps) in [(3600, 2), (3900, 2), (7200, 4), (7300, 3)] {
        let obs = Observation {
            finished: false,
            place: Some(1),
            laps_completed: laps,
            tick: ticks,
            best_lap_ticks: None,
            campaign_medal: None,
            campaign_difficulty: None,
            zone: None,
        };
        let key = Key::new("pulse", Some("16_track"), "speed_lap", "venom");
        store.record_run(key, obs, &mut counted);
    }
    let view = store.lifetime("pulse");
    assert_eq!(view.general(2), 3.0, "laps");
    assert_eq!(
        view.general(13),
        (7300.0 / 60.0) as f32,
        "speed lap seconds"
    );
}
