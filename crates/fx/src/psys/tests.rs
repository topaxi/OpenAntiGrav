//! What [`super`]'s emitter scheduling, particle pool and effect playback are
//! asserted to do.
//!
//! Its own file rather than a `#[cfg(test)]` block at the end of `psys.rs`:
//! the tests are past the 200 lines an inline test module may hold, and
//! `psys.rs` is a baselined file that may shrink but not grow. See
//! `scripts/check-file-size.py`, which is both rules as a gate.

use super::*;
use oag_mesh::mesh::GpuVertex;

pub(super) const DT: f32 = 1.0 / TICK_HZ;

pub(super) fn constant(value: f32) -> Channel {
    Channel {
        period: 0.0,
        mode: ChannelMode::Constant,
        lo: 0.0,
        hi: value,
        keys: Vec::new(),
    }
}

/// One emitter that drops a stationary particle a tick, each living ten
/// ticks - enough to tell "still emitting" from "still fading".
pub(super) fn effect(name: &str, looping: bool, duration_ticks: f32) -> std::sync::Arc<Effect> {
    std::sync::Arc::new(Effect {
        name: name.to_string(),
        emitters: vec![EmitterSpec {
            name: name.to_string(),
            duration_ticks,
            looping,
            interval_ticks: (1, 1),
            per_emission: (1, 1),
            lifetime_ticks: (10.0, 0.0),
            speed_per_tick: (0.0, 0.0),
            direction: Direction::Cone { half_angle: 0.0 },
            drag_per_tick: Vec3::ONE,
            gravity_per_tick2: 0.0,
            turbulence: None,
            live_cap: 100,
            size: constant(1.0),
            alpha: constant(255.0),
            size_repeat: template::Repeat::NONE,
            alpha_repeat: template::Repeat::NONE,
            colour_divisor: ColourScale::Full.divisor(),
            palette: Box::new([[1.0; 4]; 256]),
            colour_mode: ColourMode::RandomEntry,
            authored_colour_mode: 2,
            render: Render::Billboard,
            draw_class: guard::DrawClass::Square,
            streak: StreakDraw::Procedural,
            blend: Blend::Additive,
            distort_strength: 0.0,
            colour_scale: 1.0,
            near_cap: None,
            authored_frame_range: None,
            frame_range: None,
            authored_size_ramp: None,
            size_ramp: None,
            authored_size_steps: None,
            size_steps: None,
            particle_child: None,
            death_child: None,
            spawn_probability: 1.0,
            velocity_inherit: 0.0,
            spawn: Spawn::Point,
            emission_scale: constant(1.0),
            extent_animation: None,
            playback: playback::Playback::default(),
            sprite: None,
            atlas: Atlas::SINGLE,
            frames: FrameAdvance::Still,
            sheet_rect: None,
            short_run: false,
            under_alpha: false,
            shader: None,
            world_space: false,
            template: false,
            rotation: None,
        }],
        roots: vec![0],
        field: None,
        view_depth: 0.0,
        near: None,
        psp_clip: false,
        pool: None,
        rides_owner_frame: true,
        frame_scale: 1.0,
        half_rate: false,
        ends_whole: false,
        skipped_templates: 0,
    })
}

pub(super) fn run(system: &mut System, effect: &Effect, ticks: usize, rng: &mut Rng) {
    for _ in 0..ticks {
        system.advance(effect, DT, Vec3::ZERO, Vec3::Y, rng);
    }
}

/// The rocket flare's case: an authored duration far shorter than the
/// flight it has to cover, which the `LOOPING` flag says to ignore.
#[test]
fn a_looping_emitter_outlives_its_authored_duration() {
    let mut rng = Rng::new(1);
    let brief = effect("brief", false, 10.0);
    let forever = effect("forever", true, 10.0);

    let mut one_shot = System::new();
    one_shot.ignite(&brief, Vec3::ZERO, 1.0);
    run(&mut one_shot, &brief, 200, &mut rng);
    assert!(!one_shot.is_running(), "a 10-tick emitter ran for 200");

    let mut looping = System::new();
    looping.ignite(&forever, Vec3::ZERO, 1.0);
    run(&mut looping, &forever, 200, &mut rng);
    assert!(
        looping.is_running() && looping.alive_count() > 0,
        "a looping emitter stopped at its authored duration"
    );
}

#[test]
fn stopping_leaves_the_live_particles_to_finish() {
    let mut rng = Rng::new(2);
    let forever = effect("forever", true, 10.0);
    let mut system = System::new();
    system.ignite(&forever, Vec3::ZERO, 1.0);
    run(&mut system, &forever, 30, &mut rng);
    assert!(system.alive_count() > 0);

    system.stop();
    // One tick later the emitters are silent but the particles are not.
    run(&mut system, &forever, 1, &mut rng);
    assert!(system.alive_count() > 0, "stop() killed the live particles");
    // A lifetime later there is nothing left and nothing making more.
    run(&mut system, &forever, 12, &mut rng);
    assert_eq!(system.alive_count(), 0);
    assert!(!system.is_running());
}

#[test]
fn attach_keeps_instances_free_for_bursts() {
    let mut stage = Stage::new();
    let forever = effect("forever", true, 10.0);
    let mut attached = Vec::new();
    while let Some(handle) = stage.attach(&forever, Vec3::ZERO, 1.0) {
        attached.push(handle);
    }
    assert_eq!(attached.len(), MAX_INSTANCES - RESERVED_FOR_BURSTS);
    assert!(
        stage.play(&forever, Vec3::ZERO, 1.0).is_some(),
        "a burst had nowhere to play with the reserve in place"
    );
}

/// The failure this guards is invisible rather than loud: a recycled
/// flare would leave a rocket with no glow while another rocket's glow
/// jumped to it.
#[test]
fn a_burst_never_recycles_an_attached_instance() {
    let mut stage = Stage::new();
    let forever = effect("forever", true, 10.0);
    let burst = effect("burst", false, 4.0);
    let attached: Vec<_> = std::iter::from_fn(|| stage.attach(&forever, Vec3::ZERO, 1.0)).collect();

    for _ in 0..MAX_INSTANCES * 2 {
        assert!(stage.play(&burst, Vec3::ZERO, 1.0).is_some());
    }
    for handle in attached {
        assert!(
            stage.is_playing(handle),
            "a burst evicted an attached flare"
        );
    }
}

/// A mod's surface is one quad, the fewest particles in a pool a title's sparks have filled, so
/// a plain burst would take its slot on the next tick (Omega's grid: all 32 were
/// `WO_TRAIL_HITSHIP`, and the surface drew on no frame).
#[test]
fn a_full_pool_of_bursts_leaves_a_held_surface_standing() {
    let mut stage = Stage::new();
    let burst = effect("burst", false, 4.0);
    let surface = effect("surface", false, 1.0);
    let standing = |stage: &Stage| {
        stage
            .instances
            .iter()
            .filter(|instance| {
                instance
                    .effect
                    .as_ref()
                    .is_some_and(|e| e.name == "surface")
            })
            .count()
    };
    for _ in 0..MAX_INSTANCES {
        stage.play(&burst, Vec3::ZERO, 1.0);
    }
    assert!(stage.play_held(&surface, Vec3::ZERO, 1.0).is_some());
    for _ in 0..MAX_INSTANCES * 2 {
        assert!(stage.play(&burst, Vec3::ZERO, 1.0).is_some());
    }
    assert_eq!(standing(&stage), 1, "a burst took the surface's slot");

    // The cap: bursts always have the rest of the pool.
    for _ in 0..MAX_HELD * 2 {
        stage.play_held(&surface, Vec3::ZERO, 1.0);
    }
    for _ in 0..MAX_INSTANCES * 2 {
        stage.play(&burst, Vec3::ZERO, 1.0);
    }
    assert_eq!(standing(&stage), MAX_HELD);
}

