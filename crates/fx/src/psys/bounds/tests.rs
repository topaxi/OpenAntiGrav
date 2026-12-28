//! A pool's box drops only what the particle's own test drops, whatever the particle's size and
//! streak, and nothing outside a tick leaves a stale one behind.

use oag_core::Rng;

use super::*;
use crate::psys::tests::effect;
use crate::psys::{Cull, Effect, Render, System};

/// Quads `system` draws for `cone`, and for every camera.
fn drawn(system: &System, effect: &Effect, cone: &ViewCone) -> (usize, usize) {
    let count = |seen| {
        let (mut additive, mut alpha_over) = (Vec::new(), Vec::new());
        let cull = Cull { seen, ..Cull::NONE };
        system.extend_vertices(
            &mut additive,
            &mut alpha_over,
            effect,
            Vec3::X,
            Vec3::Y,
            cull,
        );
        (additive.len() + alpha_over.len()) / 6
    };
    (count(Some(cone)), count(None))
}

/// The particles `cone`'s own test keeps, at the size they are drawn in.
fn kept(system: &System, effect: &Effect, cone: &ViewCone) -> usize {
    let alive = system.particles.iter().filter(|p| p.alive());
    alive
        .filter(|particle| {
            let spec = &effect.emitters[usize::from(particle.spec)];
            let age = 1.0 - (particle.life / particle.max_life).clamp(0.0, 1.0);
            let half = spec.size_now(particle, age) * system.drawn_scale(spec, particle);
            cone.sees_particle(particle, half)
        })
        .count()
}

/// A camera at `eye` looking along `forward`, an eye of a 3D pair being one more of these.
fn cone(eye: Vec3, forward: Vec3) -> ViewCone {
    let right = forward.cross(Vec3::Y).normalize();
    ViewCone::new(eye, right, right.cross(forward), forward, [0.9, 0.55])
}

/// An effect whose particles grow to four times the range their file gives, as a mod's keys may
/// ask for, on long streaks from where they were born.
fn overgrown() -> Effect {
    let mut built = (*effect("overgrown", true, 40.0)).clone();
    for spec in &mut built.emitters {
        spec.size = Channel {
            period: 0.0,
            mode: ChannelMode::Keyframed,
            lo: 0.0,
            hi: 0.5,
            keys: vec![(0.0, 0.2), (0.5, 4.0), (1.0, 0.1)],
        };
        spec.speed_per_tick = (0.4, 0.2);
        spec.render = Render::Streak { from_spawn: true };
    }
    built
}

#[test]
fn a_box_out_of_sight_holds_no_particle_in_sight() {
    let (mut dropped, mut seen) = (0, 0);
    for built in [(*effect("plain", true, 40.0)).clone(), overgrown()] {
        let mut system = System::new();
        let mut rng = Rng::new(7);
        system.ignite(&built, Vec3::ZERO, 1.5);
        for tick in 0..60 {
            let at = Vec3::new(tick as f32 * 0.3, 0.0, 0.0);
            system.advance(&built, 1.0 / 60.0, at, Vec3::Y, &mut rng);
            for turn in 0..32 {
                let angle = turn as f32 * std::f32::consts::TAU / 32.0;
                let forward = Vec3::new(angle.sin(), 0.0, angle.cos());
                for away in [2.0, 9.0, 30.0] {
                    let cone = cone(at + Vec3::new(0.0, 1.0, away), forward);
                    let kept = kept(&system, &built, &cone);
                    assert_eq!(drawn(&system, &built, &cone).0, kept);
                    if system.in_sight(Some(&cone)) {
                        seen += usize::from(kept > 0);
                    } else {
                        assert_eq!(kept, 0, "tick {tick}, turn {turn}, {away} away");
                        dropped += usize::from(system.alive_count() > 0);
                    }
                }
            }
        }
    }
    assert!(
        dropped > 500 && seen > 500,
        "{dropped} dropped, {seen} seen"
    );
}

#[test]
fn a_pool_out_of_sight_still_moves() {
    let built = overgrown();
    let away = cone(Vec3::new(0.0, 0.0, 50.0), Vec3::Z);
    let run = |look: bool| {
        let mut system = System::new();
        let mut rng = Rng::new(7);
        system.ignite(&built, Vec3::ZERO, 1.0);
        for _ in 0..30 {
            system.advance(&built, 1.0 / 60.0, Vec3::ZERO, Vec3::Y, &mut rng);
            if look {
                assert_eq!(drawn(&system, &built, &away).0, 0);
            }
        }
        system
    };
    assert_eq!(run(true), run(false));
    assert!(run(true).alive_count() > 0);
}

#[test]
fn what_resizes_or_moves_a_pool_after_its_tick_is_seen_by_every_view() {
    let built = overgrown();
    let away = cone(Vec3::new(0.0, 0.0, 50.0), Vec3::Z);
    let mut rng = Rng::new(7);
    let changes: [fn(&mut System); 3] = [
        |system| system.rescale(90.0),
        |system| system.set_draws_live_severity(true),
        |system| system.displace(|_| Vec3::Z * 90.0),
    ];
    for change in changes {
        let mut system = System::new();
        system.ignite(&built, Vec3::ZERO, 1.0);
        system.advance(&built, 1.0 / 60.0, Vec3::ZERO, Vec3::Y, &mut rng);
        assert!(!system.in_sight(Some(&away)));
        change(&mut system);
        assert!(system.in_sight(Some(&away)));
    }
}

#[test]
fn a_size_that_is_no_number_is_always_seen() {
    let mut built = overgrown();
    for spec in &mut built.emitters {
        spec.size.keys[1].1 = f32::INFINITY;
    }
    let mut system = System::new();
    system.ignite(&built, Vec3::ZERO, 1.0);
    system.advance(&built, 1.0 / 60.0, Vec3::ZERO, Vec3::Y, &mut Rng::new(7));
    let away = cone(Vec3::new(0.0, 0.0, 50.0), Vec3::Z);
    assert!(system.in_sight(Some(&away)));
}
