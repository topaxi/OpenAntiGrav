//! What [`super`] is asserted to do: the merge rule, the tolerant parse and
//! the shape a fresh record takes - all through the pure functions, never
//! [`super::load`]/[`super::save`], which touch a real config directory and
//! would make the suite pass on one machine only. See `settings/tests.rs`,
//! which keeps the same split for the same reason.

use super::*;

fn key(track: &str) -> Key {
    Key::new("pulse", Some(track), "single_race", "venom")
}

/// The disc's own rule, replicated: a finisher's laps read as the target, not
/// one past it.
#[test]
fn a_finisher_completes_exactly_the_target() {
    assert_eq!(laps_completed(4, true, Some(3)), 3);
}

/// An abandoned race reports what it actually got through.
#[test]
fn an_unfinished_race_completes_one_less_than_its_lap_counter() {
    assert_eq!(laps_completed(2, false, Some(3)), 1);
    assert_eq!(laps_completed(1, false, Some(3)), 0);
}

/// Speed Lap and Zone never finish - `laps_target` is `None` - so this is the
/// only formula either mode ever reaches.
#[test]
fn a_mode_with_no_target_always_takes_the_lap_counter_branch() {
    assert_eq!(laps_completed(5, false, None), 4);
    // `finished` cannot really be `true` with no target in practice, but the
    // arithmetic still has to not panic on the lap-zero edge either way.
    assert_eq!(laps_completed(0, false, None), 0);
}

/// The case the whole key exists to prevent: two spellings of one class must
/// not open two rows.
#[test]
fn a_key_lower_cases_every_part() {
    let a = Key::new(
        "Pulse",
        Some(r"Data\Environments\32_Track\track.vex"),
        "single_race",
        "VENOM",
    );
    let b = Key::new(
        "pulse",
        Some(r"data\environments\32_track\track.vex"),
        "single_race",
        "venom",
    );
    assert_eq!(a, b);
}

#[test]
fn a_missing_circuit_falls_back_to_the_named_constant() {
    let k = Key::new("pulse", None, "time_trial", "venom");
    assert_eq!(k.track, NO_CIRCUIT);
}

/// The first race on a key creates its row, seeded from that one
/// observation - nothing is "the best of one and something invented".
#[test]
fn the_first_race_on_a_key_seeds_every_field_from_itself() {
    let mut store = Store::default();
    store.record(
        key("16_track"),
        Observation {
            finished: true,
            place: Some(1),
            laps_completed: 3,
            tick: 6000,
            best_lap_ticks: Some(1900),
            campaign_medal: None,
            campaign_difficulty: None,
            zone: None,
        },
    );
    let row = store.get(&key("16_track")).expect("just recorded");
    assert_eq!(row.best_lap_ticks, Some(1900));
    assert_eq!(row.best_total_ticks, Some(6000));
    assert!(row.last_finished);
    assert_eq!(row.last_place, Some(1));
    assert_eq!(row.last_laps_completed, 3);
    assert_eq!(row.last_tick, 6000);
    assert_eq!(row.last_best_lap_ticks, Some(1900));
}

/// The bar this whole module exists to clear: a slower second race must not
/// erase a faster first one, even though it is now "the last result".
#[test]
fn a_slower_race_does_not_erase_the_standing_best() {
    let mut store = Store::default();
    store.record(
        key("16_track"),
        Observation {
            finished: true,
            place: Some(1),
            laps_completed: 3,
            tick: 6000,
            best_lap_ticks: Some(1900),
            campaign_medal: None,
            campaign_difficulty: None,
            zone: None,
        },
    );
    store.record(
        key("16_track"),
        Observation {
            finished: true,
            place: Some(3),
            laps_completed: 3,
            tick: 6500,
            best_lap_ticks: Some(2100),
            campaign_medal: None,
            campaign_difficulty: None,
            zone: None,
        },
    );
    let row = store.get(&key("16_track")).expect("still there");
    assert_eq!(row.best_lap_ticks, Some(1900), "the faster lap survives");
    assert_eq!(
        row.best_total_ticks,
        Some(6000),
        "the faster total survives"
    );
    // But the "last race" fields always take the newest race, worse or not -
    // that is what "last" promises.
    assert_eq!(row.last_place, Some(3));
    assert_eq!(row.last_tick, 6500);
    assert_eq!(row.last_best_lap_ticks, Some(2100));
}

/// The opposite direction: a faster race does improve both bests.
#[test]
fn a_faster_race_improves_both_bests() {
    let mut store = Store::default();
    store.record(
        key("16_track"),
        Observation {
            finished: true,
            place: Some(2),
            laps_completed: 3,
            tick: 6500,
            best_lap_ticks: Some(2100),
            campaign_medal: None,
            campaign_difficulty: None,
            zone: None,
        },
    );
    store.record(
        key("16_track"),
        Observation {
            finished: true,
            place: Some(1),
            laps_completed: 3,
            tick: 6000,
            best_lap_ticks: Some(1900),
            campaign_medal: None,
            campaign_difficulty: None,
            zone: None,
        },
    );
    let row = store.get(&key("16_track")).expect("still there");
    assert_eq!(row.best_lap_ticks, Some(1900));
    assert_eq!(row.best_total_ticks, Some(6000));
}

/// The reason `best_total_ticks` is gated on `finished` and `best_lap_ticks`
/// is not: an abandoned Speed Lap run has a real fast lap and no real total.
#[test]
fn an_unfinished_race_can_still_set_a_best_lap_but_never_a_best_total() {
    let mut store = Store::default();
    store.record(
        key("06_track"),
        Observation {
            finished: false,
            place: Some(1),
            laps_completed: 4,
            tick: 9000,
            best_lap_ticks: Some(1800),
            campaign_medal: None,
            campaign_difficulty: None,
            zone: None,
        },
    );
    let row = store.get(&key("06_track")).expect("just recorded");
    assert_eq!(row.best_lap_ticks, Some(1800), "a lap was completed");
    assert_eq!(row.best_total_ticks, None, "the race was never finished");
    assert!(!row.last_finished);
    assert_eq!(row.last_tick, 9000, "the tick it was left on, not a finish");
}

