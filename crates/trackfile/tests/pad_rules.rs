//! The `[pads.<mode>]` table: what survives a write and a read, and which rule a race takes.

use oag_race::Mode;
use oag_trackfile::fixture::oval;
use oag_trackfile::{PadRule, PadRules, from_parts, to_parts};

fn rules(list: &[(&str, Option<u8>, Option<bool>)]) -> PadRules {
    PadRules(
        list.iter()
            .map(|&(name, weapon_sets, speed)| (name.to_string(), PadRule { weapon_sets, speed }))
            .collect(),
    )
}

#[test]
fn the_table_round_trips_and_a_file_without_one_writes_none() {
    let mut track = oval();
    let plain = to_parts(&track, "t.glb").expect("writable");
    assert!(!plain.manifest.contains("[pads"));
    track.pads = rules(&[
        ("eliminator", Some(12), Some(false)),
        ("single_race", Some(3), None),
        ("zone", None, Some(false)),
    ]);
    let parts = to_parts(&track, "t.glb").expect("writable");
    let back = from_parts(&parts.manifest, &parts.glb).expect("reads");
    assert_eq!(back.track.pads, track.pads);
    assert!(back.unread.is_empty(), "{:?}", back.unread);
}

#[test]
fn the_writer_refuses_what_the_reader_would() {
    for bad in [
        rules(&[("elimination", None, Some(false))]),
        rules(&[("eliminator", Some(16), None)]),
    ] {
        let mut track = oval();
        track.pads = bad;
        assert!(to_parts(&track, "t.glb").is_err());
    }
}

#[test]
fn a_key_of_a_later_revision_is_named_as_unread() {
    let parts = to_parts(&oval(), "t.glb").expect("writable");
    let text = format!("{}\n[pads.zone]\nboost = 2\n", parts.manifest);
    let back = from_parts(&text, &parts.glb).expect("reads");
    assert_eq!(back.unread, ["manifest key pads.zone.boost"]);
}

#[test]
fn a_tournament_leg_takes_single_races_rule_when_it_has_none_of_its_own() {
    let shared = rules(&[("single_race", Some(1), None)]);
    assert_eq!(
        shared.for_mode(Mode::Tournament),
        shared.for_mode(Mode::SingleRace)
    );
    assert_eq!(shared.for_mode(Mode::Eliminator), None);
    let own = rules(&[
        ("single_race", Some(1), None),
        ("tournament", Some(2), None),
    ]);
    assert_eq!(own.for_mode(Mode::Tournament).unwrap().weapon_sets, Some(2));
}
