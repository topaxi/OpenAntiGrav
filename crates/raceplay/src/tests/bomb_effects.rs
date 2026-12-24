//! A Bomb's effects and a Mine's glows under a title's own law for them
//! ([`oag_title::Effects::bomb_effects`], [`oag_title::Effects::mine_glow`]), hand-laid, no disc. The disc-backed half is
//! `crates/raceplay/tests/vita_2048_weapon_ribbons_ground_truth.rs`.

use super::*;
use oag_tables::weapons::Weapon;
use oag_title::{BombEffects, MineGlow, Origin, Trigger};

const LAW: BombEffects = BombEffects {
    ring_drop: 2.75,
    fast_glow_after: 18.0,
    glow_frame: 0.9,
    origin: Origin::Measured,
};

const AT: Vec3 = Vec3::new(10.0, 4.0, -6.0);

/// A race holding the Bomb's four effects and the Mine's two, one hand-laid emitter each.
fn race_with_bomb_effects(law: Option<BombEffects>) -> Race {
    let mut view = crate::tests::fixture_view();
    for trigger in [
        Trigger::BombGlow,
        Trigger::BombGlowFast,
        Trigger::BombSmokering,
        Trigger::BombRays,
        Trigger::MineGlow,
        Trigger::MineGlowFast,
    ] {
        let blob = super::respawn::one_emitter_pob(super::respawn::trigger_name(trigger), 0);
        let effect = oag_fx::psys::Effect::parse(&blob, oag_fx::psys::ColourScale::Full)
            .expect("the hand-laid effect parses");
        view.handles.insert(trigger, effect);
    }
    view.bomb_effects = law;
    view.mine_glow = law.map(|_| MineGlow {
        fast_under: 1.0,
        origin: Origin::Measured,
    });
    Race::start(
        setup(hulled_handling()),
        view,
        crate::extensions::Prepared::default(),
    )
}

fn frames(race: &Race, trigger: Trigger) -> Vec<(Vec3, Vec3)> {
    let effect = race.view.handles.get(trigger).expect("inserted");
    race.view.stage.frames_of(effect)
}

fn banked() -> Quat {
    Quat::from_rotation_z(0.6)
}

#[test]
fn a_blast_raises_the_ring_under_it_and_the_rays_at_it_on_the_same_tick() {
    let mut race = race_with_bomb_effects(Some(LAW));
    let up = banked() * Vec3::Y;
    race.view
        .ignite_blast(&race.core, Weapon::Bomb, AT, None, banked())
        .expect("the ring plays");
    let ring = frames(&race, Trigger::BombSmokering);
    assert_eq!(ring.len(), 1);
    assert!(ring[0].0.abs_diff_eq(AT - up * 2.75, 1e-5), "{ring:?}");
    assert!(ring[0].1.abs_diff_eq(up, 1e-5), "square to the road");
    let rays = frames(&race, Trigger::BombRays);
    assert_eq!(rays.len(), 1);
    assert_eq!(rays[0].0, AT, "the rays are not dropped");
    let back = race.view.view(&race.core).inverse().z_axis.truncate();
    assert!(
        rays[0].1.dot(back).abs() < 1e-5 && rays[0].1.dot(up) > 0.0,
        "the rays' up lies across the view: {rays:?}"
    );
}

/// What every title without the law plays: the ring at the blast in the world's frame, and no
/// rays from here.
#[test]
fn a_title_without_the_law_keeps_the_ring_at_the_blast() {
    let mut race = race_with_bomb_effects(None);
    race.view
        .ignite_blast(&race.core, Weapon::Bomb, AT, None, banked())
        .expect("the ring plays");
    assert_eq!(frames(&race, Trigger::BombSmokering), [(AT, Vec3::Y)]);
    assert!(frames(&race, Trigger::BombRays).is_empty());
}