/// Two different tracks are two different rows, never merged.
#[test]
fn different_tracks_do_not_share_a_row() {
    let mut store = Store::default();
    store.record(
        key("16_track"),
        Observation {
            finished: true,
            place: Some(1),
            laps_completed: 3,
            tick: 6000,
            best_lap_ticks: Some(1900),
            campaign_medal: None,
            campaign_difficulty: None,
            zone: None,
        },
    );
    store.record(
        key("06_track"),
        Observation {
            finished: true,
            place: Some(1),
            laps_completed: 3,
            tick: 5000,
            best_lap_ticks: Some(1600),
            campaign_medal: None,
            campaign_difficulty: None,
            zone: None,
        },
    );
    assert_eq!(store.rows().len(), 2);
    assert_eq!(
        store.get(&key("16_track")).unwrap().best_total_ticks,
        Some(6000)
    );
    assert_eq!(
        store.get(&key("06_track")).unwrap().best_total_ticks,
        Some(5000)
    );
}

/// A row order that must not depend on insertion order, for the reason
/// [`Store`]'s own doc gives: a stable rewrite.
#[test]
fn rows_stay_sorted_regardless_of_insertion_order() {
    let mut store = Store::default();
    for track in ["09_track", "01_track", "16_track"] {
        store.record(
            key(track),
            Observation {
                finished: true,
                place: Some(1),
                laps_completed: 3,
                tick: 6000,
                best_lap_ticks: Some(1900),
                campaign_medal: None,
                campaign_difficulty: None,
                zone: None,
            },
        );
    }
    let tracks: Vec<&str> = store.rows().iter().map(|row| row.track.as_str()).collect();
    assert_eq!(tracks, ["01_track", "09_track", "16_track"]);
}

/// A round trip through the exact bytes [`super::save`] would write, without
/// touching a real file - `toml::to_string_pretty` plus [`parse`], the same
/// pairing `save`/`load` use on disk.
#[test]
fn a_store_round_trips_through_its_own_written_text() {
    let mut store = Store::default();
    store.record(
        key("16_track"),
        Observation {
            finished: true,
            place: Some(2),
            laps_completed: 3,
            tick: 6042,
            best_lap_ticks: Some(1987),
            campaign_medal: None,
            campaign_difficulty: None,
            zone: None,
        },
    );
    let text = toml::to_string_pretty(&store).expect("serialises");
    let (parsed, notes) = parse(&text).expect("parses back");
    assert!(
        notes.is_empty(),
        "a clean write should need no notes: {notes:?}"
    );
    assert_eq!(parsed.rows(), store.rows());
}

/// The bar the whole "deliberately not `Settings`'s own rule" section
/// promises: one bad row must not cost every other row in the file.
#[test]
fn one_malformed_row_is_dropped_and_every_other_row_survives() {
    let text = r#"
[[records]]
title = "pulse"
track = "16_track"
mode = "single_race"
class = "venom"
best_lap_ticks = 1900

[[records]]
title = "pulse"
track = "06_track"
mode = "single_race"
best_lap_ticks = "not a number"
"#;
    let (store, notes) = parse(text).expect("the document itself is valid TOML");
    assert_eq!(store.rows().len(), 1, "only the good row survives");
    assert_eq!(store.rows()[0].track, "16_track");
    assert_eq!(notes.len(), 1, "the bad row is named once: {notes:?}");
}

/// A key field missing entirely is the same kind of drop, not a panic and
/// not a default-filled row with an empty circuit name.
#[test]
fn a_row_missing_a_key_field_is_dropped_not_defaulted() {
    let text = r#"
[[records]]
title = "pulse"
track = "16_track"
mode = "single_race"
class = "venom"

[[records]]
title = "pulse"
mode = "single_race"
class = "venom"
"#;
    let (store, notes) = parse(text).expect("valid TOML");
    assert_eq!(store.rows().len(), 1);
    assert_eq!(notes.len(), 1);
}

/// A whole file that is not TOML at all is the one case [`parse`] refuses
/// outright - [`super::load`] is what decides to move it aside rather than
/// overwrite it, which this test does not reach.
#[test]
fn a_document_that_is_not_toml_at_all_is_an_error() {
    assert!(parse("this is not { valid toml at all").is_err());
}

/// A `records` key that exists but is not an array is treated as absent
/// rather than refused - a hand edit or a future shape, not a crash.
#[test]
fn a_non_array_records_key_starts_empty_with_a_note() {
    let (store, notes) = parse("records = \"oops\"").expect("still valid TOML");
    assert!(store.rows().is_empty());
    assert_eq!(notes.len(), 1);
}

/// An empty document is not an error - the ordinary shape of a file nobody
/// has raced under yet.
#[test]
fn an_empty_document_parses_to_an_empty_store_with_no_notes() {
    let (store, notes) = parse("").expect("empty is valid TOML");
    assert!(store.rows().is_empty());
    assert!(notes.is_empty());
}

/// A record from an older build that has not gained a later field yet still
/// parses, with that field defaulting rather than the whole row refusing -
/// the same promise `settings.rs` makes for its own tables.
#[test]
fn a_row_missing_every_optional_field_still_parses() {
    let text = r#"
[[records]]
title = "pulse"
track = "16_track"
mode = "time_trial"
class = "venom"
"#;
    let (store, notes) = parse(text).expect("valid TOML");
    assert!(notes.is_empty());
    let row = &store.rows()[0];
    assert_eq!(row.best_lap_ticks, None);
    assert_eq!(row.best_total_ticks, None);
    assert!(!row.last_finished);
}

fn observation_with_medal(medal: Option<Medal>) -> Observation {
    Observation {
        finished: true,
        place: Some(1),
        laps_completed: 3,
        tick: 6000,
        best_lap_ticks: Some(1900),
        campaign_medal: medal,
        campaign_difficulty: None,
        zone: None,
    }
}

