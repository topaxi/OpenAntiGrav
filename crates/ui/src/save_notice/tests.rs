use std::collections::HashMap;

use oag_title::save_icon::{Pulse, Spot};

use super::*;
use crate::strings::project_table;

const SECOND: u32 = 60;

/// Ticks `notice` for `ticks` with a writer that is still running, then returns what was on
/// screen at each.
fn run(notice: &mut SaveNotice, ticks: u32, pending: Sources) -> Vec<Option<Notice>> {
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
fn a_write_of_over_half_a_second_raises_the_icon_for_at_least_a_second_and_no_saved_sign() {
    let mut notice = SaveNotice::default();
    let while_writing = run(&mut notice, 6 * SECOND / 10, records());
    assert_eq!(while_writing[RAISE_AFTER as usize - 2], None);
    assert_eq!(
        while_writing[RAISE_AFTER as usize - 1],
        Some(Notice::Saving {
            source: Source::Records,
            ticks: 0
        })
    );
    let after = run(&mut notice, 4 * SECOND, Sources::NONE);
    let held = after
        .iter()
        .take_while(|notice| matches!(notice, Some(Notice::Saving { .. })))
        .count() as u32;
    let shown = 6 * SECOND / 10 - RAISE_AFTER + 1;
    assert_eq!(shown + held, MIN_SHOWN, "the icon holds its minimum");
    assert!(after[held as usize..].iter().all(Option::is_none));
}

#[test]
fn a_write_that_outlasts_the_minimum_keeps_the_icon_up_until_it_ends() {
    let mut notice = SaveNotice::default();
    let while_writing = run(&mut notice, 4 * SECOND, records());
    assert!(
        while_writing[RAISE_AFTER as usize - 1..]
            .iter()
            .all(|notice| matches!(notice, Some(Notice::Saving { .. })))
    );
    assert_eq!(notice.tick(Sources::NONE, Sources::NONE), None);
}

#[test]
fn the_icon_pulses_as_2048s_and_the_psps_do() {
    let vita = |ticks| Pulse::VITA.alpha(ticks);
    assert_eq!(vita(0), 1.0);
    assert_eq!(vita(2), 250.0 / 255.0);
    assert_eq!(vita(96), 16.0 / 255.0, "the bottom of the swing");
    assert_eq!(vita(192), 1.0, "3.2 s a cycle");
    assert_eq!(vita(48), vita(144), "it comes back the way it went");
    let psp = |ticks| Pulse::PSP.alpha(ticks);
    assert_eq!(psp(2), 235.0 / 255.0);
    assert_eq!(psp(24), 15.0 / 255.0, "the bottom of the swing");
    assert_eq!(psp(48), 1.0, "0.8 s a cycle");
}

#[test]
fn the_icon_stands_where_2048_puts_it_in_the_picture_of_any_window() {
    let [x, y, wide, high] = icon_rect((960.0, 544.0), 1.0, Spot::CORNER);
    assert_eq!([x, y, wide, high], [800.0, 8.0, 64.0, 64.0]);
    // A 4:3 window holds the picture in a band across its middle.
    let [x, y, _, high] = icon_rect((960.0, 720.0), 1.0, Spot::CORNER);
    assert_eq!([x, y, high], [800.0, 96.0, 64.0]);
    // A wider one holds it between bars at the sides.
    let [x, y, _, high] = icon_rect((1360.0, 544.0), 1.0, Spot::CORNER);
    assert_eq!([x, y, high], [1000.0, 8.0, 64.0]);
    let [_, _, wide, high] = icon_rect((960.0, 544.0), 2.0, Spot::CORNER);
    assert_eq!(wide, 2.0 * high, "a wide picture keeps its shape");
    let [_, y, _, _] = icon_rect((960.0, 544.0), 1.0, Spot::under(72));
    assert_eq!(y, 72.0, "under what a HUD keeps in the corner");
}

#[test]
fn a_failure_shows_at_once_and_a_retry_that_succeeds_ends_quietly() {
    let mut notice = SaveNotice::default();
    let settings = Sources::NONE.with(Source::Settings);
    notice.tick(settings, Sources::NONE);
    assert_eq!(
        notice.tick(Sources::NONE, settings),
        Some(Notice::Failed(Source::Settings))
    );
    // Retried: the failure is answered, the writer runs briefly and succeeds.
    let retry = run(&mut notice, 3, settings);
    let after = run(&mut notice, 2 * SECOND, Sources::NONE);
    assert!(retry.iter().chain(&after).all(Option::is_none));
}

#[test]
fn only_the_four_full_saves_raise_the_icon_but_all_report_failures() {
    for source in Source::ALL {
        let mut notice = SaveNotice::default();
        let notices = run(&mut notice, 2 * SECOND, Sources::NONE.with(source));
        assert_eq!(
            notices.iter().any(Option::is_some),
            source.shows_progress(),
            "{source:?}"
        );
        assert_eq!(
            notice.tick(Sources::NONE, Sources::NONE.with(source)),
            Some(Notice::Failed(source))
        );
    }
}

#[test]
fn a_failed_save_reads_save_failed_and_nothing_more() {
    assert_eq!(failed_text(&project_table(None)), "SAVE FAILED");
}

#[test]
fn a_not_used_disc_string_falls_back_to_the_next_id_then_the_engines_word() {
    let mut table = project_table(None);
    let disc = SaveWords {
        retry_profile: &["FIRST", "SECOND"],
        ..SaveWords::NONE
    };
    assert_eq!(
        question(Source::Records, &disc, &table),
        "SAVE FAILED. TRY AGAIN?"
    );
    table.merge(HashMap::from([
        ("FIRST".to_string(), "Not Used".to_string()),
        ("SECOND".to_string(), "Save the profile again?".to_string()),
    ]));
    assert_eq!(
        question(Source::Records, &disc, &table),
        "Save the profile again?"
    );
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
    let text = "SAVE FAILED";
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

#[test]
fn a_prompt_replaced_by_another_is_asked_again() {
    let failed = records();
    let mut asking = Asking::default();
    assert_eq!(asking.ask(failed, None, true), Some(Source::Records));
    assert_eq!(asking.ask(failed, Some(Source::Records), false), None);
    // Another prompt takes its place, and stays for a while.
    assert_eq!(asking.ask(failed, None, false), None);
    assert_eq!(asking.ask(failed, None, false), None);
    assert_eq!(asking.ask(failed, None, true), Some(Source::Records));
}
