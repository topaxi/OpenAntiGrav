//! The HUD's `place / total` counts the craft still in the race: a wrecked opponent drops
//! out of the total and of the ranking, as Pulse's `Race_CountLiveCrafts` does
//! (`DestroyedCraft::place_among_live`).

use super::*;
use oag_gameplay::PlayerInputs;
use oag_physics::CraftState;

/// The player's `(place, total)` after `down` slots are wrecked, with the title's
/// `place_among_live` set to `among_live`.
fn readout(among_live: bool, down: &[usize]) -> (u32, u32) {
    let mut setup = setup(hulled_handling());
    setup.mode = Mode::SingleRace;
    setup.start_position = Some(oag_vex::track::StartPosition {
        position: [0.0, 0.0, 0.0],
        left: [0.0, 0.0, -1.0],
        up: [0.0, 1.0, 0.0],
        forward: [1.0, 0.0, 0.0],
    });
    let mut race = Race::start(
        setup,
        crate::tests::fixture_view(),
        crate::extensions::Prepared::default(),
    );
    race.core.sim.destroyed.place_among_live = among_live;
    for &slot in down {
        race.core.sim.world.ships[slot].physics.craft_state = CraftState::Eliminated;
    }
    race.tick(&PlayerInputs::none());
    let readout = race.readout();
    (readout.place, readout.ships)
}

#[test]
fn a_wrecked_opponent_leaves_the_total() {
    let (_, whole) = readout(true, &[]);
    assert!(whole >= 3, "the fixture grids {whole} craft");
    let (_, after_one) = readout(true, &[1]);
    let (_, after_two) = readout(true, &[1, 2]);
    assert_eq!(after_one, whole - 1);
    assert_eq!(after_two, whole - 2);
}

#[test]
fn a_title_without_the_law_keeps_the_whole_grid() {
    let (_, whole) = readout(false, &[]);
    assert_eq!(readout(false, &[1, 2]).1, whole);
}

#[test]
fn the_place_is_ranked_among_the_live() {
    let (place, total) = readout(true, &[1]);
    assert!(place >= 1 && place <= total, "{place} / {total}");
}

#[test]
fn pulse_and_pure_count_the_live_field_and_hd_does_not() {
    use oag_title::destroyed::DestroyedCraft;
    const {
        assert!(DestroyedCraft::PULSE.place_among_live);
        assert!(DestroyedCraft::PURE.place_among_live);
        assert!(!DestroyedCraft::HD.place_among_live);
    }
}