/// The bar `Medal::better` exists to clear: a later, worse race must not
/// erase a standing gold, even though "last" still moves to it - the exact
/// mirror of `a_slower_race_does_not_erase_the_standing_best` above, for the
/// medal fields instead of the lap/total ones.
#[test]
fn a_gold_medal_is_never_downgraded_by_a_later_bronze() {
    let mut store = Store::default();
    store.record(key("16_track"), observation_with_medal(Some(Medal::Gold)));
    store.record(key("16_track"), observation_with_medal(Some(Medal::Bronze)));
    let row = store.get(&key("16_track")).expect("still there");
    assert_eq!(
        row.best_medal,
        Some(Medal::Gold),
        "the better medal survives"
    );
    assert_eq!(
        row.best_points,
        Some(3),
        "points stay in sync with the medal"
    );
    assert_eq!(
        row.last_medal,
        Some(Medal::Bronze),
        "but the last race is still reported as it actually went"
    );
}

/// The opposite direction: a better medal does replace a worse standing one.
#[test]
fn a_better_medal_upgrades_the_standing_best() {
    let mut store = Store::default();
    store.record(key("16_track"), observation_with_medal(Some(Medal::Silver)));
    store.record(key("16_track"), observation_with_medal(Some(Medal::Gold)));
    let row = store.get(&key("16_track")).expect("still there");
    assert_eq!(row.best_medal, Some(Medal::Gold));
    assert_eq!(row.best_points, Some(3));
}

/// A race with no campaign cell in play - `campaign_medal: None`, the only
/// value any real call site produces today - must not read as "no medal was
/// ever earned here" and erase a standing one.
#[test]
fn no_campaign_cell_leaves_the_standing_medal_untouched() {
    let mut store = Store::default();
    store.record(key("16_track"), observation_with_medal(Some(Medal::Gold)));
    store.record(key("16_track"), observation_with_medal(None));
    let row = store.get(&key("16_track")).expect("still there");
    assert_eq!(
        row.best_medal,
        Some(Medal::Gold),
        "the standing medal survives"
    );
    assert_eq!(row.last_medal, None, "but the last race truly had none");
}

/// `Store::record` keeps `best_points` derived from `best_medal` rather than
/// letting the two drift - checked directly against the measured
/// gold/silver/bronze = 3/2/1 table.
#[test]
fn best_points_matches_the_medal_it_was_earned_by() {
    let mut store = Store::default();
    store.record(key("16_track"), observation_with_medal(Some(Medal::Silver)));
    assert_eq!(store.get(&key("16_track")).unwrap().best_points, Some(2));
}

/// The first race on a key has nothing to compare against, and still counts
/// as the one that set the row - the same "seeded from itself" rule
/// [`Store::record`]'s own first test carries, mirrored here for the
/// comparison rather than the merge.
#[test]
fn personal_best_credits_the_first_race_on_a_key_with_setting_it() {
    let pb = PersonalBest::compare("time_trial", None, &observation_with_medal(None));
    assert_eq!(pb.best_lap_ticks, Some(1900));
    assert!(pb.lap_improved);
    assert_eq!(pb.best_total_ticks, Some(6000));
    assert!(pb.total_improved);
}

/// A race slower than the standing best does not move it, and is not the one
/// that set it - the comparison's own mirror of
/// `a_slower_race_does_not_erase_the_standing_best`.
#[test]
fn personal_best_does_not_credit_a_slower_race() {
    let previous = Record {
        best_lap_ticks: Some(1900),
        best_total_ticks: Some(6000),
        ..Record::default()
    };
    let obs = Observation {
        finished: true,
        place: Some(3),
        laps_completed: 3,
        tick: 6500,
        best_lap_ticks: Some(2100),
        campaign_medal: None,
        campaign_difficulty: None,
        zone: None,
    };
    let pb = PersonalBest::compare("time_trial", Some(&previous), &obs);
    assert_eq!(pb.best_lap_ticks, Some(1900), "the standing lap survives");
    assert!(!pb.lap_improved);
    assert_eq!(
        pb.best_total_ticks,
        Some(6000),
        "the standing total survives"
    );
    assert!(!pb.total_improved);
}

/// The opposite direction: a faster race both moves the standing bests and is
/// credited with having done it.
#[test]
fn personal_best_credits_a_faster_race() {
    let previous = Record {
        best_lap_ticks: Some(2100),
        best_total_ticks: Some(6500),
        ..Record::default()
    };
    let obs = Observation {
        finished: true,
        place: Some(1),
        laps_completed: 3,
        tick: 6000,
        best_lap_ticks: Some(1900),
        campaign_medal: None,
        campaign_difficulty: None,
        zone: None,
    };
    let pb = PersonalBest::compare("time_trial", Some(&previous), &obs);
    assert_eq!(pb.best_lap_ticks, Some(1900));
    assert!(pb.lap_improved);
    assert_eq!(pb.best_total_ticks, Some(6000));
    assert!(pb.total_improved);
}

/// An abandoned race can still improve the lap and never the total - the
/// comparison's mirror of
/// `an_unfinished_race_can_still_set_a_best_lap_but_never_a_best_total`.
#[test]
fn personal_best_never_credits_an_unfinished_race_with_the_total() {
    let previous = Record {
        best_total_ticks: Some(9000),
        ..Record::default()
    };
    let obs = Observation {
        finished: false,
        place: Some(1),
        laps_completed: 4,
        tick: 3000,
        best_lap_ticks: Some(1800),
        campaign_medal: None,
        campaign_difficulty: None,
        zone: None,
    };
    let pb = PersonalBest::compare("time_trial", Some(&previous), &obs);
    assert_eq!(pb.best_lap_ticks, Some(1800));
    assert!(pb.lap_improved, "the first lap ever recorded on this row");
    assert_eq!(
        pb.best_total_ticks,
        Some(9000),
        "the standing total is untouched, not overwritten by an in-progress tick"
    );
    assert!(!pb.total_improved);
}