#[test]
fn a_handle_kept_past_detach_moves_nothing() {
    let mut stage = Stage::new();
    let forever = effect("forever", true, 10.0);
    let mut rng = Rng::new(3);

    let stale = stage.attach(&forever, Vec3::ZERO, 1.0).expect("attach");
    stage.detach(stale);
    assert!(
        !stage.is_playing(stale),
        "a detached handle still owns a slot"
    );

    // Let the detached instance's particles finish so the slot frees,
    // then hand it to someone else.
    for _ in 0..16 {
        stage.advance(DT, &mut rng);
    }
    let fresh = stage.attach(&forever, Vec3::ONE, 1.0).expect("re-attach");
    stage.follow(stale, Vec3::splat(100.0));
    stage.advance(DT, &mut rng);
    assert!(stage.is_playing(fresh));
    let (additive, _) = stage.vertices(Vec3::X, Vec3::Y);
    assert!(
        additive.iter().all(|vertex| vertex.position[0] < 50.0),
        "a stale handle dragged the instance that took its slot"
    );
}

#[test]
fn a_library_keeps_load_order_and_replaces_by_name() {
    let mut library = Library::new();
    assert!(library.is_empty());
    library.insert("a", (*effect("a", false, 1.0)).clone());
    library.insert("b", (*effect("b", false, 1.0)).clone());
    library.insert("a", (*effect("a2", false, 1.0)).clone());
    assert_eq!(library.len(), 2);
    assert_eq!(library.names().collect::<Vec<_>>(), ["a", "b"]);
    assert_eq!(library.get("a").expect("a").name, "a2");
    assert!(library.get("missing").is_none());
}

#[test]
fn the_effect_path_is_the_one_the_original_builds() {
    assert_eq!(
        effect_path("WO_ROCKET_EXPLO"),
        r"Data\Psys\WO_ROCKET_EXPLO.POB"
    );
}

/// Finding R1's guard: a hand-built emitter with a zero interval emits, and
/// **returns**.
///
/// `Effect::parse` clamps the interval to at least 1, so no disc asset can
/// produce this - but `EmitterSpec` is a `pub` struct with `pub` fields, and
/// before the clamp at the use site this spun for ever inside one `step` call
/// and hung the frame. A test that hangs is a worse failure than one that
/// fails, which is why the clamp is at the use site rather than only a doc
/// promise.
#[test]
fn a_zero_interval_emitter_does_not_spin() {
    let mut effect = (*effect("zero", true, 100.0)).clone();
    effect.emitters[0].interval_ticks = (0, 0);

    let mut rng = Rng::new(1);
    let mut system = System::new();
    system.ignite(&effect, Vec3::ZERO, 1.0);
    run(&mut system, &effect, 10, &mut rng);
    assert!(
        system.alive_count() > 0,
        "a zero interval should emit, not go silent"
    );
}

/// The HD capture that drew no absorb burst: a stage kept busy by running
/// one-shot bursts refuses [`Stage::attach`], and a riding burst must still
/// get a slot - by recycling a burst, never an attached instance.
#[test]
fn a_riding_burst_plays_on_a_stage_too_busy_to_attach() {
    let mut stage = Stage::new();
    let burst = effect("burst", false, 4.0);
    let forever = effect("forever", true, 10.0);
    let flare = stage.attach(&forever, Vec3::ZERO, 1.0).expect("attach");
    for _ in 0..MAX_INSTANCES {
        assert!(stage.play(&burst, Vec3::ZERO, 1.0).is_some());
    }
    assert!(
        stage.attach(&forever, Vec3::ZERO, 1.0).is_none(),
        "the fixture is meant to leave the stage too busy to attach"
    );
    let riding = stage
        .play_riding(&burst, Vec3::ZERO, 1.0)
        .expect("a riding burst was refused");
    assert!(stage.is_playing(riding) && stage.is_emitting(riding));
    stage.follow(riding, Vec3::X);
    assert!(stage.is_playing(flare), "the riding burst evicted a flare");
    stage.detach(riding);
    assert!(!stage.is_playing(riding));
}

/// An attached instance emits about the `up` [`Stage::orient`] gave it,
/// not world `+Y` - the Rocket's flare, whose frame's `+Y` is the flight
/// path. A zero-width cone at unit speed puts every particle on that axis.
#[test]
fn an_oriented_instance_emits_along_its_own_up() {
    let mut rng = Rng::new(4);
    let mut spec = (*effect("aimed", true, 10.0)).clone();
    spec.emitters[0].speed_per_tick = (1.0, 0.0);
    let aimed = std::sync::Arc::new(spec);
    let mut stage = Stage::new();
    let handle = stage.attach(&aimed, Vec3::ZERO, 1.0).expect("attach");
    stage.orient(handle, Vec3::X);
    for _ in 0..8 {
        stage.advance(DT, &mut rng);
    }
    let (additive, _) = stage.vertices(Vec3::Z, Vec3::Y);
    assert!(!additive.is_empty(), "nothing was emitted");
    let n = additive.len() as f32;
    let centre = additive
        .iter()
        .fold(Vec3::ZERO, |sum, v| sum + Vec3::from_array(v.position))
        / n;
    assert!(
        centre.x > 1.0,
        "particles did not travel along +X: {centre:?}"
    );
    assert!(
        centre.y.abs() < 0.5,
        "particles drifted along world up: {centre:?}"
    );
}

/// A held surface takes the `up` it is given (`Fired::OwnAt`'s, the road's own): `orient` is
/// for attached instances and did nothing for it, so a banked road's portal stood square to
/// world up. A plain `play` is left to `orient` as ever, which still ignores it.
#[test]
fn a_held_surface_takes_its_orientation() {
    let mut rng = Rng::new(5);
    let mut spec = (*effect("aimed", true, 10.0)).clone();
    spec.emitters[0].speed_per_tick = (1.0, 0.0);
    let aimed = std::sync::Arc::new(spec);
    let emitted_along_x = |stage: &mut Stage, rng: &mut Rng| {
        for _ in 0..8 {
            stage.advance(DT, rng);
        }
        let (additive, _) = stage.vertices(Vec3::Z, Vec3::Y);
        assert!(!additive.is_empty(), "nothing was emitted");
        let centre = additive
            .iter()
            .fold(Vec3::ZERO, |sum, v| sum + Vec3::from_array(v.position))
            / additive.len() as f32;
        centre.x > 1.0 && centre.y.abs() < 0.5
    };
    let mut stage = Stage::new();
    let held = stage.play_held(&aimed, Vec3::ZERO, 1.0).expect("play_held");
    stage.orient_surface(held, Vec3::X);
    assert!(emitted_along_x(&mut stage, &mut rng), "a held surface");

    let mut stage = Stage::new();
    let burst = stage.play(&aimed, Vec3::ZERO, 1.0).expect("play");
    stage.orient(burst, Vec3::X);
    assert!(
        !emitted_along_x(&mut stage, &mut rng),
        "orient is still attached-only"
    );
}

