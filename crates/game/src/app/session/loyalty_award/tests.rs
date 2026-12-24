use oag_race::Mode;

use super::bank;
use crate::app::race_stage::hd_loyalty::HdRace;
use crate::records::Store;

fn race(kills: u32) -> HdRace {
    HdRace {
        mode: Mode::Eliminator,
        laps: 3,
        kills,
        zones: 0,
        difficulty: None,
    }
}

/// The titles whose end screens bank nothing are paid by their own law, by the numbers given.
#[test]
fn a_title_whose_screens_bank_nothing_is_paid_here() {
    for title in [oag_pure::TITLE, oag_2048::TITLE, oag_omega::TITLE] {
        let slug = title.name;
        let mut records = Store::default();
        let quiet = bank(&mut records, title, Some("Feisar"), false, race(0)).expect(slug);
        let mut records = Store::default();
        let fought = bank(&mut records, title, Some("Feisar"), false, race(4)).expect(slug);
        assert!(fought > quiet, "{slug}: {fought} against {quiet}");
        assert_eq!(records.loyalty_total(title, "Feisar"), fought, "{slug}");
    }
}

/// Pulse and HD bank on their end screens, so paying here would pay twice; a wreck and a race
/// with no team pay nothing.
#[test]
fn nothing_is_paid_where_the_screens_bank_or_nothing_was_earned() {
    let mut records = Store::default();
    for title in [oag_pulse::TITLE, oag_hd::TITLE] {
        let slug = title.name;
        assert_eq!(
            bank(&mut records, title, Some("Feisar"), false, race(1)),
            None,
            "{slug}"
        );
    }
    let title = oag_2048::TITLE;
    assert_eq!(
        bank(&mut records, title, Some("Feisar"), true, race(1)),
        None
    );
    assert_eq!(bank(&mut records, title, None, false, race(1)), None);
    assert_eq!(records.loyalty_total(title, "Feisar"), 0);
}

/// The finished-race paths read this machine's own craft through [`crate::endrace::own::OwnRun`]
/// and [`oag_raceplay::scoreboard::Board::row_of`]. A first-person read put back is a joiner's
/// numbers taken from the host.
#[test]
fn no_end_path_reads_the_first_persons_craft() {
    for (path, source) in [
        ("endrace.rs", include_str!("../endrace.rs")),
        ("endrace/pure.rs", include_str!("../endrace/pure.rs")),
        ("frame.rs", include_str!("../frame.rs")),
        ("race_stage.rs", include_str!("../../race_stage.rs")),
        (
            "auto_replay.rs",
            include_str!("../../race_stage/auto_replay.rs"),
        ),
    ] {
        // The auto replay's own test module builds rows with `player: true`.
        let source = source.split("#[cfg(test)]").next().unwrap_or(source);
        for read in ["ships[0]", "primary_race()", "board.player()"] {
            assert!(!source.contains(read), "{path} reads {read}");
        }
    }
}

/// A variant or an edition id lands on the team's one row: a 2048 craft, and the HD craft a
/// cross-play 2048 player flies.
#[test]
fn a_variant_id_is_paid_to_its_team() {
    let title = oag_2048::TITLE;
    for (flown, team) in [("Feisar2048", "Feisar"), ("Qirex_c1", "Qirex")] {
        let mut records = Store::default();
        let award = bank(&mut records, title, Some(flown), false, race(0)).expect(flown);
        assert_eq!(records.loyalty_total(title, team), award, "{flown}");
    }
}

/// Omega banks at the finish and its results screen reads the total: a screen that banked
/// again paid every Omega HD race twice. HD's screen is where HD banks.
#[test]
fn an_hd_lineage_screen_banks_only_where_the_title_banks_there() {
    for (title, after_screen) in [(oag_omega::TITLE, 0), (oag_hd::TITLE, 90)] {
        let mut records = Store::default();
        assert_eq!(
            super::screen_total(&mut records, title, "Feisar", 90),
            after_screen,
            "{}",
            title.name
        );
        assert_eq!(records.loyalty_total(title, "Feisar"), after_screen);
    }
}
