//! Tests for `System::is_running` and `System::is_emitting`.

use super::tests::{DT, effect};
use super::*;

/// `is_running` and `is_emitting` track live particles and active emitters in O(1);
/// every transition (ignition, emission, expiry, stop, emitter-slot replacement, reset)
/// must agree with scanning the arrays directly.
#[test]
fn is_running_and_is_emitting_match_the_pool_and_emitter_scans() {
    let assert_matches = |system: &System, label: &str| {
        let any_alive = system.particles.iter().any(|p| p.alive());
        let any_active = system.emitters.iter().any(|s| s.active);
        assert_eq!(system.is_emitting(), any_active, "{label}: is_emitting");
        assert_eq!(
            system.is_running(),
            any_alive || any_active,
            "{label}: is_running"
        );
    };

    let mut rng = Rng::new(11);
    let brief = effect("brief", false, 6.0);
    let mut system = System::new();
    assert_matches(&system, "fresh");
    assert!(!system.is_running());

    // Ignited, before the first advance: emitting with zero live particles.
    system.ignite(&brief, Vec3::ZERO, 1.0);
    assert_matches(&system, "after ignite");
    assert!(system.is_emitting());
    assert!(system.is_running());

    for tick in 0..40 {
        system.advance(&brief, DT, Vec3::ZERO, Vec3::Y, &mut rng);
        assert_matches(&system, &format!("brief tick {tick}"));
    }
    assert!(!system.is_running());

    // Stop while emitting and particles are live, then let particles expire.
    let forever = effect("forever", true, 10.0);
    system.ignite(&forever, Vec3::ZERO, 1.0);
    for tick in 0..10 {
        system.advance(&forever, DT, Vec3::ZERO, Vec3::Y, &mut rng);
        assert_matches(&system, &format!("forever tick {tick}"));
    }
    system.stop();
    assert_matches(&system, "after stop");
    assert!(!system.is_emitting());
    assert!(system.is_running());
    for tick in 0..20 {
        system.advance(&forever, DT, Vec3::ZERO, Vec3::Y, &mut rng);
        assert_matches(&system, &format!("after stop tick {tick}"));
    }
    assert!(!system.is_running());

    // Saturate emitter slots (> MAX_EMITTER_STATES) so `start_at` replaces active slots.
    let mut built = (*effect("spawner", true, 10.0)).clone();
    let mut child = built.emitters[0].clone();
    child.looping = false;
    child.duration_ticks = 30.0;
    child.per_emission = (0, 0);
    built.emitters[0].per_emission = (4, 4);
    built.emitters[0].particle_child = Some(1);
    built.emitters.push(child);
    let spawner = std::sync::Arc::new(built);
    let mut saturated = System::new();
    saturated.ignite(&spawner, Vec3::ZERO, 1.0);
    for tick in 0..30 {
        saturated.advance(&spawner, DT, Vec3::ZERO, Vec3::Y, &mut rng);
        assert_matches(&saturated, &format!("saturated tick {tick}"));
    }
    assert_eq!(saturated.active_emitters, super::MAX_EMITTER_STATES);
    saturated.stop();
    assert_matches(&saturated, "saturated stop");
    assert!(!saturated.is_emitting());

    // Reset while running.
    saturated.reset();
    assert_matches(&saturated, "after reset");
    assert!(!saturated.is_running());
}

/// `extend_layer` and `extend_shaded` stop once `live` particles are visited, so
/// vertex output must stay in exact slot order (alpha-over draw order is visible).
#[test]
fn extend_vertices_preserves_slot_order_across_sparse_pools() {
    let mut built = (*effect("alpha", true, 10.0)).clone();
    built.emitters[0].blend = Blend::AlphaOver;
    built.emitters[0].per_emission = (1, 1);
    built.emitters[0].interval_ticks = (1, 1);
    built.emitters[0].lifetime_ticks = (10.0, 0.0);
    built.emitters[0].speed_per_tick = (0.0, 0.0);
    let alpha = std::sync::Arc::new(built);

    let mut rng = Rng::new(7);
    let mut system = System::new();
    system.ignite(&alpha, Vec3::ZERO, 1.0);
    for tick in 0..8 {
        system.advance(
            &alpha,
            DT,
            Vec3::new(tick as f32 * 10.0, 0.0, 0.0),
            Vec3::Y,
            &mut rng,
        );
    }
    // Kill a middle slot so live particles are non-contiguous, then verify vertex X
    // coordinates match the live slots' X coordinates in exact slot order.
    system.particles[2] = Particle::DEAD;
    system.live -= 1;

    let expected_x: Vec<f32> = system
        .particles
        .iter()
        .filter(|p| p.alive())
        .map(|p| p.position.x)
        .collect();
    assert!(expected_x.len() >= 5);

    let (_, alpha_over) = system.vertices(&alpha, Vec3::X, Vec3::Y);
    assert_eq!(alpha_over.len(), expected_x.len() * 6);
    let quad_centres_x: Vec<f32> = alpha_over
        .as_chunks::<6>()
        .0
        .iter()
        .map(|quad| quad.iter().map(|v| v.position[0]).sum::<f32>() / 6.0)
        .collect();
    for (got, want) in quad_centres_x.iter().zip(&expected_x) {
        assert!((got - want).abs() < 1e-3, "got {got}, expected {want}");
    }
}