/// A mod's `fire-effect` burst takes the direction its file's `axis` names: `play` then
/// `orient` left it on world up, since `orient` addresses attached instances alone.
#[test]
fn a_fired_mod_effect_takes_the_axis_its_file_declares() {
    use parametric::Axis;
    let mut spec = (*effect("sputter", true, 10.0)).clone();
    spec.emitters[0].speed_per_tick = (1.0, 0.0);
    let aimed = std::sync::Arc::new(spec);
    let centre_of = |stage: &mut Stage, rng: &mut Rng| {
        for _ in 0..8 {
            stage.advance(DT, rng);
        }
        let (additive, _) = stage.vertices(Vec3::Z, Vec3::Y);
        assert!(!additive.is_empty(), "nothing was emitted");
        additive
            .iter()
            .fold(Vec3::ZERO, |sum, v| sum + Vec3::from_array(v.position))
            / additive.len() as f32
    };
    let mut rng = Rng::new(5);
    for (axis, along) in [(Axis::Rear, Vec3::X), (Axis::Up, Vec3::Z)] {
        let mut stage = Stage::new();
        stage
            .play_aimed(&aimed, Vec3::ZERO, axis, Vec3::X, Vec3::Z)
            .expect("play_aimed");
        let centre = centre_of(&mut stage, &mut rng);
        assert!(centre.dot(along) > 1.0, "{axis:?}: {centre:?}");
        assert!(
            (centre - along * centre.dot(along)).length() < 0.5,
            "{axis:?} drifted off its axis: {centre:?}"
        );
    }

    let mut stage = Stage::new();
    let title = stage.play(&aimed, Vec3::ZERO, 1.0).expect("play");
    stage.orient(title, Vec3::X);
    let centre = centre_of(&mut stage, &mut rng);
    assert!(centre.x.abs() < 0.5, "a title burst stays on its own up");
}

/// One live streak particle, head at `position` and tail at `origin`.
fn streak_particle(position: Vec3, origin: Vec3) -> Particle {
    Particle {
        position,
        origin,
        life: 1.0,
        max_life: 1.0,
        ..Particle::DEAD
    }
}

/// A streak spec drawn as `draw` off a sprite placed at `rect`.
fn streak_spec(draw: StreakDraw, rect: Option<[f32; 4]>) -> EmitterSpec {
    let mut spec = effect("streak", false, 10.0).emitters[0].clone();
    spec.render = Render::Streak { from_spawn: false };
    spec.streak = draw;
    spec.sheet_rect = rect;
    spec
}

/// [`streak::quad_of`]'s quad with its moves, as the desktop's list takes it.
pub(super) fn extend_streak(
    out: &mut Vec<GpuVertex>,
    spec: &EmitterSpec,
    particle: &Particle,
    half: f32,
    rgba: [f32; 4],
    axes: (Vec3, Vec3),
    view: Option<&guard::GuardBand>,
) {
    let mut quad = streak::quad_of(spec, particle, half, rgba, axes, view);
    quad.shift = streak::moves(spec, particle, &quad.at);
    out.put(&quad, Kept::Both);
}

fn streak_vertices(spec: &EmitterSpec, particle: &Particle) -> Vec<GpuVertex> {
    let mut out = Vec::new();
    extend_streak(
        &mut out,
        spec,
        particle,
        1.0,
        [1.0; 4],
        (Vec3::X, Vec3::Y),
        None,
    );
    out
}

/// `FUN_08917c7c` scales both ends onto the mean of their depths before it builds the
/// bar, so the strip is one plane and each end keeps its screen point
/// (`particle-system.md`, "`FUN_08917c7c`"; the `WO_REPULSER` dump's four corners share
/// one depth, `-12.125`).
#[test]
fn a_pool_bar_is_built_at_the_mean_depth_of_its_ends_when_the_eye_is_known() {
    let spec = streak_spec(StreakDraw::Bar { aspect: 1.0 }, Some([0.0, 0.0, 1.0, 1.0]));
    let particle = streak_particle(Vec3::new(0.0, 0.0, -10.0), Vec3::new(10.0, 0.0, -20.0));
    let view = guard::GuardBand {
        eye: Vec3::ZERO,
        right: Vec3::X,
        up: Vec3::Y,
        forward: Vec3::NEG_Z,
    };
    let mut out = Vec::new();
    extend_streak(
        &mut out,
        &spec,
        &particle,
        1.0,
        [1.0; 4],
        (Vec3::X, Vec3::Y),
        Some(&view),
    );
    assert_eq!(out.len(), 6);
    assert!(
        out.iter().all(|v| (v.position[2] + 15.0).abs() < 1e-4),
        "one depth, the mean -15: {:?}",
        out.iter().map(|v| v.position[2]).collect::<Vec<_>>()
    );
    // The origin's screen point (10 / 20) is kept: x 7.5 at depth 15, plus the cap and half.
    let max_x = out.iter().map(|v| v.position[0]).fold(f32::MIN, f32::max);
    assert!((max_x - 8.5).abs() < 1e-3, "{max_x}");
}

fn eye_at_origin() -> guard::GuardBand {
    guard::GuardBand {
        eye: Vec3::ZERO,
        right: Vec3::X,
        up: Vec3::Y,
        forward: Vec3::NEG_Z,
    }
}

fn streak_vertices_seen(spec: &EmitterSpec, particle: &Particle) -> Vec<GpuVertex> {
    let mut out = Vec::new();
    extend_streak(
        &mut out,
        spec,
        particle,
        1.0,
        [1.0; 4],
        (Vec3::X, Vec3::Y),
        Some(&eye_at_origin()),
    );
    out
}

/// HD's class 6 (render mode 5, `engine-trail.md`, "The class-6 draw law"): both ends go onto
/// the farther view depth, where Pulse's pool bar takes the mean. The bar is `2 size` wide and
/// reaches `aspect * size` past each end. `WO_TRAIL_HITSHIP`'s first emitter has no sprite, so
/// this holds with none placed: the corners are the bar's, the shading the procedural profile.
#[test]
fn hd_class_6_bar_is_built_at_the_farther_depth_with_no_sprite() {
    let spec = streak_spec(StreakDraw::FarBar { aspect: 2.0 }, None);
    let particle = streak_particle(Vec3::new(0.0, 0.0, -10.0), Vec3::new(10.0, 0.0, -20.0));
    let out = streak_vertices_seen(&spec, &particle);
    assert_eq!(out.len(), 6);
    assert!(
        out.iter().all(|v| (v.position[2] + 20.0).abs() < 1e-4),
        "one depth, the farther -20: {:?}",
        out.iter().map(|v| v.position[2]).collect::<Vec<_>>()
    );
    // The position's screen point is kept (x 0); the origin is already at -20 (x 10). The
    // bar reaches 2 * size past each end.
    let mut xs: Vec<f32> = out.iter().map(|v| v.position[0]).collect();
    xs.sort_by(f32::total_cmp);
    xs.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
    assert_eq!(xs.len(), 2, "{xs:?}");
    assert!(
        (xs[0] + 2.0).abs() < 1e-4 && (xs[1] - 12.0).abs() < 1e-4,
        "{xs:?}"
    );
    assert!(
        out.iter().all(|v| (v.position[1].abs() - 1.0).abs() < 1e-4),
        "2 size wide"
    );
    assert!(
        out.iter().all(|v| v.normal[0] == 0.0),
        "no sprite: the procedural profile shades it"
    );
}

/// With a sprite placed the same bar samples its cell, as Pulse's does.
#[test]
fn hd_class_6_bar_samples_its_sprite_when_one_is_placed() {
    let spec = streak_spec(
        StreakDraw::FarBar { aspect: 1.0 },
        Some([0.0, 0.0, 1.0, 1.0]),
    );
    let particle = streak_particle(Vec3::new(0.0, 0.0, -10.0), Vec3::new(10.0, 0.0, -20.0));
    let out = streak_vertices_seen(&spec, &particle);
    assert_eq!(out.len(), 6);
    assert!(out.iter().all(|v| v.normal[0] == 1.0), "samples the sheet");
    assert!(out.iter().all(|v| (v.position[2] + 20.0).abs() < 1e-4));
}

