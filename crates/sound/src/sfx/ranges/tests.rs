use super::*;

const ROCKET_FIRE: EmitterRange = EmitterRange {
    inner: 25.0,
    outer: 300.0,
};

#[test]
fn the_level_is_full_to_the_inner_distance_and_a_straight_line_to_nothing_at_the_outer() {
    let range = Range::new(ROCKET_FIRE, 1.0);
    assert_eq!(range.level(0.0, 1.0), Some(1.0));
    assert_eq!(range.level(25.0, 1.0), Some(1.0));
    // Half way from 25 to 300, in the table's steps of one in 255.
    assert_eq!(range.level(162.5, 1.0), Some(127.0 / 255.0));
    assert_eq!(range.level(299.9, 1.0), Some(0.0));
    assert_eq!(range.level(300.0, 1.0), None, "gated, not quiet");
    assert_eq!(range.level(25.0, 0.4), Some(102.0 / 255.0));
}

/// `MineHit` is authored 800 to 800.
#[test]
fn a_range_with_no_slope_is_full_up_to_its_end() {
    let wall = Range::new(
        EmitterRange {
            inner: 800.0,
            outer: 800.0,
        },
        1.0,
    );
    assert_eq!(wall.level(799.0, 1.0), Some(1.0));
    assert_eq!(wall.level(800.0, 1.0), None);
}

#[test]
fn the_gamma_bends_the_level_after_the_distance() {
    let bent = Range::new(ROCKET_FIRE, 2.0).level(162.5, 1.0).unwrap();
    assert!((bent - (127.0f32 / 255.0).sqrt()).abs() < 1e-6);
}

const TABLE: EmitterRanges = EmitterRanges {
    config: Some(""),
    gamma: 1.0,
    craft: "ShipEngine",
    engine: "ShipEngine",
    compiled: EmitterRange {
        inner: 30.0,
        outer: 300.0,
    },
    fixed: &[],
    ship_gamma: false,
    cues: &[
        ("CANNON", CueEmitter::Craft),
        ("~ROCKETTVL", CueEmitter::Own("RocketFire")),
        ("QUAKEHIT", CueEmitter::Own("Unauthored")),
    ],
};

#[test]
fn a_cue_takes_the_row_the_file_authors_and_the_compiled_pair_without_one() {
    let xml = r#"<EmitterRadius name="ShipEngine" min="35.0" max="125.0"/>
        <EmitterRadius name="RocketFire" min="25.0" max="300.0"/>"#;
    let banks = Banks {
        ranges: Some(std::sync::Arc::new(Ranges::read(&TABLE, xml))),
        ..Banks::default()
    };
    let read = |cue| banks.range(cue).map(|range| range.distances());
    assert_eq!(read(Cue::Cannon), Some((35.0, 125.0)));
    assert_eq!(read(Cue::RocketTravel), Some((25.0, 300.0)));
    assert_eq!(read(Cue::QuakeHit), Some((30.0, 300.0)));
    assert_eq!(read(Cue::Leach), None);
    assert_eq!(banks.reach(Cue::Leach), Reach::Radius(Cue::Leach.radius()));
    assert_eq!(banks.engine_range().unwrap().distances(), (35.0, 125.0));
}
