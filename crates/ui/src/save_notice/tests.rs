use std::collections::HashMap;

use super::*;
use crate::strings::project_table;

const SECOND: u32 = 60;

/// Ticks `notice` for `ticks` with a writer that is still running, then returns what was on
/// screen at each.
fn run(notice: &mut SaveNotice, ticks: u32, pending: Sources) -> Vec<Option<Line>> {
    (0..ticks)
        .map(|_| notice.tick(pending, Sources::NONE))
        .collect()
}

fn records() -> Sources {
    Sources::NONE.with(Source::Records)
}

#[test]
fn a_write_of_under_half_a_second_shows_nothing() {
    let mut notice = SaveNotice::default();
    let while_writing = run(&mut notice, 4 * SECOND / 10, records());
    let after = run(&mut notice, 3 * SECOND, Sources::NONE);
    assert!(while_writing.iter().chain(&after).all(Option::is_none));
}

#[test]
fn a_write_of_over_half_a_second_raises_the_line_and_holds_it() {
    let mut notice = SaveNotice::default();
    let while_writing = run(&mut notice, 6 * SECOND / 10, records());
    assert_eq!(while_writing[RAISE_AFTER as usize - 2], None);
    assert_eq!(
        while_writing[RAISE_AFTER as usize - 1],
        Some(Line::Saving(Source::Records))
    );
    let after = run(&mut notice, 4 * SECOND, Sources::NONE);
    let saving = after
        .iter()
        .take_while(|line| **line == Some(Line::Saving(Source::Records)))
        .count() as u32;
    let shown = 6 * SECOND / 10 - RAISE_AFTER + 1;
    assert_eq!(
        shown + saving,
        MIN_SHOWN,
        "the saving line holds its minimum"
    );
    let saved = after[saving as usize..]
        .iter()
        .take_while(|line| **line == Some(Line::Saved(Source::Records)))
        .count() as u32;
    assert_eq!(saved, SAVED_FOR);
    assert!(
        after[(saving + saved) as usize..]
            .iter()
            .all(Option::is_none)
    );
}

#[test]
fn a_failure_shows_at_once_and_a_retry_that_succeeds_ends_quietly() {
    let mut notice = SaveNotice::default();
    let settings = Sources::NONE.with(Source::Settings);
    notice.tick(settings, Sources::NONE);
    assert_eq!(
        notice.tick(Sources::NONE, settings),
        Some(Line::Failed(Source::Settings))
    );
    // Retried: the failure is answered, the writer runs briefly and succeeds.
    let retry = run(&mut notice, 3, settings);
    let after = run(&mut notice, 2 * SECOND, Sources::NONE);
    assert!(retry.iter().chain(&after).all(Option::is_none));
}

#[test]
fn only_the_four_full_saves_raise_the_line_but_all_report_failures() {
    for source in Source::ALL {
        let mut notice = SaveNotice::default();
        let lines = run(&mut notice, 2 * SECOND, Sources::NONE.with(source));
        assert_eq!(
            lines.iter().any(Option::is_some),
            source.shows_progress(),
            "{source:?}"
        );
        assert_eq!(
            notice.tick(Sources::NONE, Sources::NONE.with(source)),
            Some(Line::Failed(source))
        );
    }
}

#[test]
fn a_not_used_disc_string_falls_back_to_the_next_id_then_the_engines_word() {
    let mut table = project_table(None);
    let disc = SaveWords {
        saving: &["FIRST", "SECOND"],
        ..SaveWords::NONE
    };
    let line = Line::Saving(Source::Records);
    assert_eq!(text(line, &disc, &table), "SAVING");
    table.merge(HashMap::from([
        ("FIRST".to_string(), "Not Used".to_string()),
        ("SECOND".to_string(), "Saving Profile".to_string()),
    ]));
    assert_eq!(text(line, &disc, &table), "Saving Profile");
}

#[test]
fn a_failed_save_is_asked_about_in_the_discs_words_where_it_has_them() {
    let mut table = project_table(None);
    let disc = SaveWords {
        retry_profile: &["ASK"],
        ..SaveWords::NONE
    };
    assert_eq!(
        question(Source::Records, &disc, &table),
        "SAVE FAILED. TRY AGAIN?"
    );
    assert_eq!(
        answers(&table),
        ("TRY AGAIN".to_string(), "CONTINUE".to_string())
    );
    table.merge(HashMap::from([
        ("ASK".to_string(), "Save the profile again?".to_string()),
        ("FE_YES".to_string(), "YES".to_string()),
        ("FE_NO".to_string(), "NO".to_string()),
    ]));
    assert_eq!(
        question(Source::Records, &disc, &table),
        "Save the profile again?"
    );
    assert_eq!(answers(&table), ("YES".to_string(), "NO".to_string()));
}

#[test]
fn the_corner_line_steps_above_a_hint_that_reaches_it() {
    let grid = (480.0, 272.0);
    let text = "SAVING PROFILE";
    let [x, _, width, height] = bounds(text, grid, Place::Corner { bottom: grid.1 });
    assert_eq!(x + width, grid.0, "flush with the right edge");
    let beside = [0.0, 255.0, x - 1.0, 12.0];
    assert_eq!(corner_above(text, grid, &[beside]), grid.1);
    let reaching = [x - 10.0, 255.0, 30.0, 12.0];
    assert_eq!(corner_above(text, grid, &[beside, reaching]), 255.0);
    let and_one_above = [x, 250.0 - height, 30.0, height];
    assert_eq!(
        corner_above(text, grid, &[reaching, and_one_above]),
        and_one_above[1]
    );
}