/// Pulse's pool bar keeps the mean depth beside HD's farther one.
#[test]
fn pulses_pool_bar_and_hds_bar_differ_only_in_depth() {
    let particle = streak_particle(Vec3::new(0.0, 0.0, -10.0), Vec3::new(10.0, 0.0, -20.0));
    let rect = Some([0.0, 0.0, 1.0, 1.0]);
    let depth = |draw| streak_vertices_seen(&streak_spec(draw, rect), &particle)[0].position[2];
    assert!((depth(StreakDraw::Bar { aspect: 1.0 }) + 15.0).abs() < 1e-4);
    assert!((depth(StreakDraw::FarBar { aspect: 1.0 }) + 20.0).abs() < 1e-4);
}

/// The far bar is opted into per effect: `without_pulse_psp_draw` still turns every
/// streak procedural, and the far-bar variant of it keeps only class 6.
#[test]
fn only_the_far_bar_reset_keeps_class_6_and_never_class_7() {
    let base = || {
        let mut effect = (*effect("hd", false, 10.0)).clone();
        let spec = effect.emitters[0].clone();
        effect.emitters = vec![spec.clone(), spec.clone(), spec];
        effect.emitters[0].streak = StreakDraw::Bar { aspect: 1.0 };
        effect.emitters[1].streak = StreakDraw::Capped { aspect: 4.0 };
        effect.emitters[2].streak = StreakDraw::Wedge;
        effect
    };
    let mut plain = base();
    plain.without_pulse_psp_draw();
    assert!(
        plain
            .emitters
            .iter()
            .all(|e| e.streak == StreakDraw::Procedural)
    );
    let mut kept = base();
    kept.without_pulse_psp_draw_but(streak::Kept::bar(streak::KeptBar::Far));
    let draws: Vec<StreakDraw> = kept.emitters.iter().map(|e| e.streak).collect();
    assert_eq!(
        draws,
        [
            StreakDraw::FarBar { aspect: 1.0 },
            StreakDraw::Procedural,
            StreakDraw::Procedural
        ]
    );
}

/// The pool bar is the other opt-in: it keeps class 6 as [`StreakDraw::Bar`] (the mean-depth rectangle
/// Pulse's and Pure's PSP engines build), and the wedge and the capped bar still go procedural.
#[test]
fn only_the_pool_bar_reset_keeps_class_6_as_the_mean_depth_bar() {
    let mut effect = (*effect("pure", false, 10.0)).clone();
    let spec = effect.emitters[0].clone();
    effect.emitters = vec![spec.clone(), spec.clone(), spec];
    effect.emitters[0].streak = StreakDraw::Bar { aspect: 0.5 };
    effect.emitters[1].streak = StreakDraw::Capped { aspect: 4.0 };
    effect.emitters[2].streak = StreakDraw::Wedge;
    effect.without_pulse_psp_draw_but(streak::Kept::bar(streak::KeptBar::Mean));
    let draws: Vec<StreakDraw> = effect.emitters.iter().map(|e| e.streak).collect();
    assert_eq!(
        draws,
        [
            StreakDraw::Bar { aspect: 0.5 },
            StreakDraw::Procedural,
            StreakDraw::Procedural
        ]
    );
}

/// The capped bar is its own opt-in: `Kept::capped` keeps class 7 and nothing else, with or without a class-6 bar
/// beside it, and the wedge still goes procedural.
#[test]
fn only_the_capped_reset_keeps_class_7() {
    let base = || {
        let mut effect = (*effect("hd", false, 10.0)).clone();
        let spec = effect.emitters[0].clone();
        effect.emitters = vec![spec.clone(), spec.clone(), spec];
        effect.emitters[0].streak = StreakDraw::Bar { aspect: 1.0 };
        effect.emitters[1].streak = StreakDraw::Capped { aspect: 4.0 };
        effect.emitters[2].streak = StreakDraw::Wedge;
        effect
    };
    let mut capped = base();
    capped.without_pulse_psp_draw_but(streak::Kept {
        capped: true,
        ..streak::Kept::NONE
    });
    let draws: Vec<StreakDraw> = capped.emitters.iter().map(|e| e.streak).collect();
    assert_eq!(
        draws,
        [
            StreakDraw::Procedural,
            StreakDraw::Capped { aspect: 4.0 },
            StreakDraw::Procedural
        ]
    );
    let mut both = base();
    both.without_pulse_psp_draw_but(streak::Kept {
        bar: streak::KeptBar::Far,
        capped: true,
        ..streak::Kept::NONE
    });
    let draws: Vec<StreakDraw> = both.emitters.iter().map(|e| e.streak).collect();
    assert_eq!(
        draws,
        [
            StreakDraw::FarBar { aspect: 1.0 },
            StreakDraw::Capped { aspect: 4.0 },
            StreakDraw::Procedural
        ]
    );
}

/// The templates are the third opt-in: a listed effect keeps a template emitting and rolling, an unlisted
/// one mutes it and takes its rotation, and the listing never reaches an emitter's own rotation.
#[test]
fn only_the_kept_templates_reset_keeps_templates_emitting_and_rolling() {
    let base = || {
        let mut effect = (*effect("pure", false, 10.0)).clone();
        let spec = effect.emitters[0].clone();
        effect.emitters = vec![spec.clone(), spec];
        effect.emitters[0].rotation = Some(roll::Rotation::emitter(1.0, constant(1.0), 0));
        effect.emitters[1].template = true;
        effect.emitters[1].per_emission = (3, 3);
        effect.emitters[1].rotation = Some(roll::Rotation::emitter(1.7, constant(1.0), 0));
        effect
    };
    let mut muted = base();
    muted.without_pulse_psp_draw();
    assert_eq!(muted.emitters[1].per_emission, (0, 0));
    assert!(muted.emitters.iter().all(|e| e.rotation.is_none()));

    let mut kept = base();
    kept.without_pulse_psp_draw_but(streak::Kept {
        flipbooks: false,
        size_ramps: false,
        stepped_size: false,
        rolled_quads: false,
        bar: streak::KeptBar::No,
        templates: true,
        capped: false,
    });
    assert_eq!(kept.emitters[1].per_emission, (3, 3));
    assert!(kept.emitters[1].rotation.is_some());
    assert!(
        kept.emitters[0].rotation.is_none(),
        "an emitter's own particle stays unrotated"
    );
}

/// `kColourScale` (`+0xc84`) is applied to HD's bar alone, as the authored colour times
/// `scale^(1/2.2)`, which our 2.2 decode turns back into `scale` in linear light.
#[test]
fn only_the_far_bar_takes_the_colour_scale() {
    let gain = StreakDraw::FarBar { aspect: 1.0 }.colour_gain(0.7);
    assert!((gain - 0.7_f32.powf(1.0 / 2.2)).abs() < 1e-6);
    assert!((gain.powf(2.2) - 0.7).abs() < 1e-5);
    for draw in [
        StreakDraw::Procedural,
        StreakDraw::Bar { aspect: 1.0 },
        StreakDraw::Wedge,
        StreakDraw::Capped { aspect: 4.0 },
    ] {
        assert_eq!(draw.colour_gain(0.7), 1.0);
    }
}

/// The gain reaches the vertices a playing far-bar streak builds, and a plain streak off the
/// same emitter keeps its authored colour.
#[test]
fn a_playing_far_bar_streak_is_drawn_at_its_colour_scale() {
    let drawn = |draw| {
        let mut spec = effect("hit", false, 10.0).emitters[0].clone();
        spec.render = Render::Streak { from_spawn: false };
        spec.streak = draw;
        spec.colour_scale = 0.5;
        let mut effect = (*effect("hit", false, 10.0)).clone();
        effect.emitters = vec![spec];
        let effect = std::sync::Arc::new(effect);
        let mut system = System::new();
        system.ignite(&effect, Vec3::ZERO, 1.0);
        run(&mut system, &effect, 3, &mut Rng::new(1));
        let (additive, _) = system.vertices(&effect, Vec3::X, Vec3::Y);
        assert!(!additive.is_empty());
        additive[0].colour[0]
    };
    assert!((drawn(StreakDraw::FarBar { aspect: 1.0 }) - 0.5_f32.powf(1.0 / 2.2)).abs() < 1e-5);
    assert_eq!(drawn(StreakDraw::Procedural), 1.0);
}

