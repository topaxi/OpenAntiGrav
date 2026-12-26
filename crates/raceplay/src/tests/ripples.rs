//! What raises Omega's rings that bend the picture, on hand-laid races
//! (`docs/ghidra/functions/ps4-omega-eu/shockwave.md`, "Who raises one"). The law is tested in
//! `oag_omega`, the pass in `oag_post::omega_rings`.

use super::*;
use oag_tables::weapons::Weapon;
use oag_title::destroyed::DestroyedCraft;
use oag_title::shockwave::{Ripple, Ripples};

const AT: Vec3 = Vec3::new(10.0, 4.0, -6.0);

fn laws() -> &'static Ripples {
    oag_omega::TITLE
        .effects
        .ripples
        .expect("Omega names its rings")
}

fn ringed() -> Race {
    let mut race = race_with_a_grid();
    race.view.shockwaves = crate::shockwaves::Pool::for_title(None, Some(laws()));
    race
}

fn live(race: &Race) -> Vec<(Ripple, Vec3)> {
    let rings = race.ripples_for_tests();
    rings.into_iter().map(|(law, _, at)| (law, at)).collect()
}

#[test]
fn every_weapons_blast_raises_its_own_rings() {
    for (weapon, expected) in [
        (Weapon::Bomb, laws().bomb),
        (Weapon::Plasma, laws().plasma_hit),
        (Weapon::Mine, laws().mine),
        (Weapon::Rocket, laws().rocket),
        (Weapon::Missile, laws().missile),
    ] {
        let mut race = ringed();
        race.view
            .ignite_blast(&race.core, weapon, AT, None, Quat::IDENTITY);
        let expected: Vec<_> = expected.iter().map(|law| (*law, AT)).collect();
        assert_eq!(live(&race), expected, "{weapon:?}");
    }
    let bomb = {
        let mut race = ringed();
        race.view
            .ignite_blast(&race.core, Weapon::Bomb, AT, None, Quat::IDENTITY);
        race
    };
    assert!(
        bomb.shockwave_rings(Mat4::IDENTITY)
            .is_some_and(|(rings, _)| rings.len() == 1),
        "the second ring waits out its delay"
    );
}

#[test]
fn a_missile_off_a_wall_raises_one_where_it_glanced() {
    let mut race = ringed();
    let missile = &mut race.core.sim.world.projectiles.slots[3];
    missile.kind = Some(Weapon::Missile);
    missile.bounces = 1;
    missile.position = AT;
    let before = [0; oag_weapons::projectile::MAX_PROJECTILES];
    race.view.ignite_missile_bounces(&race.core, &before);
    assert_eq!(live(&race), [(laws().missile_bounce[0], AT)]);
}

#[test]
fn a_plasma_launch_and_an_absorb_and_a_wreck_raise_theirs() {
    let mut race = ringed();
    let bolt = &mut race.core.sim.world.projectiles.slots[2];
    bolt.kind = Some(Weapon::Plasma);
    bolt.position = AT;
    race.view.advance_shockwaves(&race.core);
    let [outside, inside] = laws().plasma_launch;
    let raised: Vec<_> = live(&race).iter().map(|(law, _)| *law).collect();
    assert_eq!(raised, [outside, inside]);

    let mut race = ringed();
    let pool = race.view.shockwaves.as_mut().expect("a pool");
    pool.raise_absorb(0, 0, AT);
    assert_eq!(live(&race), [(laws().absorb.expect("an absorb ring"), AT)]);

    let mut race = ringed();
    race.core.sim.world.race[0].mode = Mode::Zone;
    race.core.sim.destroyed = DestroyedCraft {
        zone_end: Some(oag_title::destroyed::ZoneEnd::VITA),
        ..race.core.sim.destroyed
    };
    race.view.advance_shockwaves(&race.core);
    race.core.sim.world.ships[0].physics.craft_state = oag_physics::CraftState::Destroyed;
    for _ in 0..160 {
        race.view.advance_shockwaves(&race.core);
    }
    let raised: Vec<_> = live(&race).iter().map(|(law, _)| *law).collect();
    assert_eq!(raised, [laws().craft_end.expect("a craft's ring")]);
}

#[test]
fn an_omega_quake_raises_none() {
    let mut race = ringed();
    let dt = race.core.sim.dt();
    let pool = race.view.shockwaves.as_mut().expect("a pool");
    for _ in 0..31 {
        pool.advance_quake(0, Vec3::NEG_X, Vec3::X, Vec3::Y, dt);
    }
    assert!(live(&race).is_empty());
}