/// A medal that ties the standing one - a later gold against an earlier gold
/// - is not "improved": [`Medal`]'s own `Ord` makes the comparison strict.
#[test]
fn personal_best_does_not_credit_a_medal_that_only_ties() {
    let previous = Record {
        best_medal: Some(Medal::Gold),
        best_points: Some(3),
        ..Record::default()
    };
    let pb = PersonalBest::compare(
        "time_trial",
        Some(&previous),
        &observation_with_medal(Some(Medal::Gold)),
    );
    assert_eq!(pb.best_medal, Some(Medal::Gold));
    assert!(!pb.medal_improved);
}

/// The medal mirror of `no_campaign_cell_leaves_the_standing_medal_untouched`:
/// no campaign cell in play this race is not evidence the standing medal
/// should be forgotten, nor is it this race's own doing.
#[test]
fn personal_best_leaves_the_standing_medal_untouched_with_no_campaign_cell() {
    let previous = Record {
        best_medal: Some(Medal::Silver),
        best_points: Some(2),
        ..Record::default()
    };
    let pb = PersonalBest::compare("time_trial", Some(&previous), &observation_with_medal(None));
    assert_eq!(pb.best_medal, Some(Medal::Silver));
    assert!(!pb.medal_improved);
}

/// The reason [`Medal`] carries its own `Serialize`/`Deserialize` rather
/// than deriving through its ordinal: a bare integer in the file would be
/// exactly the kind of value the in-race HUD's *opposite*-direction medal
/// ordinal could be misread against.
#[test]
fn a_medal_round_trips_as_a_lowercase_word_not_an_ordinal() {
    let mut store = Store::default();
    store.record(key("16_track"), observation_with_medal(Some(Medal::Gold)));
    let text = toml::to_string_pretty(&store).expect("serialises");
    assert!(
        text.contains("best_medal = \"gold\""),
        "expected a lowercase word in:\n{text}"
    );
    let (parsed, notes) = parse(&text).expect("parses back");
    assert!(
        notes.is_empty(),
        "a clean write should need no notes: {notes:?}"
    );
    assert_eq!(parsed.rows(), store.rows());
}

/// **A file written before `[[campaign]]` existed must still load.** The
/// whole point of a sibling table rather than a `Key` change: nothing about
/// the shape of `[[records]]` moved, so a pre-change file parses with no
/// notes and an empty campaign store rather than being dropped or refused.
#[test]
fn a_records_file_with_no_campaign_table_still_loads() {
    let text = "\
[[records]]
title = \"wipeout pulse\"
track = \"16_track\"
mode = \"single_race\"
class = \"venom\"
best_lap_ticks = 1987
";
    let (store, notes) = parse(text).expect("an old-shape file still parses");
    assert!(notes.is_empty(), "no note for an absent campaign table");
    assert_eq!(store.rows().len(), 1);
    assert!(store.campaign_rows().is_empty());
    assert_eq!(store.campaign_medal("wipeout pulse", "grid0_2_1"), None);
}

/// [`Store::record_campaign`]'s own best-of/last shape, and the round trip
/// through the exact bytes `records.toml` would hold - the sibling of
/// `a_medal_round_trips_as_a_lowercase_word_not_an_ordinal` above, for the
/// `[[campaign]]` table instead of `[[records]]`.
#[test]
fn a_campaign_cells_medal_is_never_downgraded_and_round_trips() {
    let mut store = Store::default();
    store.record_campaign("wipeout pulse", "grid0_2_1", Some(Medal::Silver), None);
    store.record_campaign("wipeout pulse", "grid0_2_1", Some(Medal::Gold), None);
    // A later run that scores no tier at all must not erase the standing
    // gold - `last_medal` takes it, `best_medal` does not.
    store.record_campaign("wipeout pulse", "grid0_2_1", None, None);

    let row = store
        .campaign_medal("Wipeout Pulse", "GRID0_2_1")
        .expect("found case-insensitively, the same way Key::new lower-cases");
    assert_eq!(row.best_medal, Some(Medal::Gold));
    assert_eq!(row.best_points, Some(3));
    assert_eq!(row.last_medal, None);

    let text = toml::to_string_pretty(&store).expect("serialises");
    let (parsed, notes) = parse(&text).expect("parses back");
    assert!(
        notes.is_empty(),
        "a clean write should need no notes: {notes:?}"
    );
    assert_eq!(parsed.campaign_rows(), store.campaign_rows());
}

/// [`Store::record_campaign`]'s own difficulty write, matching
/// `Race_RecordResult`'s own `record+8`/`record+9` tail decompiled in full
/// 2026-09-28 (`docs/ghidra/functions/psp-pulse-usa/race-campaign.md`'s "The
/// `record+8`/`record+9` write" section): a strict medal improvement
/// overwrites the stored difficulty unconditionally, even *down* to an
/// easier rung than what was stored; a worse medal never applies at all,
/// regardless of difficulty; and only an exact tie in medal tier compares
/// difficulty, and even then only ever raises it. Not title-gated - this is
/// Pulse's own measured mechanism, generalised to every title the same way
/// the pre-2026-09-28 "harder wins outright" guess was, but now resting on a
/// decompile rather than an inference from HD's migration routine.
#[test]
fn a_strict_medal_improvement_overwrites_difficulty_even_downward() {
    let mut store = Store::default();
    store.record_campaign(
        "wipeout pulse",
        "grid0_2_1",
        Some(Medal::Bronze),
        Some(Difficulty::Hard),
    );
    // Silver beats the standing bronze outright - the difficulty stamped is
    // simply whatever this run was played at, `Easy`, even though that is
    // *easier* than the `Hard` it replaces.
    store.record_campaign(
        "wipeout pulse",
        "grid0_2_1",
        Some(Medal::Silver),
        Some(Difficulty::Easy),
    );
    let row = store
        .campaign_medal("wipeout pulse", "grid0_2_1")
        .expect("just recorded");
    assert_eq!(row.best_medal, Some(Medal::Silver));
    assert_eq!(row.best_difficulty, Some(Difficulty::Easy));
}

