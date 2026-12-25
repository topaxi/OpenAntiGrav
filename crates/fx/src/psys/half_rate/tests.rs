//! The 30 Hz step against Wipeout 2048 running
//! (`docs/ghidra/functions/vita-2048-eu-v104/particle-bars.md`).

use std::sync::Arc;

use oag_core::math::Vec3;
use oag_core::rng::Rng;
use oag_pob::{Channel, ChannelMode};

use crate::psys::stepped::SizeSteps;
use crate::psys::tests::{DT, effect};
use crate::psys::{Direction, Effect, Render, System, TICK_HZ};

/// One particle a run, flying at one unit a tick, on a title that updates at `half_rate`.
fn flying(half_rate: bool, life: (f32, f32)) -> Effect {
    let mut built = (*effect("probe", false, 1.0)).clone();
    built.half_rate = half_rate;
    let spec = &mut built.emitters[0];
    spec.lifetime_ticks = life;
    spec.speed_per_tick = (1.0, 0.0);
    spec.direction = Direction::Cone { half_angle: 0.0 };
    spec.render = Render::Streak { from_spawn: false };
    built
}

/// The streak's length and how far its head is from its spawn point, over `draws` ticks.
fn streaks(effect: Effect, draws: usize) -> Vec<(f32, f32)> {
    let effect = Arc::new(effect);
    let mut rng = Rng::new(5);
    let mut system = System::new();
    system.ignite(&effect, Vec3::ZERO, 1.0);
    let mut out = Vec::new();
    for _ in 0..draws {
        system.advance(&effect, DT, Vec3::ZERO, Vec3::Y, &mut rng);
        let particle = system
            .particles
            .iter()
            .find(|p| p.alive())
            .expect("it lives");
        out.push((
            (particle.position - particle.origin).length(),
            particle.position.length(),
        ));
    }
    out
}

fn close(got: &[(f32, f32)], want: &[(f32, f32)]) {
    for (tick, (got, want)) in got.iter().zip(want).enumerate() {
        assert!(
            (got.0 - want.0).abs() < 1e-3 && (got.1 - want.1).abs() < 1e-3,
            "tick {tick}: {got:?} for {want:?}"
        );
    }
}

/// The Missile's lines stand upright on the first frame they are drawn, already off their spawn
/// point, and from the second frame reach two ticks back.
#[test]
fn a_half_rate_streak_has_no_length_for_one_frame_and_then_two_ticks() {
    assert!((TICK_HZ * DT - 1.0).abs() < 1e-5);
    close(
        &streaks(flying(true, (20.0, 0.0)), 5),
        &[(0.0, 1.0), (0.0, 2.0), (2.0, 3.0), (2.0, 4.0), (2.0, 5.0)],
    );
    close(
        &streaks(flying(false, (20.0, 0.0)), 4),
        &[(0.0, 0.0), (1.0, 1.0), (1.0, 2.0), (1.0, 3.0)],
    );
}

fn drawn_ticks(effect: Effect) -> usize {
    let effect = Arc::new(effect);
    let mut rng = Rng::new(5);
    let mut system = System::new();
    system.ignite(&effect, Vec3::ZERO, 1.0);
    (0..40)
        .filter(|_| {
            system.advance(&effect, DT, Vec3::ZERO, Vec3::Y, &mut rng);
            system.alive_count() > 0
        })
        .count()
}

/// The update frees a particle whose life was spent before it began, so one lives in whole
/// frames, and a one-tick life is drawn for one frame.
#[test]
fn a_half_rate_particle_is_drawn_for_every_frame_it_begins_alive() {
    for (life, ticks) in [(1.0, 2), (2.0, 2), (3.0, 4), (4.0, 4), (5.0, 6)] {
        assert_eq!(drawn_ticks(flying(true, (life, 0.0))), ticks, "life {life}");
    }
}

