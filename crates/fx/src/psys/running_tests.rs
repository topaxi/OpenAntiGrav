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
