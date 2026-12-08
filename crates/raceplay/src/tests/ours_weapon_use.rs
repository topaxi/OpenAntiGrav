//! `FireLaw::Ours` spends what it holds: a weapon its gates keep declining is absorbed
//! just before an armed pad (`RaceSim::absorbs_stale`), and a Shield goes up against a
//! threat rather than straight into the pool (`RaceSim::threat_to`).

use super::*;
use oag_tables::weapons::Weapon;
use weapons::one_shield_table;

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

/// The grid fixture with `weapon` in [`SLOT`]'s hands, held `held` ticks already, and
/// an armed weapon pad a few line samples ahead of it when `pad` is set.
fn holding(table: oag_tables::weapons::WeaponStats, weapon: Weapon, held: u32, pad: bool) -> Race {
    let mut race = race_with_a_grid();
    race.core.sim.weapons = Some(Arc::new(table));
    assert_eq!(race.core.sim.fire_law(), crate::FireLaw::Ours);
    let len = race.core.sim.racing_line.len() as u32;
    assert!(len > 8, "the fixture has a line to put a pad on");
    if pad {
        let here = race.core.sim.world.ships[SLOT].driver.index % len;
        race.core.sim.weapon_pad_line = Arc::from(vec![Some(((here + 4) % len, 0.0))]);
        race.core.sim.weapon_pad_refresh_left = vec![0.0];
        assert!(
            race.core
                .sim
                .armed_pad_ahead(SLOT, race.core.sim.ai_tuning.stale_absorb_reach)
                .is_some(),
            "the pad is not in reach, so the fixture proves nothing"
        );
    }
    let ship = &mut race.core.sim.world.ships[SLOT];
    ship.pickup.weapon = Some(weapon);
    ship.weapon_ai.held_ticks = held;
    race
}

/// One decision with nobody on the road, so every aim gate declines.
fn decide(race: &mut Race) {
    race.spend_opponent_pickup(
        SLOT,
        &oag_physics::ShipControls::default(),
        &oag_ai::Field::EMPTY,
    );
}

#[test]
fn a_rocket_its_gates_keep_declining_is_absorbed_before_an_armed_pad() {
    // `opponent_decides` counts this decision's tick before the rule reads the clock.
    let stale = race_with_a_grid().core.sim.ai_tuning.stale_absorb_ticks - 1;

    let mut due = holding(one_rocket_table(), Weapon::Rocket, stale, true);
    decide(&mut due);
    assert_eq!(
        due.core.sim.world.ships[SLOT].pickup.weapon, None,
        "a stale Rocket was carried over the pad"
    );
    assert_eq!(rockets_of(&due, SLOT as u8), 0, "absorbed, not fired");

    let mut early = holding(one_rocket_table(), Weapon::Rocket, stale - 1, true);
    decide(&mut early);
    assert_eq!(
        early.core.sim.world.ships[SLOT].pickup.weapon,
        Some(Weapon::Rocket),
        "absorbed before it went stale"
    );

    let mut no_pad = holding(one_rocket_table(), Weapon::Rocket, stale, false);
    decide(&mut no_pad);
    assert_eq!(
        no_pad.core.sim.world.ships[SLOT].pickup.weapon,
        Some(Weapon::Rocket),
        "absorbed with no pad to take next"
    );
}

/// `RaceSim::set_held_weapon_fires_after`'s forced fire wins: a Rocket it will fire is
/// never absorbed for a pad instead, whatever its timer.
#[test]
fn the_held_weapon_timer_keeps_its_rocket_for_the_forced_shot() {
    let stale = race_with_a_grid().core.sim.ai_tuning.stale_absorb_ticks - 1;
    let mut race = holding(one_rocket_table(), Weapon::Rocket, stale, true);
    race.core.sim.set_held_weapon_fires_after(Some(stale * 10));
    decide(&mut race);
    assert_eq!(
        race.core.sim.world.ships[SLOT].pickup.weapon,
        Some(Weapon::Rocket)
    );
}

#[test]
fn a_shield_is_held_with_nothing_coming_and_raised_against_a_shot_closing() {
    let mut quiet = holding(one_shield_table(), Weapon::Shield, 0, false);
    decide(&mut quiet);
    let ship = &quiet.core.sim.world.ships[SLOT];
    assert_eq!(
        ship.pickup.weapon,
        Some(Weapon::Shield),
        "a Shield with nothing coming went into the pool"
    );
    assert_eq!(ship.physics.shield_pickup_timer, 0.0);

    let mut shot_at = holding(one_shield_table(), Weapon::Shield, 0, false);
    let body = shot_at.core.sim.world.ships[SLOT].physics.body;
    let behind = body.position - body.forward() * 50.0;
    shot_at.core.sim.world.projectiles.slots[0] = oag_weapons::projectile::Projectile {
        kind: Some(Weapon::Rocket),
        position: behind,
        velocity: body.forward() * 300.0,
        owner: 2,
        ..oag_weapons::projectile::Projectile::default()
    };
    decide(&mut shot_at);
    let ship = &shot_at.core.sim.world.ships[SLOT];
    assert_eq!(ship.pickup.weapon, None, "the Shield was not spent");
    assert!(
        ship.physics.shield_pickup_timer > 0.0,
        "spent without going up"
    );

    // The same Rocket flying away is no threat.
    let mut passed = holding(one_shield_table(), Weapon::Shield, 0, false);
    let ahead = body.position + body.forward() * 50.0;
    passed.core.sim.world.projectiles.slots[0] = oag_weapons::projectile::Projectile {
        kind: Some(Weapon::Rocket),
        position: ahead,
        velocity: body.forward() * 300.0,
        owner: 2,
        ..oag_weapons::projectile::Projectile::default()
    };
    decide(&mut passed);
    assert_eq!(
        passed.core.sim.world.ships[SLOT].pickup.weapon,
        Some(Weapon::Shield)
    );
}

/// A race whose title read `WeaponAIstats.xml`, flown by this project's driver (no
/// `RaceSim::use_original_ai`), fires on this project's law: the law follows the
/// driver, not the table (ADR-0110). The sweep's override still wins.
#[test]
fn our_driver_fires_on_our_law_where_the_odds_read() {
    let mut setup = setup(hulled_handling());
    setup.mode = Mode::SingleRace;
    setup.weapon_ai = Some(oag_tables::weapons::ai::WeaponAiStats::default());
    let mut race = Race::start(
        setup,
        fixture_view(),
        crate::extensions::Prepared::default(),
    );
    assert!(race.core.sim.weapon_ai.is_some(), "the fixture read odds");
    assert!(!race.core.sim.original_ai_active());
    assert_eq!(race.core.sim.fire_law(), crate::FireLaw::Ours);
    race.core.sim.set_fire_law(crate::FireLaw::Original);
    assert_eq!(race.core.sim.fire_law(), crate::FireLaw::Original);
}
