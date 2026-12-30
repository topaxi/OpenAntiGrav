//! The road the Quake's wave lifts is built only where a weapon can be fired.

use n3ds_drive::field::{Choice, Field};

/// Red if `Field::load` builds the road without asking whether weapons are on.
#[test]
#[ignore = "needs the Pulse PSP disc image"]
fn a_race_without_weapons_holds_no_road_to_lift() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let source = image.to_str().expect("a path");
    let ripples = |weapons| {
        let choice = Choice {
            mode: oag_race::Mode::SingleRace,
            weapons,
            ..Choice::default()
        };
        Field::load(source, &choice).expect("loads").road.ripples()
    };
    assert!(ripples(true), "a race with weapons lifts the road");
    assert!(!ripples(false), "one without them holds none of it");
}