/// The one branch `Race_RecordResult` does compare difficulty in: an exact
/// tie in medal tier only ever *raises* the stored rung, never lowers it.
#[test]
fn a_tied_medal_only_ever_raises_the_stored_difficulty() {
    let mut store = Store::default();
    store.record_campaign(
        "wipeout pulse",
        "grid0_2_1",
        Some(Medal::Silver),
        Some(Difficulty::Easy),
    );
    // Silver again, now at Hard - a tie in medal, so the harder rung wins.
    store.record_campaign(
        "wipeout pulse",
        "grid0_2_1",
        Some(Medal::Silver),
        Some(Difficulty::Hard),
    );
    let row = store
        .campaign_medal("wipeout pulse", "grid0_2_1")
        .expect("just recorded");
    assert_eq!(row.best_medal, Some(Medal::Silver));
    assert_eq!(row.best_difficulty, Some(Difficulty::Hard));

    // Silver again, at Easy - still a tie in medal, but Easy does not beat
    // the stored Hard, so the difficulty stays put.
    store.record_campaign(
        "wipeout pulse",
        "grid0_2_1",
        Some(Medal::Silver),
        Some(Difficulty::Easy),
    );
    let row = store
        .campaign_medal("wipeout pulse", "grid0_2_1")
        .expect("just recorded");
    assert_eq!(row.best_medal, Some(Medal::Silver));
    assert_eq!(row.best_difficulty, Some(Difficulty::Hard));
}

/// A worse medal never applies at all - `best_medal`/`best_difficulty` both
/// stay put, regardless of what difficulty the worse run was played at.
#[test]
fn a_worse_medal_never_applies_regardless_of_its_own_difficulty() {
    let mut store = Store::default();
    store.record_campaign(
        "wipeout pulse",
        "grid0_2_1",
        Some(Medal::Gold),
        Some(Difficulty::Easy),
    );
    store.record_campaign(
        "wipeout pulse",
        "grid0_2_1",
        Some(Medal::Bronze),
        Some(Difficulty::Hard),
    );
    let row = store
        .campaign_medal("wipeout pulse", "grid0_2_1")
        .expect("just recorded");
    assert_eq!(row.best_medal, Some(Medal::Gold));
    assert_eq!(row.best_difficulty, Some(Difficulty::Easy));
}

/// A stored row with no [`CampaignRecord::best_difficulty`] at all (every
/// row written before this field existed) falls back to comparing the medal
/// alone, exactly the pre-existing behaviour - not the harder-wins rule,
/// which needs both sides to know their own rung.
#[test]
fn an_undifferenced_stored_row_falls_back_to_plain_medal_comparison() {
    let mut store = Store::default();
    store.record_campaign("wipeout hd", "grid8_2_1", Some(Medal::Gold), None);
    // Even at Hard, a worse medal does not overwrite a better one when the
    // stored row's own rung is unknown.
    store.record_campaign(
        "wipeout hd",
        "grid8_2_1",
        Some(Medal::Bronze),
        Some(Difficulty::Hard),
    );
    let row = store
        .campaign_medal("wipeout hd", "grid8_2_1")
        .expect("just recorded");
    assert_eq!(row.best_medal, Some(Medal::Gold));
}

/// [`Store::record_loyalty`] accumulates rather than overwrites, caps at
/// `100_000` the same place `Loyalty_AccumulateTotal` does, and round-trips
/// through a write the same way [`CampaignRecord`] does.
#[test]
fn loyalty_accumulates_caps_and_round_trips() {
    let pulse = oag_pulse::TITLE;
    let mut store = Store::default();
    assert_eq!(store.loyalty_total(pulse, "assegai"), 0);

    assert_eq!(store.record_loyalty(pulse, "Assegai", 90), 90);
    assert_eq!(
        store.record_loyalty(pulse, "assegai", 90),
        180,
        "case-insensitive"
    );
    assert_eq!(store.loyalty_total(pulse, "assegai"), 180);

    // A different team gets its own row, not a shared one.
    store.record_loyalty(pulse, "qirex", 30);
    assert_eq!(store.loyalty_total(pulse, "assegai"), 180);
    assert_eq!(store.loyalty_total(pulse, "qirex"), 30);

    assert_eq!(
        store.record_loyalty(pulse, "assegai", 99_999),
        100_000,
        "capped, not left to overflow past it"
    );

    let text = toml::to_string_pretty(&store).expect("serialises");
    let (parsed, notes) = parse(&text).expect("parses back");
    assert!(
        notes.is_empty(),
        "a clean write should need no notes: {notes:?}"
    );
    assert_eq!(parsed.loyalty_total(pulse, "qirex"), 30);
}

/// A `[[loyalty]]` table holds **one row per team**, so two rows for one team are a malformed
/// file: the first was the only one any read could see, and the second was banked progress that
/// nothing read and every save rewrote. Both fold, and each fold is named - the first because a
/// player loses nothing by being brought together, the second because the key is not the lower-cased
/// spelling the table is keyed on.
#[test]
fn duplicate_loyalty_rows_fold_into_the_teams_one_row_and_each_is_named() {
    let pulse = oag_pulse::TITLE;
    let text = "[[loyalty]]\nteam = \"assegai\"\ntotal = 9385\n\n\
                [[loyalty]]\nteam = \"assegai\"\ntotal = 165\n\n\
                [[loyalty]]\nteam = \" Feisar \"\ntotal = 40\n";
    let (store, notes) = parse(text).expect("parses");
    assert_eq!(store.loyalty_total(pulse, "Assegai"), 9550);
    assert_eq!(
        store.loyalty_total(pulse, "Feisar"),
        40,
        "a key folded to the lower-cased spelling the table is keyed on"
    );
    assert_eq!(
        notes,
        [
            "loyalty row for team \"assegai\" folded into the one kept for \"assegai\": +165",
            "loyalty row for team \" Feisar \" folded under its key \"feisar\"",
        ],
        "in file order"
    );
    // And the write is the clean shape: one row per team, so a reload needs no note.
    let (again, notes) =
        parse(&toml::to_string_pretty(&store).expect("serialises")).expect("parses back");
    assert!(notes.is_empty(), "a canonical write needs none: {notes:?}");
    assert_eq!(again.loyalty_total(pulse, "assegai"), 9550);
}

