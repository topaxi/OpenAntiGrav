//! What raises 2048's shockwave rings, what each rides and which view draws it
//! (`docs/ghidra/functions/vita-2048-eu-v104/bomb-and-hit-effects.md`, "The shockwave ring"), on
//! hand-laid races. The disc-backed half is in
//! `crates/raceplay/tests/vita_2048_weapon_ribbons_ground_truth.rs`, the pass's in
//! `oag_post::wo_composite::rings`.

use super::*;
use oag_tables::weapons::Weapon;
use oag_title::destroyed::DestroyedCraft;
use oag_title::shockwave::{Shockwave, Shockwaves};

const AT: Vec3 = Vec3::new(10.0, 4.0, -6.0);

fn laws() -> &'static Shockwaves {
    oag_2048::TITLE
        .effects
        .shockwaves
        .expect("2048 names its rings")
}

/// A grid on which events raise `laws`.
fn ringed(laws: Option<&'static Shockwaves>) -> Race {
    let mut race = race_with_a_grid();
    race.view.shockwaves = laws.map(crate::shockwaves::Pool::new);
    race
}

/// The rings' laws and places.
fn live(race: &Race) -> Vec<(Shockwave, Vec3)> {
    let rings = race.shockwaves_for_tests();
    rings.into_iter().map(|(law, _, at)| (law, at)).collect()
}

/// How many rings the player's view draws.
fn drawn(race: &Race) -> usize {
    race.shockwave_rings(Mat4::IDENTITY)
        .map_or(0, |(rings, _)| rings.len())
}

#[test]
fn a_bomb_raises_two_rings_at_the_blast_and_a_plasma_one() {
    let mut race = ringed(Some(laws()));
    race.view.ignite_blast(
        &race.core,
        Weapon::Bomb,
        AT,
        None,
        Quat::from_rotation_z(0.6),
    );
    assert_eq!(
        live(&race),
        [(laws().bomb[0], AT), (laws().bomb[1], AT)],
        "both at the blast itself, not under it"
    );
    assert_eq!(drawn(&race), 2, "from the blast's own frame on");

    let mut race = ringed(Some(laws()));
    race.view
        .ignite_blast(&race.core, Weapon::Plasma, AT, None, Quat::IDENTITY);
    assert_eq!(live(&race), [(laws().plasma_hit, AT)]);
    // Its delay is three ticks.
    let dt = race.core.sim.dt();
    let mut ticks = 0;
    while drawn(&race) == 0 {
        race.view.age_shockwaves(dt);
        ticks += 1;
        assert!(ticks < 10, "the hit's ring never came");
    }
    assert_eq!(ticks, 3);

    for weapon in [Weapon::Rocket, Weapon::Mine, Weapon::Missile] {
        let mut race = ringed(Some(laws()));
        race.view
            .ignite_blast(&race.core, weapon, AT, None, Quat::IDENTITY);
        assert!(live(&race).is_empty(), "{weapon:?} raised a ring");
    }
    let mut race = ringed(None);
    race.view
        .ignite_blast(&race.core, Weapon::Bomb, AT, None, Quat::IDENTITY);
    assert!(live(&race).is_empty(), "a title with no law raised a ring");
}

#[test]
fn a_ring_is_gone_once_its_life_is() {
    let mut race = ringed(Some(laws()));
    race.view
        .ignite_blast(&race.core, Weapon::Bomb, AT, None, Quat::IDENTITY);
    let dt = race.core.sim.dt();
    for _ in 0..77 {
        race.view.age_shockwaves(dt);
    }
    assert_eq!(live(&race).len(), 2, "1.3 s are 78 ticks");
    for _ in 0..2 {
        race.view.age_shockwaves(dt);
    }
    assert!(live(&race).is_empty());
}

#[test]
fn a_full_pool_raises_no_further_ring() {
    let mut race = ringed(Some(laws()));
    for _ in 0..13 {
        race.view
            .ignite_blast(&race.core, Weapon::Bomb, AT, None, Quat::IDENTITY);
    }
    assert_eq!(live(&race).len(), 24);
}

