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

/// `Tuning::awareness_range` is what `field_for` admits a rival by: one 300 units round
/// the track ahead is out of the default field and in a widened one, so a widened
/// `weapon_range` can reach it in a race.
#[test]
fn a_widened_awareness_range_puts_a_rival_at_three_hundred_in_the_field() {
    const RIVAL: usize = 2;
    let field_with = |awareness: Option<f32>| {
        let mut race = race_with_a_grid();
        let length = race.core.sim.course.as_deref().expect("a ring").length();
        for slot in 0..oag_gameplay::MAX_SHIPS {
            race.core.sim.world.ships[slot].active = slot == SLOT || slot == RIVAL;
        }
        let mine = &mut race.core.sim.world.ships[SLOT].standing;
        mine.lap = 2;
        mine.progress = Some(0.0);
        let theirs = &mut race.core.sim.world.ships[RIVAL].standing;
        theirs.lap = 2 + (300.0 / length) as u32;
        theirs.progress = Some(300.0 % length);
        if let Some(range) = awareness {
            let mut tuning = race.core.sim.ai_tuning();
            tuning.awareness_range = range;
            race.core.sim.set_ai_tuning(tuning);
        }
        race.core.sim.field_for(SLOT, &race.core.places())
    };
    assert_eq!(field_with(None).ahead, None, "seen past the default 120");
    let ahead = field_with(Some(400.0))
        .ahead
        .expect("a rival 300 ahead is outside a widened awareness range");
    assert_eq!(usize::from(ahead.slot), RIVAL);
    assert!((ahead.gap - 300.0).abs() < 1e-3, "gap {}", ahead.gap);
}

/// An opponent holding a Turbo its gates refuse (here: lifting, so not on a straight),
/// asked `calls` times what to do with it.
fn turbo_held_for(calls: u32, fires_after: Option<u32>) -> Race {
    let mut race = race_with_a_grid();
    race.core.sim.weapons = Some(Arc::new(one_turbo_table()));
    race.core.sim.set_held_weapon_fires_after(fires_after);
    race.core.sim.world.ships[SLOT].pickup.weapon = Some(Weapon::Turbo);
    // The fixture hull has no pool to absorb into; give it one.
    race.core.sim.world.ships[SLOT].handling.dimensions.shield = 100.0;
    race.core.sim.world.ships[SLOT].physics.shield = 10.0;
    let lifting = oag_physics::ShipControls {
        thrust: 0.0,
        ..oag_physics::ShipControls::default()
    };
    for _ in 0..calls {
        race.spend_opponent_pickup(SLOT, &lifting, &oag_ai::Field::EMPTY);
    }
    race
}

/// A Turbo is not forced past its gates when the timer runs out, since a boost into a
/// corner is a craft in the wall; it is absorbed, which frees the slot for another pad.
#[test]
fn a_turbo_held_past_the_timer_is_absorbed_not_forced() {
    const AFTER: u32 = 5;
    let early = turbo_held_for(AFTER - 1, Some(AFTER));
    assert_eq!(
        early.core.sim.world.ships[SLOT].pickup.weapon,
        Some(Weapon::Turbo)
    );
    let due = turbo_held_for(AFTER, Some(AFTER));
    let ship = &due.core.sim.world.ships[SLOT];
    assert_eq!(
        ship.pickup.weapon, None,
        "a Turbo held past the timer was kept"
    );
    assert!(
        ship.physics.shield > 10.0,
        "the Turbo was spent but not absorbed"
    );
    assert!(
        ship.physics.turbo_timer <= 0.0,
        "the Turbo was forced past its gates"
    );

    let off = turbo_held_for(AFTER * 20, None);
    assert_eq!(
        off.core.sim.world.ships[SLOT].pickup.weapon,
        Some(Weapon::Turbo)
    );
}
