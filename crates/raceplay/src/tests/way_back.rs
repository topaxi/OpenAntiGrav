//! The rescue for a road under the line, asked at two places a craft of a full field was
//! inside its corridor when the rescue was due (`docs/gameplay/ai.md`, "The race's beneath
//! rescue asks the same").

use oag_core::math::Vec3;
use oag_race::recovery::RESCUE_TICKS;

use crate::{Options, Race, ViewSetup, load_sim};

/// Whether opponent 1, on the ground at `at` by line sample `index` after it left its corridor
/// on the way there, counts as lost within three dwells.
fn is_lost(source: &std::path::Path, track: &str, index: usize, at: [f32; 3]) -> bool {
    let loaded = load_sim(&Options {
        source: source.display().to_string(),
        track: Some(track.to_string()),
        ribbon: true,
        ..Options::default()
    })
    .unwrap_or_else(|error| panic!("loading {track}: {error}"));
    let mut race = Race::start(loaded.setup, ViewSetup::headless(), loaded.modules);
    let sim = &mut race.core.sim;
    let at = Vec3::from_array(at);
    let ship = &mut sim.world.ships[1];
    ship.driver.index = u32::try_from(index).expect("a line index");
    ship.physics.craft_state = oag_physics::CraftState::Racing;
    ship.physics.time_airborne = 0.0;
    ship.physics.body.position = at;
    sim.beneath_wide[1] = true;
    assert!(
        !sim.line_of(1).outside_the_corridor(index, at),
        "{track}: the place is inside the corridor"
    );
    assert!(
        sim.beneath_the_line(1),
        "{track}: the place is under the line"
    );
    (0..3 * RESCUE_TICKS).any(|_| sim.beneath_too_long(1))
}

/// The road under Outpost 7 reversed ends at a wall, so a craft there is lost though it is
/// inside its corridor.
#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn a_craft_under_outpost_7_on_the_road_that_ends_at_a_wall_is_lost() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
        return;
    };
    let mut archives = oag_pulse::open(&image.display().to_string()).expect("mounting the disc");
    let blob = archives
        .read_name(oag_pulse::names::GAME_PLUGIN_DEFINITION)
        .expect("the game plugin definition");
    let definition = oag_tables::fexml::expand(&blob).expect("expanding it");
    let track = crate::catalogue::tracks(&definition)
        .into_iter()
        .find(|t| t.id == "23_Track")
        .expect("23_Track is on the disc")
        .entry_name();
    assert!(is_lost(&image, &track, 670, [-872.0, -6.0, 350.0]));
}

/// The road under `arena`'s deck climbs back to the line, so a craft there is racing.
#[test]
#[ignore = "needs the extracted games under data/extracted/"]
fn a_craft_under_arenas_deck_on_the_road_that_climbs_back_is_not_lost() {
    for (source, track) in [
        (
            "data/extracted/vita/PCSF00007",
            r"Data\art\published\environments\arena\track.vex",
        ),
        (
            "data/extracted/ps4",
            r"Data\environments2048\arena\track.vex",
        ),
    ] {
        let Some(source) = oag_testdata::exact(source) else {
            continue;
        };
        assert!(!is_lost(&source, track, 4675, [1230.0, 42.0, -3561.0]));
    }
}