/// The class the fold does **not** fix, pinned so the claim on
/// [`super::loyalty::fold_keys`] stays honest: `parse` knows no title, so the fold can only trim
/// and lower-case, never apply a roster identity. Pulse keys the team its roster id `Mantis` stands
/// for as `mirage`, so a row spelled `Mantis` is kept under `mantis` - the fold names it, but the
/// total stays unreachable through the identity every read uses.
#[test]
fn a_fold_normalises_spelling_but_cannot_apply_a_roster_identity() {
    let pulse = oag_pulse::TITLE;
    let text = "[[loyalty]]\nteam = \" Mantis \"\ntotal = 500\n";
    let (store, notes) = parse(text).expect("parses");
    assert_eq!(
        notes,
        ["loyalty row for team \" Mantis \" folded under its key \"mantis\""],
        "the fold's own note says what it did: a key, not an identity"
    );
    assert_eq!(store.loyalty.len(), 1, "one row for one team");
    assert_eq!(
        store.loyalty[0].team, "mantis",
        "the row keeps its lower-cased spelling, not Pulse's identity for that team"
    );
    assert_eq!(
        store.loyalty_total(pulse, "Mantis"),
        0,
        "the read goes through `identity_of`, which finds no row for `mirage`"
    );
    assert_eq!(
        store.loyalty_best(pulse),
        0,
        "so an `<Unlock Team=\"any\">` row is not met by it either"
    );
}

/// One team's total is shared by every title that has the team, and a team only
/// one title has stays that title's.
#[test]
fn loyalty_is_shared_across_titles_by_team() {
    let mut store = Store::default();
    store.record_loyalty(oag_pulse::TITLE, "Feisar", 100);
    store.record_loyalty(oag_hd::TITLE, "feisar", 50);
    store.record_loyalty(oag_omega::TITLE, "Tigron", 70);
    for title in [
        oag_pulse::TITLE,
        oag_pure::TITLE,
        oag_hd::TITLE,
        oag_omega::TITLE,
    ] {
        assert_eq!(store.loyalty_total(title, "Feisar"), 150, "{}", title.name);
    }
    assert_eq!(
        store.loyalty_total(oag_pulse::TITLE, "Tigron"),
        70,
        "the row is by team"
    );
    assert_eq!(store.loyalty_best(oag_pulse::TITLE), 150);
    assert_eq!(store.loyalty_best(oag_omega::TITLE), 150);
    let mut tigron_only = Store::default();
    tigron_only.record_loyalty(oag_omega::TITLE, "Tigron", 70);
    assert_eq!(tigron_only.loyalty_best(oag_pulse::TITLE), 0);
    assert_eq!(tigron_only.loyalty_best(oag_omega::TITLE), 70);
}

/// A race flown out of a variant directory credits its **team**, not the directory:
/// `Assegai_c1` is Fury's concept reskin of Assegai, so the row it writes is the one
/// Team Selection prints and the one that reskin's own `<Unlock>` asks for. Every
/// reskin of the same team meets on that one row, on both join shapes.
#[test]
fn a_variant_race_credits_its_team_not_its_directory() {
    let hd = oag_hd::TITLE;
    let mut store = Store::default();
    assert_eq!(store.record_loyalty(hd, "Assegai_c1", 90), 90);
    assert_eq!(store.loyalty_total(hd, "Assegai"), 90);
    assert_eq!(
        store.record_loyalty(hd, "Assegai_n1", 40),
        130,
        "the same team's row, not a row per directory"
    );
    let text = toml::to_string_pretty(&store).expect("serialises");
    assert!(
        text.contains("team = \"assegai\""),
        "the key is the team's identity, not the directory it was raced out of: {text}"
    );
    assert!(
        !text.contains("assegai_c1") && !text.contains("assegai_n1"),
        "one row for the team, not one per variant directory: {text}"
    );
    // 2048's numbered level is the other join shape and resolves the same way.
    store.record_loyalty(oag_2048::TITLE, r"Feisar2048\3", 10);
    assert_eq!(store.loyalty_total(oag_2048::TITLE, "Feisar"), 10);
}

/// Every title's roster lists the ids its own race code names, each under a lower-case
/// identity, and the ids that two titles spell alike meet in one identity.
#[test]
fn every_roster_covers_its_race_ids_under_lower_case_identities() {
    let covered = |title: &oag_title::Title, ids: &[&str]| {
        for id in ids {
            assert!(
                title.teams.iter().any(|team| team.id == *id),
                "{} lacks {id}",
                title.name
            );
        }
        for team in title.teams {
            assert_eq!(team.identity, team.identity.to_ascii_lowercase());
        }
    };
    covered(oag_pulse::TITLE, &oag_pulse::race::TEAMS);
    covered(oag_pulse::TITLE, &oag_pulse::race::DLC_TEAMS);
    covered(oag_hd::TITLE, &oag_hd::race::TEAMS);
    covered(oag_2048::TITLE, &oag_2048::race::NATIVE_TEAMS);
    covered(oag_2048::TITLE, &oag_2048::race::GUEST_TEAMS);
    covered(oag_omega::TITLE, &oag_omega::race::HD_ERA_TEAMS);
    assert_eq!(
        oag_pure::TITLE.team_identity("AG_Systems"),
        oag_omega::TITLE.team_identity("ag_systems")
    );
}

/// Pulse's PSP and PS2 pressings author different campaign grids, so their
/// rows must not meet; the PSP keeps the bare name every older file holds.
#[test]
fn campaign_progress_is_filed_per_pressing() {
    use oag_disc::Platform;

    let psp = campaign_title(oag_pulse::TITLE, Platform::Psp);
    let ps2 = campaign_title(oag_pulse::TITLE, Platform::Ps2);
    assert_eq!(
        psp,
        oag_pulse::TITLE.name,
        "the first pressing is the bare name"
    );
    assert_ne!(psp, ps2);

    let mut store = Store::default();
    store.record_campaign(&ps2, "Grid0_Cell0", Some(Medal::Gold), None);
    assert!(store.campaign_medal(&ps2, "Grid0_Cell0").is_some());
    assert!(store.campaign_medal(&psp, "Grid0_Cell0").is_none());

    let (_, only) = oag_2048::TITLE.archives.data[0];
    assert_eq!(
        campaign_title(oag_2048::TITLE, only),
        oag_2048::TITLE.name,
        "a single-platform title is filed under its bare name"
    );
}