#[test]
fn the_glow_gives_way_to_the_fast_one_past_its_time() {
    let mut race = race_with_bomb_effects(Some(LAW));
    assert!(
        race.core
            .sim
            .world
            .projectiles
            .lay(Weapon::Bomb, AT, 1, 20.0, banked())
    );
    let dt = race.core.sim.dt();
    race.view.advance_projectile_flares(&race.core);
    race.view.advance_stage(dt);
    let slow = race.view.projectile_flare[0].expect("the glow rides");
    assert_eq!(race.view.stage.ride_scale(slow), Some(0.9));
    let up = banked() * Vec3::Y;
    let worn = frames(&race, Trigger::BombGlow);
    assert_eq!(worn.len(), 1);
    assert!(
        worn[0].0 == AT && worn[0].1.abs_diff_eq(up, 1e-5),
        "{worn:?}"
    );

    race.core.sim.world.projectiles.slots[0].age = 18.0;
    race.view.advance_projectile_flares(&race.core);
    assert_eq!(race.view.projectile_flare[0], Some(slow), "not yet at 18 s");
    race.core.sim.world.projectiles.slots[0].age = 18.01;
    assert!(race.view.stage.is_emitting(slow));
    race.view.advance_projectile_flares(&race.core);
    race.view.advance_stage(dt);
    let fast = race.view.projectile_flare[0].expect("the fast glow rides");
    assert!(!race.view.stage.is_emitting(slow), "the first one stopped");
    assert!(race.view.stage.is_emitting(fast));
    assert_eq!(frames(&race, Trigger::BombGlowFast).len(), 1);

    race.view.advance_projectile_flares(&race.core);
    assert_eq!(race.view.projectile_flare[0], Some(fast), "swapped once");

    race.core.sim.world.projectiles.slots[0].kind = None;
    race.view.advance_projectile_flares(&race.core);
    assert!(
        !race.view.stage.is_emitting(fast),
        "the glow goes with the bomb"
    );
}

#[test]
fn a_mine_swaps_its_glow_on_the_life_it_has_left() {
    let mut race = race_with_bomb_effects(Some(LAW));
    assert!(
        race.core
            .sim
            .world
            .projectiles
            .lay(Weapon::Mine, AT, 1, 15.0, banked())
    );
    race.view.advance_projectile_flares(&race.core);
    let slow = race.view.projectile_flare[0].expect("the glow rides");
    assert_eq!(race.view.stage.ride_scale(slow), Some(1.0));
    let worn = frames(&race, Trigger::MineGlow);
    assert!(
        worn.len() == 1 && worn[0].0 == AT && worn[0].1.abs_diff_eq(banked() * Vec3::Y, 1e-5),
        "{worn:?}"
    );
    race.core.sim.world.projectiles.slots[0].lifetime = 1.0;
    race.view.advance_projectile_flares(&race.core);
    assert_eq!(
        race.view.projectile_flare[0],
        Some(slow),
        "not yet at 1 s left"
    );
    race.core.sim.world.projectiles.slots[0].lifetime = 0.99;
    race.view.advance_projectile_flares(&race.core);
    let fast = race.view.projectile_flare[0].expect("the fast glow rides");
    assert!(!race.view.stage.is_emitting(slow), "the first one stopped");
    assert!(race.view.stage.is_emitting(fast));
    assert_eq!(frames(&race, Trigger::MineGlowFast).len(), 1);
}

#[test]
fn a_mine_that_goes_takes_both_its_glows_and_their_particles_with_it() {
    let mut race = race_with_bomb_effects(Some(LAW));
    assert!(
        race.core
            .sim
            .world
            .projectiles
            .lay(Weapon::Mine, AT, 1, 15.0, banked())
    );
    let alive = |race: &Race, trigger| {
        let effect = race.view.handles.get(trigger).expect("inserted");
        race.view.stage.alive_of_effect(effect)
    };
    let fly = |race: &mut Race| {
        for _ in 0..2 {
            race.view.advance_projectile_flares(&race.core);
            race.view
                .stage
                .advance(race.core.sim.dt, &mut race.view.stage_rng);
        }
    };
    fly(&mut race);
    race.core.sim.world.projectiles.slots[0].lifetime = 0.99;
    fly(&mut race);
    assert!(
        alive(&race, Trigger::MineGlow) > 0,
        "the first one's still fade"
    );
    assert!(alive(&race, Trigger::MineGlowFast) > 0);
    race.core.sim.world.projectiles.slots[0].kind = None;
    race.view.advance_projectile_flares(&race.core);
    assert_eq!(alive(&race, Trigger::MineGlow), 0);
    assert_eq!(alive(&race, Trigger::MineGlowFast), 0);
    assert_eq!(race.view.projectile_flare[0], None);
}