/// `WO_MISSILE_EXPLO`'s `FASTSPARKS` draw their life from `20 +- 172` ticks: those born spent are
/// never drawn and take none of the emitter's cap.
#[test]
fn a_half_rate_particle_born_without_life_is_never_drawn() {
    assert_eq!(drawn_ticks(flying(true, (-3.0, 0.0))), 0);
    assert_eq!(drawn_ticks(flying(false, (-3.0, 0.0))), 1);
    let mut built = flying(true, (20.0, 172.0));
    built.emitters[0].per_emission = (400, 400);
    built.emitters[0].live_cap = 400;
    let effect = Arc::new(built);
    let mut rng = Rng::new(5);
    let mut system = System::new();
    system.ignite(&effect, Vec3::ZERO, 1.0);
    system.advance(&effect, DT, Vec3::ZERO, Vec3::Y, &mut rng);
    let share = system.alive_count() as f32 / 400.0;
    let want = (20.0 + 172.0) / (2.0 * 172.0);
    assert!((share - want).abs() < 0.06, "{share} for {want}");
}

/// The parity the last frame is read from survives a counter at the top of its range.
#[test]
fn a_long_half_rate_life_still_ends_on_a_frame() {
    let mut built = flying(true, (601.0, 0.0));
    built.emitters[0].duration_ticks = 1.0;
    let effect = Arc::new(built);
    let mut rng = Rng::new(5);
    let mut system = System::new();
    system.ignite(&effect, Vec3::ZERO, 1.0);
    let drawn = (0..700)
        .filter(|_| {
            system.advance(&effect, DT, Vec3::ZERO, Vec3::Y, &mut rng);
            system.alive_count() > 0
        })
        .count();
    assert_eq!(drawn, 602);
}

/// The rows of the matrix an effect is spawned through scale its particles' speed, and an
/// instance takes the length its title gives.
#[test]
fn an_effects_own_frame_scale_reaches_the_instance() {
    let mut built = flying(true, (20.0, 0.0));
    built.frame_scale = 0.25;
    close(&streaks(built, 3), &[(0.0, 0.25), (0.0, 0.5), (0.5, 0.75)]);
}

/// `WO_ROCKET_EXPLO`'s `SPARKS`, whose size block the file ends at `0.8 * 0.2` a tenth into the
/// life and never takes below zero. The numbers are 2048's own, one particle of a Rocket's hit
/// read over nine updates on Vita3K, its own scale of `1.0434` taken out: the steep segments are
/// stepped past zero, and the spark is drawn by the size's magnitude.
#[test]
fn a_half_rate_size_steps_once_a_frame_as_2048_reads_live() {
    let keyed = |hi: f32, keys: &[(f32, f32)]| Channel {
        period: 0.0,
        mode: ChannelMode::Keyframed,
        lo: 0.0,
        hi,
        keys: keys.to_vec(),
    };
    let size = keyed(
        0.8,
        &[
            (0.0, 1.0),
            (0.025_641_004, 0.931_507_05),
            (0.035_896_998, 0.842_466_06),
            (0.056_410_003, 0.260_274_02),
            (0.097_436, 0.198_63),
            (1.0, 0.0),
        ],
    );
    let alpha = keyed(
        255.0,
        &[
            (0.0, 1.0),
            (0.602_564_04, 1.0),
            (0.689_744, 0.917_808_06),
            (1.0, 0.0),
        ],
    );
    let still = Channel {
        period: 0.0,
        mode: ChannelMode::Constant,
        lo: 0.0,
        hi: 0.0,
        keys: Vec::new(),
    };
    let mut built = flying(true, (60.0 / 0.898_763, 0.0));
    built.emitters[0].size_steps = SizeSteps::from_blocks([&alpha, &size, &still, &still]);
    let effect = Arc::new(built);
    let mut rng = Rng::new(5);
    let mut system = System::new();
    system.ignite(&effect, Vec3::ZERO, 1.0);
    let mut drawn = Vec::new();
    for _ in 0..18 {
        system.advance(&effect, DT, Vec3::ZERO, Vec3::Y, &mut rng);
        drawn.push(system.particles[0].stepped_size);
    }
    for (update, live) in [
        (2, 0.618),
        (3, -0.0906),
        (5, -0.1337),
        (6, -0.1392),
        (7, -0.1447),
        (9, -0.1557),
    ] {
        for tick in [2 * update - 2, 2 * update - 1] {
            let got = drawn[tick] * 1.0434;
            assert!(
                (got - live).abs() < 2e-3,
                "update {update}, tick {tick}: {got} for {live}"
            );
        }
    }
}