/// The browsed campaign rung is kept per title, never shared, and survives a
/// write and a parse (the restart).
#[test]
fn the_campaign_difficulty_is_kept_per_title_and_round_trips() {
    let mut store = Store::default();
    assert_eq!(store.campaign_difficulty("pulse"), None);
    store.set_campaign_difficulty("Pulse", Difficulty::Hard);
    store.set_campaign_difficulty("hd", Difficulty::Medium);
    store.set_campaign_difficulty("pulse", Difficulty::Easy);
    assert_eq!(store.campaign_difficulty("pulse"), Some(Difficulty::Easy));
    assert_eq!(store.campaign_difficulty("hd"), Some(Difficulty::Medium));
    assert_eq!(store.campaign_difficulty("pure"), None);

    let text = toml::to_string_pretty(&store).expect("serialises");
    let (parsed, notes) = parse(&text).expect("parses back");
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(parsed.campaign_difficulty("pulse"), Some(Difficulty::Easy));
    assert_eq!(parsed.campaign_difficulty("hd"), Some(Difficulty::Medium));
}

/// The campaign position is filed per campaign, an empty one writes no row,
/// and it survives a write and a parse (the restart).
#[test]
fn the_campaign_cursor_is_kept_per_campaign_and_round_trips() {
    let mut store = Store::default();
    assert_eq!(store.campaign_cursor("pulse"), CampaignCursor::default());
    store.set_campaign_cursor("Pulse", &CampaignCursor::default());
    assert_eq!(
        store.campaign_cursor.len(),
        0,
        "an empty position is no row"
    );
    let first = CampaignCursor {
        grid: Some("grid2".into()),
        slot: Some((3, 2)),
    };
    store.set_campaign_cursor("Pulse", &first);
    store.set_campaign_cursor(
        "hd",
        &CampaignCursor {
            grid: Some("grid9".into()),
            slot: None,
        },
    );
    store.set_campaign_cursor(
        "pulse",
        &CampaignCursor {
            grid: Some("grid1".into()),
            slot: Some((4, 3)),
        },
    );
    assert_eq!(
        store.campaign_cursor("pulse").grid.as_deref(),
        Some("grid1")
    );
    assert_eq!(store.campaign_cursor("pure"), CampaignCursor::default());

    let text = toml::to_string_pretty(&store).expect("serialises");
    let (parsed, notes) = parse(&text).expect("parses back");
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(parsed.campaign_cursor("pulse").slot, Some((4, 3)));
    assert_eq!(parsed.campaign_cursor("hd").grid.as_deref(), Some("grid9"));
    assert_eq!(parsed.campaign_cursor("hd").slot, None);
}

/// Saves that follow each other land in order: the newest copy is the file, however the writer
/// threads are scheduled, and a save after a join lands too.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn background_saves_land_in_order_and_none_is_lost() {
    let dir = oag_testdata::scratch::dir("records-order");
    let file = dir.join("records.toml");
    let with_cursor = |event: &str| {
        let mut store = Store::default();
        store.set_campaign_cursor(
            "wipeout pure",
            &CampaignCursor {
                grid: Some(event.to_string()),
                slot: None,
            },
        );
        store
    };
    for round in 0..40 {
        let (first, second) = (format!("first {round}"), format!("second {round}"));
        save_in_background_to(file.clone(), &with_cursor(&first));
        save_in_background_to(file.clone(), &with_cursor(&second));
        finish_background_saves();
        let kept = parse(&std::fs::read_to_string(&file).expect("the file landed"))
            .expect("parses")
            .0;
        assert_eq!(
            kept.campaign_cursor("wipeout pure").grid.as_deref(),
            Some(second.as_str()),
            "round {round}: the later save is the file"
        );
    }
    // A read right after a save sees it, whether or not the writer has run: no disk wait.
    save_in_background_to(file.clone(), &with_cursor("queued"));
    let seen = queued_for(&file).expect("the queued copy is returned");
    assert_eq!(
        seen.campaign_cursor("wipeout pure").grid.as_deref(),
        Some("queued")
    );
    finish_background_saves();
    // A save after the join is a new write, not swallowed by the earlier ones.
    save_in_background_to(file.clone(), &with_cursor("last"));
    finish_background_saves();
    let kept = parse(&std::fs::read_to_string(&file).expect("the file landed"))
        .expect("parses")
        .0;
    assert_eq!(
        kept.campaign_cursor("wipeout pure").grid.as_deref(),
        Some("last")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

const PLATINUM_ORDER: [&str; 4] = ["platinum", "gold", "silver", "bronze"];

fn earn<'a>(name: &'a str, class: Medal, points: u32) -> Option<TierEarned<'a>> {
    Some(TierEarned {
        name,
        class,
        points,
        order: &PLATINUM_ORDER,
    })
}

