use std::sync::Arc;

use oag_core::Rng;
use oag_core::math::Vec3;

use crate::psys::tests::{DT, effect};
use crate::psys::{Effect, MAX_PARTICLES, MAX_TEMPLATE_PARTICLES, PARTICLE_SLOTS, Stage, System};

/// `per_tick` particles a tick, each living longer than any test runs.
fn spray(per_tick: u32, pool: Option<usize>) -> Effect {
    let mut built = (*effect("spray", true, 30.0)).clone();
    built.pool = pool;
    let emitter = &mut built.emitters[0];
    emitter.per_emission = (per_tick, per_tick);
    emitter.lifetime_ticks = (1000.0, 0.0);
    emitter.live_cap = 0;
    built
}

fn run(effect: &Effect, ticks: usize) -> System {
    let (mut system, mut rng) = (System::new(), Rng::new(1));
    system.ignite(effect, Vec3::ZERO, 1.0);
    for _ in 0..ticks {
        system.advance(effect, DT, Vec3::ZERO, Vec3::Y, &mut rng);
    }
    system
}

#[test]
fn a_pooled_effect_grows_past_the_instances_own_slots() {
    assert_eq!(run(&spray(100, Some(8192)), 5).alive_count(), 500);
    assert_eq!(run(&spray(100, None), 5).alive_count(), MAX_PARTICLES);
}

/// A full pool refuses the newborn and keeps every live particle: none is younger than the
/// first tick's.
#[test]
fn a_full_pool_drops_the_newborn_and_keeps_the_oldest() {
    let system = run(&spray(100, Some(300)), 5);
    assert_eq!(system.alive_count(), 300);
    let youngest = system
        .particles
        .iter()
        .filter(|p| p.alive())
        .map(|p| p.life)
        .fold(0.0, f32::max);
    let first = system.particles[0].life;
    assert!(youngest - first <= 3.5 * DT, "{youngest} against {first}");
}

#[test]
fn a_stage_shares_one_pool_between_its_instances() {
    let spray = Arc::new(spray(100, Some(450)));
    let (mut stage, mut rng) = (Stage::new(), Rng::new(1));
    stage.play(&spray, Vec3::ZERO, 1.0);
    stage.play(&spray, Vec3::ZERO, 1.0);
    for _ in 0..5 {
        stage.advance(DT, &mut rng);
    }
    assert_eq!(stage.alive_count(), 450);
}

/// A slot a finished particle left is used again, and a reclaimed instance starts empty.
#[test]
fn a_pool_reuses_dead_slots() {
    let mut short = spray(10, Some(8192));
    short.emitters[0].lifetime_ticks = (4.0, 0.0);
    let system = run(&short, 60);
    assert!(system.alive_count() <= 50);
    assert_eq!(system.particles.len(), crate::psys::PARTICLE_SLOTS);
}

/// A finished instance gives its grown storage back, and growth never passes the pool's size.
#[test]
fn a_finished_instance_gives_its_grown_slots_back() {
    let mut once = spray(100, Some(1000));
    once.emitters[0].looping = false;
    once.emitters[0].duration_ticks = 8.0;
    once.emitters[0].lifetime_ticks = (6.0, 0.0);
    let once = Arc::new(once);
    let (mut stage, mut rng) = (Stage::new(), Rng::new(1));
    stage.play(&once, Vec3::ZERO, 1.0);
    let mut most = 0;
    for _ in 0..40 {
        stage.advance(DT, &mut rng);
        most = most.max(stage.instances[0].system.particles.capacity());
    }
    assert!(
        most > PARTICLE_SLOTS && most <= 1000 + MAX_TEMPLATE_PARTICLES,
        "{most}"
    );
    assert_eq!(stage.alive_count(), 0);
    assert!(stage.instances[0].system.particles.capacity() <= PARTICLE_SLOTS);
}

/// The counter a stage reads its pool room from stays the number of live slots through births,
/// deaths, an unpooled instance's replacements and a finished instance's release.
#[test]
fn the_live_counter_follows_every_birth_and_death() {
    for pool in [Some(300), None] {
        let mut dying = spray(100, pool);
        dying.emitters[0].lifetime_ticks = (6.0, 3.0);
        dying.emitters[0].looping = false;
        dying.emitters[0].duration_ticks = 12.0;
        let dying = Arc::new(dying);
        let (mut stage, mut rng) = (Stage::new(), Rng::new(1));
        stage.play(&dying, Vec3::ZERO, 1.0);
        let mut most = 0;
        for tick in 0..40 {
            stage.advance(DT, &mut rng);
            let system = &stage.instances[0].system;
            assert_eq!(system.live, system.alive_count(), "{pool:?} tick {tick}");
            most = most.max(system.live);
        }
        assert!(most > 0, "{pool:?}");
        assert_eq!(stage.instances[0].system.live, 0, "{pool:?}");
    }
}
