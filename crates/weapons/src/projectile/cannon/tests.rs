//! A Cannon round leaves the craft's own nose and flies straight, banked or not.

use super::*;
use crate::projectile::{ImpactSound, Projectiles, TriggerRadii};
use crate::test_craft::Ship;
use oag_core::math::quat_from_axis_angle;
use oag_physics::params::Dimensions;
use oag_physics::{CollisionWorld, Surface, TriangleSoup};
use oag_tables::weapons::Weapon;

const DT: f32 = 1.0 / 60.0;

fn floor_at_y(y: f32) -> CollisionWorld {
    let mut world = CollisionWorld::new();
    world.push(TriangleSoup::new(
        vec![
            [-5000.0, y, -5000.0],
            [-5000.0, y, 5000.0],
            [5000.0, y, 5000.0],
            [5000.0, y, -5000.0],
        ],
        vec![[0, 1, 2], [0, 2, 3]],
        Vec::new(),
        Surface::Floor,
        0,
    ));
    world
}

fn dimensions() -> Dimensions {
    Dimensions {
        length: 4.0,
        width: 2.0,
        height: 1.0,
        ..Dimensions::default()
    }
}

/// A craft 10 units over a flat floor, rolled `degrees` about its own nose.
fn rolled_craft(degrees: f32) -> ShipState {
    let mut state = ShipState::default();
    state.body.position = Vec3::new(0.0, 10.0, 0.0);
    state.body.orientation = quat_from_axis_angle(Vec3::NEG_Z, degrees.to_radians());
    state.body.linear_velocity = state.body.forward() * 50.0;
    state
}

fn advance(projectiles: &mut Projectiles, world: &CollisionWorld) {
    let ships: Vec<Ship> = Vec::new();
    projectiles.advance(
        DT,
        world,
        None,
        &ships,
        None,
        None,
        None,
        TriggerRadii::default(),
        "VENOM",
        crate::projectile::FloorArms::SteerToRidePoint,
        crate::projectile::OwnCraftProbe::PlasmaWindow(0.04),
        crate::projectile::LaunchScale::DisplayScaled,
    );
}

/// The bug this pins: a round born with world up as its ridden normal probed
/// straight down on a bank, found the floor under the *world* and was snapped
/// to it, a few units off the muzzle. `Cannon_UpdateRound` has no probe.
#[test]
fn a_round_from_a_banked_craft_stays_on_its_own_muzzle_line() {
    let world = floor_at_y(0.0);
    for degrees in [0.0_f32, 30.0, 60.0, 90.0, 135.0] {
        for left in [false, true] {
            let state = rolled_craft(degrees);
            let (position, velocity) = launch(&state, &dimensions(), left);
            let mut projectiles = Projectiles::new();
            assert!(projectiles.spawn(Weapon::Cannon, position, velocity, 0));
            for tick in 1..=6 {
                advance(&mut projectiles, &world);
                let round = projectiles.slots[0];
                let expected = position + velocity * (DT * tick as f32);
                assert!(
                    (round.position - expected).length() < 1e-3,
                    "roll {degrees} left {left} tick {tick}: {:?} vs {expected:?}",
                    round.position
                );
            }
            let offset = projectiles.slots[0].position - state.body.position;
            let width = dimensions().width;
            let sideways = offset.dot(state.body.right());
            let flew = velocity.length() * DT * 6.0;
            assert!(
                (sideways.abs() - width * MUZZLE_SPACING).abs() < 1e-3,
                "roll {degrees}: sideways {sideways}"
            );
            assert!(
                (offset.dot(state.body.forward()) - flew).abs() > 0.0,
                "it left the nose"
            );
            let heading = projectiles.slots[0].velocity.normalize();
            assert!(
                heading.dot(state.body.forward()) > 0.9999,
                "roll {degrees}: not along the nose: {heading:?}"
            );
        }
    }
}

/// `Cannon_UpdateRound`'s third arm: a floor is reflected off, not ridden.
#[test]
fn a_round_that_meets_a_floor_is_reflected_and_pushed_off_by_three() {
    let mut projectiles = Projectiles::new();
    let speed = 300.0;
    let down = Vec3::new(0.0, -1.0, 1.0).normalize() * speed;
    projectiles.spawn(Weapon::Cannon, Vec3::new(0.0, 2.0, 0.0), down, 0);
    let world = floor_at_y(0.0);
    let mut bounced = false;
    for _ in 0..10 {
        advance(&mut projectiles, &world);
        let round = projectiles.slots[0];
        assert_eq!(round.kind, Some(Weapon::Cannon), "a glance is not a hit");
        if round.velocity.y > 0.0 {
            bounced = true;
            assert!(
                (round.position.y - BOUNCE_PUSH_OFF).abs() < 1e-3,
                "{round:?}"
            );
            assert!((round.velocity.length() - speed).abs() < 1e-2, "{round:?}");
            break;
        }
    }
    assert!(bounced, "it should have turned off the floor");
}