/// `ParticleSystem_DrawStreak`'s third vertex sits by the particle, not
/// its tail (`0x08916ba0`), so class 6 is a wedge: a head at the particle
/// and one vertex out past the tail.
#[test]
fn a_class_6_streak_is_a_wedge_off_its_own_sprite() {
    let spec = streak_spec(StreakDraw::Wedge, Some([0.0, 0.0, 1.0, 1.0]));
    let out = streak_vertices(&spec, &streak_particle(Vec3::ZERO, Vec3::X * 10.0));
    assert_eq!(out.len(), 6);
    let xs: Vec<f32> = out.iter().map(|v| v.position[0]).collect();
    // The head's `position -+ cap` at x = -1 and 1; the last vertex at the
    // tail plus a cap, x = 11. Nothing sits at the tail itself.
    assert!(xs.iter().all(|x| [-1.0, 1.0, 11.0].contains(x)), "{xs:?}");
    assert_eq!(xs.iter().filter(|&&x| x == 11.0).count(), 1);
    assert!(out.iter().all(|v| v.normal[0] == 1.0), "samples the sheet");
}

/// An emitter's own class 6 (`0x08917c7c`) is a rectangle from end to end: two
/// corners past each end by `aspect * size`, `size` either side.
#[test]
fn a_class_6_pool_streak_is_a_bar_capped_by_its_aspect() {
    let spec = streak_spec(StreakDraw::Bar { aspect: 3.0 }, Some([0.0, 0.0, 1.0, 1.0]));
    let out = streak_vertices(&spec, &streak_particle(Vec3::ZERO, Vec3::X * 10.0));
    assert_eq!(out.len(), 6);
    let mut xs: Vec<f32> = out.iter().map(|v| v.position[0]).collect();
    xs.sort_by(f32::total_cmp);
    xs.dedup();
    assert_eq!(xs, [-3.0, 13.0], "two corners at each end, capped by 3");
    let ys: Vec<f32> = out.iter().map(|v| v.position[1].abs()).collect();
    assert!(ys.iter().all(|y| (y - 1.0).abs() < 1e-6), "{ys:?}");
}

/// A bar that has not moved is `2 size` across and `2 aspect size` tall:
/// `WO_REPULSER`'s `0.05` draws a sliver, not a square.
#[test]
fn a_still_class_6_pool_streak_is_a_horizontal_sliver() {
    let spec = streak_spec(StreakDraw::Bar { aspect: 0.05 }, Some([0.0, 0.0, 1.0, 1.0]));
    let out = streak_vertices(&spec, &streak_particle(Vec3::ZERO, Vec3::ZERO));
    let span = |axis: usize| {
        let values = out.iter().map(|v| v.position[axis]);
        values.clone().fold(f32::MIN, f32::max) - values.fold(f32::MAX, f32::min)
    };
    assert!((span(0) - 2.0).abs() < 1e-5, "{}", span(0));
    assert!((span(1) - 0.1).abs() < 1e-5, "{}", span(1));
}

/// A template's class 6 stays the wedge.
#[test]
fn a_template_class_6_is_the_wedge() {
    assert_eq!(
        StreakDraw::of(Some(6), 0.05).for_template(),
        StreakDraw::Wedge
    );
    assert_eq!(
        StreakDraw::of(Some(6), 0.05),
        StreakDraw::Bar { aspect: 0.05 }
    );
}

/// `ParticleSystem_DrawCappedStreak` is a bar from one cap to the other;
/// it rides one quad whose along-coordinate the shader folds into `v`.
#[test]
fn a_class_7_streak_is_one_bar_with_its_cap_share() {
    let spec = streak_spec(
        StreakDraw::Capped { aspect: 1.0 },
        Some([0.0, 0.0, 1.0, 1.0]),
    );
    let out = streak_vertices(&spec, &streak_particle(Vec3::ZERO, Vec3::X * 8.0));
    assert_eq!(out.len(), 6);
    for vertex in &out {
        assert_eq!(vertex.normal[0], 2.0);
        // Each cap is `half` of `length + 2 * half`: 1 of 10.
        assert!((vertex.lit - 0.1).abs() < 1e-6);
        let (x, s) = (vertex.position[0], vertex.texcoord[1]);
        assert!((x == -1.0 && s == 0.0) || (x == 9.0 && s == 1.0), "{x} {s}");
    }
}

/// Each cap is `size * aspect` long (`engine-trail.md`, "The law"), and the
/// shader's fold gets the cap's share of that longer span.
#[test]
fn a_class_7_cap_is_aspect_times_size_long() {
    let spec = streak_spec(
        StreakDraw::Capped { aspect: 4.0 },
        Some([0.0, 0.0, 1.0, 1.0]),
    );
    let out = streak_vertices(&spec, &streak_particle(Vec3::ZERO, Vec3::X * 8.0));
    for vertex in &out {
        assert!((vertex.lit - 0.25).abs() < 1e-6, "{}", vertex.lit);
        let (x, s) = (vertex.position[0], vertex.texcoord[1]);
        assert!(
            (x == -4.0 && s == 0.0) || (x == 12.0 && s == 1.0),
            "{x} {s}"
        );
        assert!((vertex.position[1].abs() - 1.0).abs() < 1e-6);
    }
}

/// A template's class 7 does not take the record's aspect, and an aspect of 0
/// still leaves the shader a share to divide by.
#[test]
fn a_capped_template_keeps_a_cap_of_one_size_and_a_flat_cap_has_a_share() {
    assert_eq!(
        StreakDraw::of(Some(7), 4.0).for_template(),
        StreakDraw::Capped { aspect: 1.0 }
    );
    let spec = streak_spec(
        StreakDraw::Capped { aspect: 0.0 },
        Some([0.0, 0.0, 1.0, 1.0]),
    );
    let out = streak_vertices(&spec, &streak_particle(Vec3::ZERO, Vec3::X * 8.0));
    assert!(out.iter().all(|v| v.lit > 0.0));
}

/// Every source but Pulse on the PSP keeps the procedural rectangle, byte
/// for byte, sprite or not.
#[test]
fn a_procedural_streak_ignores_a_placed_sprite() {
    let particle = streak_particle(Vec3::ZERO, Vec3::X * 4.0);
    let rect = Some([0.0, 0.0, 1.0, 1.0]);
    let sampled = streak_vertices(&streak_spec(StreakDraw::Procedural, rect), &particle);
    let plain = streak_vertices(&streak_spec(StreakDraw::Wedge, None), &particle);
    let bytes = |v: &[GpuVertex]| bytemuck::cast_slice::<_, u8>(v).to_vec();
    assert_eq!(bytes(&sampled), bytes(&plain));
    assert!(sampled.iter().all(|v| v.normal[0] == 0.0));
}

/// `ParticleSystem_UpdateParticles` grows the frame by the rate times the
/// tick, wraps once at `frames - 0.01`, and draws the floor.
#[test]
fn a_rated_frame_walks_the_atlas_and_wraps() {
    let advance = FrameAdvance::Rate(constant(0.5));
    let mut particle = Particle::DEAD;
    let mut drawn = Vec::new();
    for _ in 0..9 {
        advance.step(&mut particle, 0.0, 0.0, 1.0, 4, None);
        drawn.push(particle.frame);
    }
    // 0.5, 1.0, ... 3.5, then 4.0 - 3.99 = 0.01, then 0.51.
    assert_eq!(drawn, [0, 1, 1, 2, 2, 3, 3, 0, 0]);
}

