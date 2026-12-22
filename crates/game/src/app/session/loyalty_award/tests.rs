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
    for slug in ["wipeout-pure", "wipeout-2048", "wipeout-omega"] {
        let title = oag_source::title::by_slug(slug).expect("known");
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
    for slug in ["wipeout-pulse", "wipeout-hd"] {
        let title = oag_source::title::by_slug(slug).expect("known");
        assert_eq!(
            bank(&mut records, title, Some("Feisar"), false, race(1)),
            None,
            "{slug}"
        );
    }
    let title = oag_source::title::by_slug("wipeout-2048").expect("known");
    assert_eq!(
        bank(&mut records, title, Some("Feisar"), true, race(1)),
        None
    );
    assert_eq!(bank(&mut records, title, None, false, race(1)), None);
    assert_eq!(records.loyalty_total(title, "Feisar"), 0);
}