/// The launch's pair rides the bolt: on the muzzle while it charges, along its flight, and left
/// where it was once the bolt is gone. The view from outside the craft draws the first, the one
/// from inside it the second.
#[test]
fn a_plasma_launch_raises_two_rings_that_ride_the_bolt() {
    let mut race = ringed(Some(laws()));
    race.core.sim.world.ships[0].muzzle = Some(Vec3::new(0.0, 0.0, 6.0));
    let bolt = &mut race.core.sim.world.projectiles.slots[2];
    bolt.kind = Some(Weapon::Plasma);
    bolt.owner = 0;
    bolt.charge = 0.5;
    bolt.position = AT;
    race.view.advance_shockwaves(&race.core);
    let muzzle = race.view.muzzle_of(&race.core, 0).expect("a muzzle");
    let pair = laws().plasma_launch;
    assert_eq!(live(&race), [(pair[0], muzzle), (pair[1], muzzle)]);
    assert_eq!(drawn(&race), 1);

    let only = |race: &Race| race.shockwave_rings(Mat4::IDENTITY).expect("one").0[0].radii;
    assert_eq!(only(&race), pair[0].from.radii, "from outside");
    race.view.camera_view = oag_display::display::CameraView::Internal;
    assert_eq!(drawn(&race), 1);
    assert_eq!(only(&race), pair[1].from.radii, "from inside");

    race.core.sim.world.projectiles.slots[2].charge = 0.0;
    race.view.advance_shockwaves(&race.core);
    assert_eq!(live(&race), [(pair[0], AT), (pair[1], AT)], "raised once");
    race.core.sim.world.projectiles.slots[2].kind = None;
    race.core.sim.world.projectiles.slots[2].position = Vec3::ZERO;
    race.view.advance_shockwaves(&race.core);
    assert_eq!(live(&race), [(pair[0], AT), (pair[1], AT)]);
}

/// One every tenth of a second, somewhere between the road's two edges and 3 units over it.
#[test]
fn a_quake_raises_a_ring_every_six_ticks_across_the_road() {
    let mut race = ringed(Some(laws()));
    let dt = race.core.sim.dt();
    let (left, right) = (Vec3::new(-20.0, 1.0, 5.0), Vec3::new(20.0, 1.0, 5.0));
    let pool = race.view.shockwaves.as_mut().expect("a pool");
    for _ in 0..31 {
        pool.advance_quake(left, right, Vec3::Y, dt);
    }
    let rings = live(&race);
    assert_eq!(rings.len(), 6);
    let mut across: Vec<f32> = rings.iter().map(|(_, at)| at.x).collect();
    for (law, at) in &rings {
        assert_eq!(*law, laws().quake.ring);
        assert!(at.x.abs() <= 20.0 && at.y == 4.0 && at.z == 5.0, "{at}");
    }
    across.dedup();
    assert_eq!(across.len(), 6, "each at a place of its own: {across:?}");
}

/// 2.5 s after the player's craft leaves a Zone or a Detonator race it comes apart in a ring that
/// draws over everything; in any other race it does not.
#[test]
fn a_zone_craft_comes_apart_in_a_ring() {
    for (mode, rings) in [(Mode::Zone, 1), (Mode::Detonator, 1), (Mode::SingleRace, 0)] {
        let mut race = ringed(Some(laws()));
        race.core.sim.world.race[0].mode = mode;
        race.core.sim.destroyed = DestroyedCraft {
            zone_end: Some(oag_title::destroyed::ZoneEnd::VITA),
            ..race.core.sim.destroyed
        };
        race.view.advance_shockwaves(&race.core);
        race.core.sim.world.ships[0].physics.craft_state = oag_physics::CraftState::Destroyed;
        for _ in 0..150 {
            race.view.advance_shockwaves(&race.core);
        }
        assert!(live(&race).is_empty(), "{mode:?}: before its time");
        for _ in 0..4 {
            race.view.advance_shockwaves(&race.core);
        }
        let place = race.view.drawn_position(&race.core, 0);
        assert_eq!(
            live(&race),
            vec![(laws().craft_end, place); rings],
            "{mode:?}"
        );
    }
}