/// Under flag `0x40` the frame is the particle's age times `frames - 0.02`,
/// whatever it was before.
#[test]
fn an_over_life_frame_follows_the_age() {
    let mut particle = Particle {
        frame_at: 3.0,
        ..Particle::DEAD
    };
    FrameAdvance::OverLife.step(&mut particle, 0.0, 0.5, 1.0, 16, None);
    assert_eq!(particle.frame, 7);
    assert!((particle.frame_at - 7.99).abs() < 1e-5);
    FrameAdvance::Still.step(&mut particle, 0.5, 0.9, 1.0, 16, None);
    assert_eq!(particle.frame, 7, "a still frame never moves");
}

/// Past the hold's second frame the frame is set to its first and stays, before the wrap;
/// a `(0, 0)` hold is none.
#[test]
fn a_held_frame_stays_on_the_last_cell() {
    let advance = FrameAdvance::Rate(constant(2.0));
    let walk = |hold| {
        let mut particle = Particle {
            frame_at: 58.0,
            ..Particle::DEAD
        };
        let mut drawn = Vec::new();
        for _ in 0..5 {
            advance.step(&mut particle, 0.0, 0.0, 1.0, 64, hold);
            drawn.push(particle.frame);
        }
        drawn
    };
    assert_eq!(walk(Some((63, 63))), [60, 62, 63, 63, 63]);
    assert_eq!(walk(Some((0, 0))), [60, 62, 0, 2, 4]);
}

/// A spawn range bounds the random frame, `(0, 0)` leaves the whole grid, and without the
/// random-frame flag the range's first frame is the spawn frame.
#[test]
fn a_spawn_range_bounds_the_spawn_frame() {
    let mut spec = effect("range", false, 1.0).emitters[0].clone();
    spec.sheet_rect = Some([0.0, 0.0, 1.0, 1.0]);
    spec.atlas = sprite::Atlas {
        columns: 8,
        rows: 8,
        random_frame: true,
        sheet_side: 4096,
    };
    let spawned = |spec: &EmitterSpec| {
        let mut rng = oag_core::Rng::new(7);
        (0..400)
            .map(|_| spec.random_frame(&mut rng))
            .collect::<Vec<_>>()
    };
    let bounds = |frames: Vec<u16>| {
        (
            frames.iter().copied().min().expect("drawn"),
            frames.iter().copied().max().expect("drawn"),
        )
    };
    assert_eq!(bounds(spawned(&spec)), (0, 63));
    let range = |spawn| {
        Some(pob::FrameRange {
            spawn,
            hold: (0, 0),
        })
    };
    spec.frame_range = range((0, 0));
    assert_eq!(bounds(spawned(&spec)), (0, 63));
    spec.frame_range = range((20, 63));
    assert_eq!(bounds(spawned(&spec)), (20, 63));
    spec.atlas.random_frame = false;
    assert_eq!(bounds(spawned(&spec)), (20, 20));
}

/// [`streak::Kept::flipbooks`] keeps the advance and plays the record's range; without it a
/// particle stays on its spawn frame, drawn from the whole grid.
#[test]
fn only_kept_flipbooks_walk_the_atlas() {
    let mut authored = (*effect("books", false, 1.0)).clone();
    let range = pob::FrameRange {
        spawn: (20, 63),
        hold: (63, 63),
    };
    authored.emitters[0].frames = FrameAdvance::OverLife;
    authored.emitters[0].authored_frame_range = Some(range);
    let mut still = authored.clone();
    still.without_pulse_psp_draw_but(streak::Kept::NONE);
    assert_eq!(still.emitters[0].frames, FrameAdvance::Still);
    assert_eq!(still.emitters[0].frame_range, None);
    let mut walked = authored;
    walked.without_pulse_psp_draw_but(streak::Kept {
        flipbooks: true,
        ..streak::Kept::NONE
    });
    assert_eq!(walked.emitters[0].frames, FrameAdvance::OverLife);
    assert_eq!(walked.emitters[0].frame_range, Some(range));
}

/// [`streak::Kept::size_ramps`]: a particle born `a` of the way through the emitter's run is
/// drawn `lo + (hi - lo) * (1 - a)` of its size, for its whole life; without it every
/// particle draws the size channel alone.
#[test]
fn only_kept_size_ramps_scale_a_particle_by_when_it_was_born() {
    let mut authored = (*effect("ramp", false, 10.0)).clone();
    authored.emitters[0].authored_size_ramp = Some((0.2, 1.0));
    authored.emitters[0].lifetime_ticks = (40.0, 0.0);
    let drawn = |kept: streak::Kept| {
        let mut effect = authored.clone();
        effect.without_pulse_psp_draw_but(kept);
        let effect = std::sync::Arc::new(effect);
        let mut system = System::new();
        system.ignite(&effect, Vec3::ZERO, 2.0);
        run(&mut system, &effect, 20, &mut Rng::new(1));
        let spec = &effect.emitters[0];
        let mut born: Vec<(f32, f32)> = system
            .particles
            .iter()
            .filter(|particle| particle.alive())
            .map(|particle| (particle.life, system.drawn_scale(spec, particle)))
            .collect();
        born.sort_by(|a, b| a.0.total_cmp(&b.0));
        born.into_iter().map(|(_, scale)| scale).collect::<Vec<_>>()
    };
    assert_eq!(drawn(streak::Kept::NONE), vec![2.0; 10]);
    let ramped = drawn(streak::Kept {
        size_ramps: true,
        stepped_size: false,
        ..streak::Kept::NONE
    });
    assert_eq!(ramped.len(), 10);
    for (born, scale) in ramped.into_iter().enumerate() {
        let a = born as f32 / 10.0;
        let want = 2.0 * (0.2 + 0.8 * (1.0 - a));
        assert!(
            (scale - want).abs() < 1e-4,
            "born {born}: {scale} want {want}"
        );
    }
}

/// Live, on a struck craft: a template's first draw carries its size at age
/// zero (`glow` `0.75`, `shazam` `9.36` twice), and the next frame's the size
/// one tick in. The instance's own first update makes the particle and draws
/// it before anything ages it.
#[test]
fn a_templates_first_draw_is_its_size_at_age_zero() {
    let mut effect = (*effect("tpl", false, 1.0)).clone();
    {
        let spec = &mut effect.emitters[0];
        spec.template = true;
        spec.lifetime_ticks = (10.0, 0.0);
        spec.size = Channel {
            period: 0.0,
            mode: ChannelMode::Keyframed,
            lo: 1.0,
            hi: 11.0,
            keys: vec![(0.0, 0.0), (1.0, 1.0)],
        };
    }
    let mut rng = Rng::new(3);
    let mut system = System::new();
    system.ignite(&effect, Vec3::ZERO, 1.0);
    let half = |system: &System| {
        let (additive, _) = system.vertices(&effect, Vec3::X, Vec3::Y);
        let xs = additive.iter().map(|v| v.position[0]);
        (xs.clone().fold(f32::MIN, f32::max) - xs.fold(f32::MAX, f32::min)) / 2.0
    };
    run(&mut system, &effect, 1, &mut rng);
    assert!(
        (half(&system) - 1.0).abs() < 1e-4,
        "first draw {}",
        half(&system)
    );
    run(&mut system, &effect, 1, &mut rng);
    assert!(
        (half(&system) - 2.0).abs() < 1e-4,
        "second draw {}",
        half(&system)
    );
}

