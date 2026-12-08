//! `RaceSim::set_held_weapon_fires_after`: an opponent holding a forward weapon fires it
//! once it has held it long enough, whatever its aim gates say, under `FireLaw::Ours`.

use super::*;
use oag_gameplay::PlayerInputs;
use oag_gameplay::cue::Cue;
use oag_tables::weapons::Weapon;

const SLOT: usize = 1;

fn rockets_of(race: &Race, owner: u8) -> usize {
    race.core
        .sim
        .world
        .projectiles
        .slots
        .iter()
        .filter(|p| p.kind == Some(Weapon::Rocket) && p.owner == owner)
        .count()
}

/// An opponent holding a Rocket with nobody to shoot at, asked `calls` times what to do
/// with it. The field is empty, so the aim gates provably decline every time.
fn rocket_held_for(calls: u32, fires_after: Option<u32>) -> Race {
    let mut race = race_with_a_grid();
    race.core.sim.weapons = Some(Arc::new(one_rocket_table()));
    race.core.sim.set_held_weapon_fires_after(fires_after);
    assert_eq!(race.core.sim.fire_law(), crate::FireLaw::Ours);
    race.core.sim.world.ships[SLOT].pickup.weapon = Some(Weapon::Rocket);
    for _ in 0..calls {
        race.spend_opponent_pickup(
            SLOT,
            &oag_physics::ShipControls::default(),
            &oag_ai::Field::EMPTY,
        );
    }
    race
}

#[test]
fn a_rocket_held_past_the_timer_is_fired_with_nobody_to_aim_at() {
    const AFTER: u32 = 5;
    let early = rocket_held_for(AFTER - 1, Some(AFTER));
    assert_eq!(
        early.core.sim.world.ships[SLOT].pickup.weapon,
        Some(Weapon::Rocket),
        "fired before the timer ran out"
    );
    assert_eq!(rockets_of(&early, SLOT as u8), 0);

    let due = rocket_held_for(AFTER, Some(AFTER));
    assert_eq!(
        due.core.sim.world.ships[SLOT].pickup.weapon, None,
        "a Rocket held past the timer was not spent"
    );
    assert!(
        rockets_of(&due, SLOT as u8) > 0,
        "the Rocket was spent without anything leaving the rails"
    );

    // And with the switch off the same craft holds on: the declined shot is kept.
    let off = rocket_held_for(AFTER * 20, None);
    assert_eq!(
        off.core.sim.world.ships[SLOT].pickup.weapon,
        Some(Weapon::Rocket)
    );
    assert_eq!(rockets_of(&off, SLOT as u8), 0);
}

/// Cannon cues `slot` raised over `ticks` ticks.
fn cannon_rounds_over(race: &mut Race, ticks: usize) -> usize {
    let mut seen = 0;
    for _ in 0..ticks {
        race.tick(&PlayerInputs::none());
        seen += race
            .core
            .sim
            .drain_cues()
            .iter()
            .filter(|e| e.cue == Cue::Cannon && usize::from(e.slot) == SLOT)
            .count();
    }
    seen
}

/// An opponent holding a Cannon after the countdown, ahead of the whole grid so nobody is
/// in front of it to aim at.
fn cannon_ahead_of_the_grid(fires_after: Option<u32>) -> Race {
    let mut race = race_with_a_grid();
    race.core.sim.weapons = Some(Arc::new(one_cannon_table()));
    race.core.sim.set_held_weapon_fires_after(fires_after);
    for _ in 0..oag_race::COUNTDOWN_TICKS {
        race.tick(&PlayerInputs::none());
    }
    race.core.sim.drain_cues();
    race.core.sim.world.ships[SLOT].pickup.weapon = Some(Weapon::Cannon);
    race
}

#[test]
fn a_cannon_held_past_the_timer_empties_its_magazine() {
    // `one_cannon_table`: five rounds at ten a second, so 30 rounds' worth of ticks
    // plus the timer is room to spare.
    const AFTER: u32 = 10;
    let mut off = cannon_ahead_of_the_grid(None);
    assert_eq!(
        cannon_rounds_over(&mut off, 120),
        0,
        "the fixture has somebody to aim at, so it proves nothing about the timer"
    );
    assert_eq!(
        off.core.sim.world.ships[SLOT].pickup.weapon,
        Some(Weapon::Cannon)
    );

    let mut on = cannon_ahead_of_the_grid(Some(AFTER));
    assert_eq!(
        cannon_rounds_over(&mut on, 120),
        5,
        "not the whole magazine"
    );
    assert_eq!(
        on.core.sim.world.ships[SLOT].pickup.weapon, None,
        "the emptied Cannon stayed in the slot"
    );
}
