use super::*;

/// HD's authored rule on every rung (`<AIShipKillBalancing AIShipKillEnergy="40.0"
/// AIShipKillEnergyStep="10.0"/>`).
const HD: oag_tables::handling::AiShipKill = oag_tables::handling::AiShipKill {
    energy: 40.0,
    energy_step: 10.0,
};

/// A grid of racing craft on a 140 pool (the pool the RPCS3 run poked), each at `percent`.
fn grid(percents: &[f32]) -> Vec<oag_gameplay::Ship> {
    percents
        .iter()
        .map(|&percent| {
            let mut ship = oag_gameplay::Ship {
                active: true,
                ..Default::default()
            };
            ship.handling.dimensions.shield = 140.0;
            ship.physics.shield = 140.0 * percent / 100.0;
            ship.physics.craft_state = oag_physics::CraftState::Racing;
            ship
        })
        .collect()
}

fn destroyed(ship: &oag_gameplay::Ship) -> bool {
    ship.physics.craft_state == oag_physics::CraftState::Destroyed
}

/// The live run's two sides of 56 on a 140 pool: 55 dies, 57 lives
/// (`docs/ghidra/functions/ps3-hdfury-eu/ai-kill-floor.md`, "Live").
#[test]
fn an_opponent_just_under_the_floor_is_destroyed_and_one_just_over_is_not() {
    let mut floor = KillFloor::start(HD);
    let mut ships = grid(&[55.0 / 1.4, 57.0 / 1.4]);
    let killed = apply(&mut floor, &mut ships, &[0, 1]);
    assert_eq!(killed, vec![0]);
    assert!(destroyed(&ships[0]));
    assert_eq!(ships[0].physics.shield, 0.0);
    assert!(!destroyed(&ships[1]));
}

/// Each kill lowers the floor by the step, and the next opponent is judged on the lowered
/// one: 35 % dies at 40, then 32 % lives at 30 and 29 % dies at 30.
#[test]
fn each_kill_lowers_the_floor_by_its_step() {
    let mut floor = KillFloor::start(HD);
    let mut ships = grid(&[35.0, 32.0, 29.0]);
    let killed = apply(&mut floor, &mut ships, &[0, 1, 2]);
    assert_eq!(killed, vec![0, 2]);
    assert_eq!(floor.floor, 20.0);
}

/// A slot not handed in (the player's, or one our driver flies) is never held to it, nor is
/// a craft already blowing up or out of the race.
#[test]
fn only_the_racing_slots_handed_in_are_held_to_it() {
    let mut floor = KillFloor::start(HD);
    let mut ships = grid(&[5.0, 5.0, 5.0]);
    ships[1].physics.craft_state = oag_physics::CraftState::Destroyed;
    ships[2].active = false;
    let killed = apply(&mut floor, &mut ships, &[1, 2]);
    assert!(killed.is_empty());
    assert!(!destroyed(&ships[0]));
    assert_eq!(floor.floor, 40.0);
}

/// The titles whose damage code reads `<AIShipKillBalancing>` (HD, 2048, Omega) and the two
/// whose code has no floor (Pulse, Pure).
#[test]
fn hd_2048_and_omega_have_the_floor_and_pulse_and_pure_do_not() {
    for title in [&oag_hd::TITLE, &oag_2048::TITLE, &oag_omega::TITLE] {
        assert!(title.destroyed.value.ai_kill_floor, "{}", title.name);
    }
    for title in [&oag_pulse::TITLE, &oag_pure::TITLE] {
        assert!(!title.destroyed.value.ai_kill_floor, "{}", title.name);
    }
}

/// A race whose opponents fly this project's driver holds no craft to the floor, however
/// low its shield: the rule is the original opponent's.
#[test]
fn our_driver_is_never_held_to_the_floor() {
    let mut race = crate::tests::race_with_a_grid();
    race.core.sim.ai_kill_floor = Some(KillFloor::start(HD));
    assert!(race.core.sim.original_ai.is_none());
    let slot = (0..race.core.sim.world.ship_count as usize)
        .find(|&slot| race.core.sim.world.controllers[slot] == oag_gameplay::Controller::Ai)
        .expect("the grid has an opponent");
    let ship = &mut race.core.sim.world.ships[slot];
    ship.physics.shield = ship.handling.dimensions.shield * 0.05;
    race.core.sim.apply_ai_kill_floor();
    assert_ne!(
        race.core.sim.world.ships[slot].physics.craft_state,
        oag_physics::CraftState::Destroyed
    );
    assert_eq!(race.core.sim.ai_kill_floor(), Some(40.0));
}