/// An emitter's own class 3 particle is turned by the emitter's roll channel
/// and stretched by its aspect: drop the rotation and the quad is the plain
/// square the port drew before `ParticleSystem_DrawRolledQuads`'s law was played.
#[test]
fn an_emitters_particle_is_turned_and_stretched() {
    let quads = |rate: f32, rotated: bool| {
        let mut effect = (*effect("spin", true, 10.0)).clone();
        effect.emitters[0].rotation =
            rotated.then(|| roll::Rotation::emitter(4.0, constant(rate), 0));
        let mut system = System::new();
        system.ignite(&effect, Vec3::ZERO, 1.0);
        run(&mut system, &effect, 4, &mut Rng::new(5));
        system.vertices(&effect, Vec3::X, Vec3::Y).0
    };
    let span = |quads: &[GpuVertex], axis: usize| {
        let values = quads.iter().map(|v| v.position[axis]);
        values.clone().fold(f32::MIN, f32::max) - values.fold(f32::MAX, f32::min)
    };
    let plain = quads(0.0, false);
    assert!(
        (span(&plain, 0) - 2.0).abs() < 1e-4,
        "plain {}",
        span(&plain, 0)
    );
    let stretched = quads(0.0, true);
    assert!(
        (span(&stretched, 0) - 8.0).abs() < 1e-4,
        "stretched {}",
        span(&stretched, 0)
    );
    let turning = quads(0.4, true);
    assert!(
        span(&turning, 1) > 1.2 * span(&stretched, 1),
        "the roll did not turn the quad: {} vs {}",
        span(&turning, 1),
        span(&stretched, 1)
    );
}

/// `Psys_ReleaseHandle` with `now == 0` destroys the instance and every
/// particle with it; a detach leaves them to finish.
#[test]
fn a_kill_takes_the_live_particles_and_a_detach_leaves_them() {
    let forever = effect("forever", true, 10.0);
    let mut rng = Rng::new(3);
    let held = |end: fn(&mut Stage, Playing)| {
        let mut stage = Stage::new();
        let playing = stage.attach(&forever, Vec3::ZERO, 1.0).expect("attach");
        for _ in 0..6 {
            stage.advance(DT, &mut Rng::new(3));
        }
        assert!(stage.alive_count() > 0);
        end(&mut stage, playing);
        assert!(!stage.is_playing(playing));
        stage.alive_count()
    };
    assert!(held(Stage::detach) > 0, "a detach cut its particles");
    assert_eq!(held(Stage::kill), 0, "a kill left particles behind");

    // The slot is free at once, and the dead handle moves nothing.
    let mut stage = Stage::new();
    let stale = stage.attach(&forever, Vec3::ZERO, 1.0).expect("attach");
    stage.advance(DT, &mut rng);
    stage.kill(stale);
    stage.follow(stale, Vec3::splat(100.0));
    stage.advance(DT, &mut rng);
    assert_eq!(stage.alive_count(), 0);
}

/// The emitter of `effect()` plus a long-lived template on it, the shape of
/// `WO_MISSILE_HEAD`: a `glow` for 3600 ticks beside a trail.
fn with_template() -> std::sync::Arc<Effect> {
    let mut effect = (*effect("head", true, 10.0)).clone();
    let mut template = effect.emitters[0].clone();
    template.template = true;
    template.looping = false;
    template.duration_ticks = 1.0;
    template.lifetime_ticks = (3600.0, 0.0);
    effect.roots.push(effect.emitters.len());
    effect.emitters.push(template);
    std::sync::Arc::new(effect)
}

fn templates_alive(stage: &Stage, effect: &Effect) -> Vec<Vec3> {
    let mut found = Vec::new();
    for instance in stage.instances.iter() {
        for p in instance.system.particles.iter() {
            if p.alive() && effect.emitters[usize::from(p.spec)].template {
                found.push(p.position);
            }
        }
    }
    found
}

/// `ParticleSystem_UpdateParticleFields` copies the owning instance's node
/// position into a template every update: the missile's `glow` rides the
/// missile. Measured on the disc's own `WO_MISSILE_HEAD`, a `glow` drawn 34
/// units across used to hang at the muzzle for the whole flight.
#[test]
fn a_template_rides_its_instances_anchor() {
    let effect = with_template();
    let (mut stage, mut rng) = (Stage::new(), Rng::new(1));
    let playing = stage.attach(&effect, Vec3::ZERO, 1.0).expect("attach");
    for tick in 1..=20 {
        let at = Vec3::new(tick as f32 * 10.0, 0.0, 0.0);
        stage.follow(playing, at);
        stage.advance(DT, &mut rng);
        assert_eq!(templates_alive(&stage, &effect), [at], "tick {tick}");
    }
}

/// `Psys_ReleaseHandle` with `now != 0` (`ParticleSystem_StopAndClear`) frees
/// the template list at once and leaves the emitters' own particles to
/// finish; a detach, which an instance that ran out on its own gets, cuts
/// neither.
#[test]
fn a_release_frees_the_templates_and_leaves_the_rest() {
    let effect = with_template();
    let after = |end: fn(&mut Stage, Playing)| {
        let (mut stage, mut rng) = (Stage::new(), Rng::new(1));
        let playing = stage.attach(&effect, Vec3::ZERO, 1.0).expect("attach");
        for _ in 0..6 {
            stage.advance(DT, &mut rng);
        }
        end(&mut stage, playing);
        (templates_alive(&stage, &effect).len(), stage.alive_count())
    };
    let (kept, alive) = after(Stage::detach);
    assert_eq!(kept, 1, "a detach cut the template");
    let (freed, survivors) = after(Stage::release);
    assert_eq!(freed, 0, "a release left the template");
    assert_eq!(survivors, alive - 1, "a release cut more than the template");
}

/// `effect`, with its one emitter's lifetime and size channel replaced.
fn effect_with(lifetime: (f32, f32), size: Channel) -> std::sync::Arc<Effect> {
    let mut built = (*effect("probe", true, 10.0)).clone();
    built.emitters[0].lifetime_ticks = lifetime;
    built.emitters[0].size = size;
    std::sync::Arc::new(built)
}

/// The measured law (`Particle::fresh`): an emitter's particle is drawn at age
/// 0 on the tick it spawns, so a one-tick life is drawn once and a two-tick
/// life twice - never zero times, which is what the Rocket's
/// `WO_ROCKET_SHAZZAM` flash did when the spawn tick aged the particle too.
#[test]
fn an_emitters_particle_is_drawn_from_the_tick_it_spawns() {
    let mut rng = Rng::new(3);
    for (life, expected) in [(1.0, 1), (2.0, 2), (3.0, 3)] {
        let effect = effect_with((life, 0.0), constant(1.0));
        let mut system = System::new();
        system.ignite(&effect, Vec3::ZERO, 1.0);
        for tick in 0..8 {
            system.advance(&effect, DT, Vec3::ZERO, Vec3::Y, &mut rng);
            // One spawn a tick: steady from the first tick, since the particle
            // that is spent is removed by the update that finds it so.
            assert_eq!(
                system.alive_count(),
                expected.min(tick + 1),
                "life {life}, tick {tick}"
            );
        }
    }
}