/// A mod campaign's own tier is kept by name beside the class it stands in for, the better of
/// two results is decided by the campaign's order, and a disc campaign's row has no new key.
#[test]
fn a_campaign_tier_is_stored_by_name_and_never_downgraded() {
    let mut store = Store::default();
    store.record_campaign_tier("m", "grid0_1_1", earn("gold", Medal::Gold, 3), None);
    store.record_campaign_tier("m", "grid0_1_1", earn("platinum", Medal::Gold, 4), None);
    store.record_campaign_tier("m", "grid0_1_1", earn("gold", Medal::Gold, 3), None);
    let row = store.campaign_medal("m", "grid0_1_1").unwrap();
    assert_eq!(row.best_tier.as_deref(), Some("platinum"));
    assert_eq!(
        row.best_medal,
        Some(Medal::Gold),
        "the class a trophy and a jingle use"
    );
    assert_eq!(row.best_points, Some(4));
    assert_eq!(row.last_tier, None, "the last race was a plain gold");
    assert_eq!(row.best_tier_name(), Some("platinum"));

    let text = toml::to_string_pretty(&store).expect("serialises");
    assert!(text.contains("best_tier = \"platinum\""), "{text}");
    let (parsed, notes) = parse(&text).expect("parses back");
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(parsed.campaign_rows(), store.campaign_rows());

    let mut disc = Store::default();
    disc.record_campaign("wipeout pulse", "grid0_2_1", Some(Medal::Gold), None);
    let text = toml::to_string_pretty(&disc).expect("serialises");
    assert!(
        !text.contains("_tier"),
        "a disc row is the file it always was: {text}"
    );
}

/// A row written before tiers had names reads as the tier its medal word names.
#[test]
fn an_old_campaign_row_reads_as_its_medal_word() {
    let text = "[[campaign]]\ntitle = \"m\"\ncell = \"grid0_1_1\"\nbest_medal = \"silver\"\nbest_points = 2\n";
    let (store, notes) = parse(text).expect("parses");
    assert!(notes.is_empty(), "{notes:?}");
    let row = store.campaign_medal("m", "grid0_1_1").unwrap();
    assert_eq!(row.best_tier, None);
    assert_eq!(row.best_tier_name(), Some("silver"));
    let mut store = store;
    store.record_campaign_tier("m", "grid0_1_1", earn("gold", Medal::Gold, 3), None);
    assert_eq!(
        store
            .campaign_medal("m", "grid0_1_1")
            .unwrap()
            .best_tier_name(),
        Some("gold"),
        "a better result replaces it"
    );
}

/// The XP total accumulates, round-trips, and a file written before it existed reads `0`.
#[test]
fn xp_accumulates_round_trips_and_an_old_file_reads_zero() {
    let (old, _) = parse("[[records]]\ntitle = \"pulse\"\n").expect("old file parses");
    assert_eq!(old.xp(), 0);

    let mut store = Store::default();
    assert_eq!(store.bank_xp(10_000), 10_000);
    assert_eq!(store.bank_xp(55), 10_055);
    store.record_loyalty(oag_pulse::TITLE, "qirex", 3);
    let text = toml::to_string_pretty(&store).expect("serialises");
    let (parsed, notes) = parse(&text).expect("parses back");
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(parsed.xp(), 10_055);
    assert_eq!(
        parsed.loyalty_total(oag_pulse::TITLE, "qirex"),
        3,
        "the tables survive the scalar"
    );

    let (clamped, _) = parse("xp = -5\n").expect("parses");
    assert_eq!(clamped.xp(), 0);
}

#[test]
fn a_run_that_named_no_circuit_files_under_the_circuit_it_raced_not_the_titles_default() {
    let tower = r"Data\art\published\environments\tower\track.vex";
    let altima = r"Data\art\published\environments\altima\track.vex";
    let raced = Key::raced("Wipeout 2048", None, tower, "time_trial", "venom");
    assert_eq!(
        raced,
        Key::new("Wipeout 2048", Some(tower), "time_trial", "venom")
    );
    assert_ne!(
        raced,
        Key::new("Wipeout 2048", Some(altima), "time_trial", "venom")
    );
}

#[test]
fn a_run_that_named_a_circuit_files_under_that_one() {
    let named = r"Data\Environments\01_Vineta_K\track.vex";
    assert_eq!(
        Key::raced(
            "Wipeout Pulse",
            Some(named),
            "zone_track.vex",
            "zone",
            "venom"
        ),
        Key::new("Wipeout Pulse", Some(named), "zone", "venom")
    );
}

fn scratch_records(name: &str) -> oag_testdata::scratch::TempDir {
    oag_testdata::scratch::dir(&format!("records-{name}")).child("records.toml")
}

fn store_with_a_gold() -> Store {
    let mut store = Store::default();
    store.record(key("16_track"), observation_with_medal(Some(Medal::Gold)));
    store
}

/// A crash while the file is being written must not cost the player their medals: the file on
/// disk stays the previous save, and loading it neither moves it aside nor starts empty.
#[test]
fn a_save_cut_short_keeps_the_medals_of_the_save_before() {
    let file = scratch_records("cut");
    let before = store_with_a_gold();
    write_to(&file, &before).expect("the first save");

    let mut after = before.clone();
    after.record(key("17_track"), observation_with_medal(Some(Medal::Silver)));
    crate::profile::cut_the_next_write_after(40);
    assert!(write_to(&file, &after).is_err(), "the cut save fails");

    let loaded = load_at(&file);
    assert_eq!(loaded.rows(), before.rows(), "the previous save is whole");
    assert!(
        !file.with_file_name("records.toml.invalid").exists(),
        "nothing was moved aside as unparsable"
    );
}

#[test]
fn a_half_written_temp_file_is_ignored_on_load_and_replaced_by_the_next_save() {
    let file = scratch_records("stray");
    let before = store_with_a_gold();
    write_to(&file, &before).expect("a save");
    let stray = file.with_file_name("records.toml.tmp");
    std::fs::write(&stray, "[[records]]\nkey = \"1").expect("a stray temp file");

    assert_eq!(load_at(&file).rows(), before.rows());

    write_to(&file, &before).expect("the next save");
    assert!(!stray.exists(), "the next save replaced the stray");
    assert_eq!(load_at(&file).rows(), before.rows());
}

#[test]
fn a_file_with_every_table_is_written_back_byte_for_byte() {
    let expected = include_str!("every_table.toml");
    let (store, notes) = parse(expected).expect("parses");
    assert!(notes.is_empty(), "{notes:?}");
    let dir = oag_testdata::scratch::dir("records-bytes");
    let file = dir.join("records.toml");
    write_to(&file, &store).expect("writes");
    let written = std::fs::read_to_string(&file).expect("the file landed");
    assert_eq!(written, expected);
}
