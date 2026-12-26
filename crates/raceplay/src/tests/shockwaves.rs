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
    race.view.shockwaves = crate::shockwaves::Pool::for_title(laws, None);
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

/// HD's Plasma blast raises the two blocks `WeaponExplosions_Start` hands over, each with its own
/// depth bias, which keeps them off the road
/// (`docs/ghidra/functions/ps3-hdfury-eu/plasma.md`, "What `Shockwave_Draw` hands a blast slot").
#[test]
fn hds_plasma_blast_raises_its_two_biased_rings() {
    let mut race = ringed(oag_hd::TITLE.effects.shockwaves);
    race.view
        .ignite_blast(&race.core, Weapon::Plasma, AT, None, Quat::IDENTITY);
    let raised: Vec<_> = live(&race)
        .iter()
        .map(|(law, at)| (law.depth_bias, law.life, *at))
        .collect();
    assert_eq!(raised, [(0.2, 1.5, AT), (0.4, 1.3, AT)]);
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
    assert_eq!(live(&race), [(laws().plasma_hit[0], AT)]);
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
        pool.advance_quake(0, left, right, Vec3::Y, dt);
    }
    let rings = live(&race);
    assert_eq!(rings.len(), 6);
    let mut across: Vec<f32> = rings.iter().map(|(_, at)| at.x).collect();
    for (law, at) in &rings {
        assert_eq!(*law, laws().quake.expect("2048 has a Quake ring").ring);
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
            vec![(laws().craft_end.expect("2048 has one"), place); rings],
            "{mode:?}"
        );
    }
}

/// The pick-up bursts' rings go inwards riding the craft, and the view from inside it draws none.
#[test]
fn an_absorb_ring_rides_its_locator() {
    let mut race = ringed(Some(laws()));
    let local = Vec3::new(1.0, 0.5, -2.0);
    race.view.absorb_anchors = vec![vec![local]];
    let pool = race.view.shockwaves.as_mut().expect("a pool");
    pool.raise_absorb(0, 0, Vec3::ZERO);
    race.core.sim.world.ships[0].physics.body.position = AT;
    race.view.advance_shockwaves(&race.core);
    let at = crate::model_matrix_of(&race.core.sim.world.ships[0]).transform_point3(local);
    assert_eq!(live(&race), [(laws().absorb.expect("2048 has one"), at)]);
    assert_eq!(drawn(&race), 1);
    race.view.camera_view = oag_display::display::CameraView::Internal;
    assert_eq!(drawn(&race), 0);
}

/// A frame between two ticks draws a ring between its two states, and the same one however often
/// it is drawn: a paused race's ring stands still.
#[test]
fn a_ring_is_drawn_between_ticks_and_stands_while_paused() {
    let mut race = ringed(Some(laws()));
    race.view
        .ignite_blast(&race.core, Weapon::Bomb, AT, None, Quat::IDENTITY);
    for _ in 0..10 {
        race.tick(&oag_gameplay::PlayerInputs::none());
    }
    let outer = |race: &mut Race, alpha: f32| {
        race.set_draw_alpha(alpha);
        let (rings, _) = race.shockwave_rings(Mat4::IDENTITY).expect("two");
        rings[1].radii[3]
    };
    let (start, half, end) = (
        outer(&mut race, 0.0),
        outer(&mut race, 0.5),
        outer(&mut race, 1.0),
    );
    assert!(start < half && half < end, "{start} {half} {end}");
    let law = laws().bomb[1];
    let dt = race.core.sim.dt();
    let due = |ticks: f32| law.at(ticks * dt).expect("live").shape.radii[3];
    assert!((start - due(9.0)).abs() < 1e-3 && (end - due(10.0)).abs() < 1e-3);
    assert_eq!(outer(&mut race, 0.5), half);
}
