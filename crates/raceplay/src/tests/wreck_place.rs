//! The HUD's `place / total` counts the craft still in the race: a wrecked opponent drops
//! out of the total and of the ranking, whichever title's craft are racing, as Pulse's and
//! HD's `Race_CountLiveCrafts` do.

use super::*;
use oag_gameplay::PlayerInputs;
use oag_physics::CraftState;
use oag_title::destroyed::DestroyedCraft;

/// The player's `(place, total)` after `down` slots are wrecked, under `destroyed`'s sequence.
fn readout_under(destroyed: DestroyedCraft, down: &[usize]) -> (u32, u32) {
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
    race.core.sim.destroyed = destroyed;
    for &slot in down {
        race.core.sim.world.ships[slot].physics.craft_state = CraftState::Eliminated;
    }
    race.tick(&PlayerInputs::none());
    let readout = race.readout();
    (readout.place, readout.ships)
}

/// Every sequence a title ships, by name.
const SEQUENCES: [(&str, DestroyedCraft); 3] = [
    ("pulse", DestroyedCraft::PULSE),
    ("pure", DestroyedCraft::PURE),
    ("hd", DestroyedCraft::HD),
];

#[test]
fn a_wrecked_opponent_leaves_the_total_on_every_title() {
    for (name, destroyed) in SEQUENCES {
        let (_, whole) = readout_under(destroyed, &[]);
        assert!(whole >= 3, "{name}: the fixture grids {whole} craft");
        let (_, after_one) = readout_under(destroyed, &[1]);
        let (_, after_two) = readout_under(destroyed, &[1, 2]);
        assert_eq!(after_one, whole - 1, "{name}");
        assert_eq!(after_two, whole - 2, "{name}");
    }
}

#[test]
fn the_place_is_ranked_among_the_live() {
    for (name, destroyed) in SEQUENCES {
        let (place, total) = readout_under(destroyed, &[1]);
        assert!(place >= 1 && place <= total, "{name}: {place} / {total}");
    }
}