/// The flare's own numbers: its first draw is the size channel at age 0
/// (`1.05` from `lo 1 + (hi 8 - lo) * 0.0068`), the next one a tick on.
#[test]
fn the_first_draw_is_the_size_at_age_zero() {
    let mut rng = Rng::new(4);
    let size = Channel {
        period: 0.0,
        mode: ChannelMode::Keyframed,
        lo: 1.0,
        hi: 8.0,
        keys: vec![(0.0, 0.0068), (1.0, 1.0)],
    };
    let effect = effect_with((30.0, 0.0), size);
    let mut system = System::new();
    system.ignite(&effect, Vec3::ZERO, 1.0);
    let mut halves = Vec::new();
    for _ in 0..3 {
        system.advance(&effect, DT, Vec3::ZERO, Vec3::Y, &mut rng);
        let (additive, _) = system.vertices(&effect, Vec3::X, Vec3::Y);
        let width = additive
            .iter()
            .map(|v| v.position[0])
            .fold(f32::MIN, f32::max)
            - additive
                .iter()
                .map(|v| v.position[0])
                .fold(f32::MAX, f32::min);
        halves.push(width / 2.0);
    }
    assert!((halves[0] - 1.0476).abs() < 1e-3, "{halves:?}");
    assert!((halves[1] - 1.2765).abs() < 2e-2, "{halves:?}");
}

/// The extent's animated co-factor (`attribute` record, selector 2): a ring that is born
/// `10` units out at the start of the run is born `20` out at its end (`18` after nine of ten ticks), which is how the
/// Bomb's smoke ring widens over its twenty emitting ticks.
#[test]
fn an_animated_extent_widens_the_ring_over_the_emitters_run() {
    let mut built = (*effect("ring", false, 10.0)).clone();
    built.emitters[0].spawn = Spawn::Ring {
        extent: 10.0,
        spread: 0.0,
        mode: 0,
        arc: std::f32::consts::TAU,
    };
    built.emitters[0].extent_animation = Some(Channel {
        period: 0.0,
        mode: ChannelMode::Keyframed,
        lo: 1.0,
        hi: 2.0,
        keys: vec![(0.0, 0.0), (1.0, 1.0)],
    });
    let effect = std::sync::Arc::new(built);
    let mut rng = Rng::new(21);
    let mut system = System::new();
    system.ignite(&effect, Vec3::ZERO, 1.0);
    let widest = |system: &System| {
        let (additive, _) = system.vertices(&effect, Vec3::X, Vec3::Y);
        additive
            .chunks(6)
            .map(|quad| {
                let centre = quad
                    .iter()
                    .fold(Vec3::ZERO, |s, v| s + Vec3::from(v.position))
                    / 6.0;
                centre.x.hypot(centre.z)
            })
            .fold(0.0f32, f32::max)
    };
    system.advance(&effect, DT, Vec3::ZERO, Vec3::Y, &mut rng);
    let first = widest(&system);
    for _ in 0..8 {
        system.advance(&effect, DT, Vec3::ZERO, Vec3::Y, &mut rng);
    }
    let last = widest(&system);
    assert!((first - 10.0).abs() < 0.2, "{first}");
    // Born at the ninth tick, 80 % through a ten-tick run: `10 * (1 + 0.8)`.
    assert!((last - 18.0).abs() < 0.2, "{last}");
}

#[test]
fn a_titles_effect_directory_replaces_data_psys_and_nothing_else() {
    assert_eq!(
        effect_path_in(r"Data\Psys", "WO_QUAKE"),
        effect_path("WO_QUAKE")
    );
    assert_eq!(
        effect_path_in(r"Data\Particles2048", "WO_QUAKE"),
        r"Data\Particles2048\WO_QUAKE.POB"
    );
}

/// A template is born once, at the instance's first update, and draws at the
/// instance's severity of the moment: the Plasma's head attaches at severity
/// zero and is rescaled every tick. An emitter's particle keeps the severity
/// it spawned with.
#[test]
fn a_template_draws_at_the_instances_current_severity() {
    let mut effect = (*effect("tpl", false, 1.0)).clone();
    {
        let spec = &mut effect.emitters[0];
        spec.template = true;
        spec.lifetime_ticks = (60000.0, 0.0);
        spec.size = Channel {
            period: 0.0,
            mode: ChannelMode::Constant,
            lo: 0.0,
            hi: 2.0,
            keys: vec![(0.0, 1.0), (1.0, 1.0)],
        };
    }
    let mut rng = Rng::new(3);
    let mut system = System::new();
    system.ignite(&effect, Vec3::ZERO, 0.0);
    run(&mut system, &effect, 1, &mut rng);
    for severity in [0.25, 0.75] {
        system.rescale(severity);
        run(&mut system, &effect, 1, &mut rng);
        let (additive, _) = system.vertices(&effect, Vec3::X, Vec3::Y);
        let xs = additive.iter().map(|v| v.position[0]);
        let half = (xs.clone().fold(f32::MIN, f32::max) - xs.fold(f32::MAX, f32::min)) / 2.0;
        assert!(
            (half - 2.0 * severity).abs() < 1e-4,
            "severity {severity}: {half}"
        );
    }
}

#[test]
fn an_underlay_emitter_draws_in_its_own_layer_and_not_with_the_additive_ones() {
    let mut flagged = (*effect("underlay", true, 100.0)).clone();
    flagged.draw_root_under_alpha();
    let flagged = std::sync::Arc::new(flagged);
    let plain = effect("plain", true, 100.0);
    for (effect, in_underlay) in [(flagged, true), (plain, false)] {
        let mut system = System::new();
        system.ignite(&effect, Vec3::ZERO, 1.0);
        let mut rng = Rng::new(1);
        run(&mut system, &effect, 3, &mut rng);
        let (additive, _) = system.vertices(&effect, Vec3::X, Vec3::Y);
        let mut underlay = Vec::new();
        system.extend_underlay_vertices(&mut underlay, &effect, Vec3::X, Vec3::Y, Cull::NONE);
        assert_eq!(!additive.is_empty(), !in_underlay, "{}", effect.name);
        assert_eq!(!underlay.is_empty(), in_underlay, "{}", effect.name);
    }
}

#[test]
fn a_source_without_pulse_psps_laws_keeps_every_emitter_in_the_additive_layer() {
    let mut flagged = (*effect("underlay", true, 100.0)).clone();
    flagged.draw_root_under_alpha();
    flagged.without_pulse_psp_draw();
    assert!(flagged.emitters.iter().all(|e| !e.under_alpha));
}

/// An effect attached late and pre-aged along its owner's path is the effect that rode the
/// owner all along: the same particles in the same places, strung out behind it, and a part
/// that plays once at the start is as spent as it would be.
#[test]
fn an_effect_attached_late_is_pre_aged_along_its_owners_path() {
    const AGE: u32 = 9;
    let from = Vec3::new(-90.0, 0.0, 0.0);
    let to = Vec3::ZERO;
    let positions = |stage: &Stage| -> Vec<[f32; 3]> {
        let (additive, _) = stage.vertices(Vec3::X, Vec3::Y);
        additive.iter().map(|vertex| vertex.position).collect()
    };
    for (name, looping) in [("trail", true), ("launch flash", false)] {
        let effect = effect(name, looping, 4.0);

        let mut ridden = Stage::new();
        let mut rng = Rng::new(7);
        let rider = ridden.attach(&effect, from, 1.0).expect("attach");
        for step in 1..=AGE {
            ridden.follow(rider, from + (to - from) * (step as f32 / AGE as f32));
            ridden.advance(DT, &mut rng);
        }

        let mut late = Stage::new();
        let mut rng = Rng::new(7);
        let handle = late.attach(&effect, from, 1.0).expect("attach");
        late.pre_age_riding(handle, AGE, DT, to, &mut rng);

        assert_eq!(positions(&late), positions(&ridden), "{name}");
        late.advance(DT, &mut rng);
        let now = positions(&late);
        if looping {
            assert!(
                now.iter().any(|p| p[0] < -30.0),
                "no trail behind the owner: {now:?}"
            );
        } else {
            // Four ticks of emission, nine ticks ago: nothing is put out at the owner now.
            assert!(
                now.iter().all(|p| p[0] < -40.0),
                "the launch flash started fresh at the owner: {now:?}"
            );
        }
    }
}