/// `Cannon_Init` writes `round->row2 * (craft km/h + 500)` with the row 0.75
/// long and no divide by 3.6 (`docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md`,
/// "the Cannon checked on a bank"): the measured round left a craft at
/// 139.111 units/s at 750.60 units/s, and a parked craft's is 375.0.
#[test]
fn a_round_leaves_at_the_displayed_scale_times_craft_kmh_plus_the_base() {
    let dims = dimensions();
    for (craft_speed, expected) in [(139.111_f32, 750.60_f32), (0.0, 375.0)] {
        let mut state = ShipState::default();
        state.body.linear_velocity = state.body.forward() * craft_speed;
        for left in [false, true] {
            let (_, velocity) = launch(&state, &dims, left);
            assert!(
                (velocity.length() - expected).abs() < 0.05,
                "craft at {craft_speed} units/s: round at {} units/s, expected {expected}",
                velocity.length()
            );
        }
    }
}

/// A gifted craft's round costs its victim the `GiftCannon` block's figure, whoever the
/// victim is.
#[test]
fn a_round_hurts_by_the_firers_block() {
    let table = oag_tables::weapons::parse(
        r#"<WeaponStats>
             <Weapon type="Global"><Stats slowdown_limit="0"/></Weapon>
             <Weapon type="Cannon"><Stats absorb="1" rounds="30" rate="20" damage_per_bullet="1" slowdown_time="0"/></Weapon>
             <Weapon type="GiftCannon"><Stats absorb="1" rounds="30" rate="30" damage_per_bullet="6" slowdown_time="0" num_clips="3"/></Weapon>
           </WeaponStats>"#,
    )
    .expect("the fixture table must parse");
    let cost = |firer_gifted: bool, victim_gifted: bool| {
        let mut firer = Ship {
            active: true,
            heavy_cannon: firer_gifted,
            ..Ship::default()
        };
        let mut victim = Ship {
            active: true,
            heavy_cannon: victim_gifted,
            ..Ship::default()
        };
        firer.handling.dimensions.shield = 100.0;
        victim.handling.dimensions.shield = 100.0;
        victim.physics.shield = 100.0;
        let mut ships = [firer, victim];
        apply_impact(
            &mut ships,
            Some(&table),
            &crate::projectile::Impact {
                point: Vec3::ZERO,
                kind: Weapon::Cannon,
                owner: 0,
                struck: Some(1),
                effect: None,
                blast: true,
                sound: ImpactSound::Ending,
            },
            oag_physics::DamageRules::default(),
            &mut [],
        );
        100.0 - ships[1].physics.shield
    };
    assert!(cost(false, false) > 0.0, "the control did no damage");
    assert_eq!(cost(true, false), 6.0 * cost(false, false));
    assert_eq!(cost(false, true), cost(false, false));
}

/// The firer's `weapon_damage_multiplier` scales what its round costs the victim, and the
/// victim's own does not.
#[test]
fn a_round_hurts_by_the_firers_damage_multiplier() {
    let table = oag_tables::weapons::parse(
        r#"<WeaponStats>
             <Weapon type="Global"><Stats slowdown_limit="0"/></Weapon>
             <Weapon type="Cannon"><Stats absorb="1" rounds="30" rate="20" damage_per_bullet="10" slowdown_time="0"/></Weapon>
           </WeaponStats>"#,
    )
    .expect("the fixture table must parse");
    let cost = |firer_multiplier: f32, victim_multiplier: f32| {
        let mut firer = Ship {
            active: true,
            damage_multiplier: firer_multiplier,
            ..Ship::default()
        };
        let mut victim = Ship {
            active: true,
            damage_multiplier: victim_multiplier,
            ..Ship::default()
        };
        firer.handling.dimensions.shield = 100.0;
        victim.handling.dimensions.shield = 100.0;
        victim.physics.shield = 100.0;
        let mut ships = [firer, victim];
        apply_impact(
            &mut ships,
            Some(&table),
            &crate::projectile::Impact {
                point: Vec3::ZERO,
                kind: Weapon::Cannon,
                owner: 0,
                struck: Some(1),
                effect: None,
                blast: true,
                sound: ImpactSound::Ending,
            },
            oag_physics::DamageRules::default(),
            &mut [],
        );
        100.0 - ships[1].physics.shield
    };
    let control = cost(1.0, 1.0);
    assert!(control > 0.0, "the control did no damage");
    assert_eq!(cost(0.5, 1.0), 0.5 * control);
    assert_eq!(
        cost(1.0, 0.5),
        control,
        "the victim's own multiplier is not read"
    );
}
