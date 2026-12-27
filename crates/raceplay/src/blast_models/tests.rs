//! Unit tests for [`super`]: the render-side blast pool's spawn/advance/retire
//! shape and the billboard basis, none of which need a disc to load a model
//! from.

use super::*;
use crate::tests::race_with_a_grid;
use crate::weapon_fx::bomb::billboard_matrix;
use crate::weapon_fx::plasma::{PULSE_MODEL_UNIT, PlasmaBlastDraw, facing_away, plasma_tints};

/// A blast spawns in the first free slot, ages every tick, and is gone
/// exactly at its law's life - the same hardcoded retire
/// time `PlasmaBlast_Update` carries, see `plasma.md`.
#[test]
fn a_blast_ages_and_retires_at_the_hardcoded_lifetime() {
    let mut race = race_with_a_grid();
    let at = Vec3::new(1.0, 2.0, 3.0);
    race.view.plasma.spawn(&race.core, at);

    let draws = race.plasma_blast_draws(Mat4::IDENTITY);
    assert!(
        draws.iter().flatten().count() == 1,
        "exactly one live blast right after spawning one"
    );

    // A couple of ticks past the exact ceiling, so f32 accumulation error in
    // repeated `age += dt` cannot leave this short of the threshold by a
    // fraction of a tick.
    let dt = 1.0 / 60.0;
    let life = race.view.plasma.law.expect("Pulse's law").life;
    let ticks = (life / dt).ceil() as u32 + 2;
    for _ in 0..ticks {
        race.view.advance_plasma_blast_models(&race.core, dt);
    }

    assert_eq!(
        race.plasma_blast_draws(Mat4::IDENTITY)
            .iter()
            .flatten()
            .count(),
        0,
        "retired once its age reached the hardcoded 1.5s lifetime"
    );
}

/// The pool does not evict a running blast to make room for a new one -
/// the same "no evicting a running effect" rule the flare stage takes,
/// per this module's own doc comment.
#[test]
fn a_full_pool_drops_a_new_spawn_rather_than_evicting_one() {
    let mut race = race_with_a_grid();
    for slot in 0..PLASMA_BLAST_SLOTS {
        race.view.plasma.spawn(&race.core, Vec3::splat(slot as f32));
    }
    assert_eq!(
        race.plasma_blast_draws(Mat4::IDENTITY)
            .iter()
            .flatten()
            .count(),
        PLASMA_BLAST_SLOTS
    );

    // One more spawn, with the pool already full - well outside the
    // `0..PLASMA_BLAST_SLOTS` fill above so it cannot alias one of those.
    let dropped = Vec3::splat(PLASMA_BLAST_SLOTS as f32 + 1000.0);
    race.view.plasma.spawn(&race.core, dropped);
    let draws = race.plasma_blast_draws(Mat4::IDENTITY);
    assert_eq!(
        draws.iter().flatten().count(),
        PLASMA_BLAST_SLOTS,
        "still full, not evicted"
    );
    assert!(
        draws
            .iter()
            .flatten()
            .all(|draw| draw.matrices[1].w_axis.truncate() != dropped),
        "the dropped spawn never took a slot"
    );
}

/// The billboard basis is orthonormal and puts the object's own position in
/// the matrix's translation column, for an ordinary camera placement and for
/// the straight-up degenerate case `Race::projectile_model_matrices` already
/// has to guard.
#[test]
fn the_billboard_basis_is_orthonormal_and_handles_straight_up() {
    let position = Vec3::new(2.0, 0.0, 0.0);
    let camera = Vec3::new(2.0, 0.0, -10.0);
    let matrix = billboard_matrix(position, camera);

    let right = matrix.x_axis.truncate();
    let up = matrix.y_axis.truncate();
    let forward = matrix.z_axis.truncate();
    assert!((right.length() - 1.0).abs() < 1e-5);
    assert!((up.length() - 1.0).abs() < 1e-5);
    assert!((forward.length() - 1.0).abs() < 1e-5);
    assert!(right.dot(up).abs() < 1e-5);
    assert!(right.dot(forward).abs() < 1e-5);
    assert!(up.dot(forward).abs() < 1e-5);
    assert_eq!(matrix.w_axis.truncate(), position);
    // A rotation: until 2026-09-24 this basis was a reflection, which every
    // assertion above passes and which draws the shells mirrored.
    assert!((matrix.determinant() - 1.0).abs() < 1e-5);

    // Camera directly above the blast: the `Vec3::Y` reference degenerates
    // and the fallback must still produce a finite, orthonormal basis.
    let overhead = billboard_matrix(Vec3::ZERO, Vec3::new(0.0, 10.0, 0.0));
    assert!(overhead.x_axis.truncate().is_finite());
    assert!((overhead.x_axis.truncate().length() - 1.0).abs() < 1e-5);
    assert!((overhead.determinant() - 1.0).abs() < 1e-5);
}

/// HD's disc basis points `Z` away from the viewer, keeps the billboard's own
/// up and position, and stays a rotation - a reflection would flip every
/// triangle's winding and the back-face cull `cull_as_authored` turns on
/// would then hide exactly the faces the original shows.
#[test]
fn the_hd_basis_faces_away_from_the_camera_without_mirroring() {
    let position = Vec3::new(2.0, 0.0, 0.0);
    let camera = Vec3::new(2.0, 0.0, -10.0);
    let billboard = billboard_matrix(position, camera);
    let hd = facing_away(billboard);

    let towards_camera = (camera - position).normalize();
    assert!(hd.z_axis.truncate().dot(towards_camera) < -0.999);
    assert_eq!(hd.y_axis, billboard.y_axis);
    assert_eq!(hd.w_axis, billboard.w_axis);
    assert!((hd.determinant() - 1.0).abs() < 1e-5);
}

/// HD hands every material the blast's age as its `UV_offset` clock
/// (`MeshImporter_SetTime` via `WeaponExplosions_Draw`); Pulse has no such
/// binding and carries zero. Fails if the draw stops carrying the age.
#[test]
fn an_hd_blast_draws_with_its_age_as_the_model_clock_and_pulse_with_none() {
    let dt = 1.0 / 60.0;
    for hd in [true, false] {
        let mut race = race_with_a_grid();
        race.view.plasma.hd = hd;
        race.view.plasma.spawn(&race.core, Vec3::ZERO);
        for _ in 0..30 {
            race.view.advance_plasma_blast_models(&race.core, dt);
        }
        let draw = race
            .plasma_blast_draws(Mat4::from_translation(Vec3::X))
            .into_iter()
            .flatten()
            .next()
            .expect("one live blast");
        if hd {
            assert!((draw.clock - 0.5).abs() < 1e-3, "{}", draw.clock);
        } else {
            // Pulse plays its tracks at the age too, but through the node and
            // texture scrubs, not a material-bound clock.
            assert!(!draw.hd);
        }
    }
}

const DT: f32 = 1.0 / 60.0;

fn pulse_law() -> oag_title::weapons::PlasmaBlastLaw {
    oag_pulse::race::WEAPON_MODELS
        .plasma_blast_pulse
        .expect("Pulse's blast")
        .law
}

fn pulse_blast_after(ticks: u32) -> (Race, PlasmaBlastDraw) {
    let mut race = race_with_a_grid();
    race.view.plasma.hd = false;
    race.view
        .plasma
        .spawn(&race.core, Vec3::new(292.1, -42.7, -194.4));
    for _ in 0..ticks {
        race.view.advance_plasma_blast_models(&race.core, DT);
    }
    let draw = race
        .plasma_blast_draws(Mat4::IDENTITY)
        .into_iter()
        .flatten()
        .next()
        .expect("one live blast");
    (race, draw)
}

/// The three models' scale follows `target * (1 - (1 - rate)^n)`: the first
/// drawn tick, the third and the sixth read off the original's GE dumps
/// (`hemisphere2` 9.47, 26.47, 47.76; `hemisphere1` 7.9; the halo 32.0). Fails
/// when the blast draws at the authored size (about 8 units), which is what it
/// did before the ease was wired.
#[test]
fn the_pulse_blast_scale_is_the_dumps_per_tick_ease() {
    for (ticks, halo, hemisphere2, hemisphere1) in [
        (1, Some(32.0), 9.47, 7.9),
        (3, Some(86.74), 26.47, 22.07),
        (6, Some(149.97), 47.76, 39.82),
    ] {
        let (_, draw) = pulse_blast_after(ticks);
        let scale = |m: Mat4| m.x_axis.truncate().length() / PULSE_MODEL_UNIT;
        let near = |got: f32, want: f32| (got - want).abs() < want * 0.01 + 0.05;
        assert!(
            near(scale(draw.matrices[1]), hemisphere2),
            "{ticks}: {}",
            scale(draw.matrices[1])
        );
        assert!(
            near(scale(draw.matrices[2]), hemisphere1),
            "{ticks}: {}",
            scale(draw.matrices[2])
        );
        if let Some(halo) = halo {
            assert!(
                near(scale(draw.matrices[0]), halo),
                "{ticks}: {}",
                scale(draw.matrices[0])
            );
        }
    }
}

/// Each model's grey ambient, at the ages the dumps carry its byte for:
/// `hemisphere1` 0x9d at 0.383 and 0x72 at 0.55, the halo 0xc4 at 0.383,
/// `hemisphere2` 0xc9 at 0.55 and 0x5f at 1.05; all zero from their end time.
#[test]
fn the_tints_are_the_dumps_three_linear_ramps() {
    // The GE's float-to-byte conversion truncates.
    let byte = |t: f32| (t * 255.0) as i32;
    let law = pulse_law();
    let at = |age: f32| plasma_tints(&law, age).map(byte);
    assert_eq!(at(0.3833)[2], 0x9d);
    assert_eq!(at(0.55)[2], 0x72);
    assert_eq!(at(0.3833)[0], 0xc4);
    assert_eq!(at(0.55)[1], 0xc9);
    assert_eq!(at(1.05)[1], 0x5f);
    assert_eq!(at(0.0), [255, 255, 255]);
    assert_eq!(plasma_tints(&law, 1.2)[2], 0.0);
    assert_eq!(plasma_tints(&law, 1.0)[0], 0.0);
}

/// The hemispheres are placed once and stay: turning the camera and moving
/// it through the shell changes neither basis, so the eye can pass through
/// `hemisphere1`'s one-sided wall. The halo takes the camera's orientation
/// and not its position.
#[test]
fn the_hemispheres_are_world_fixed_and_the_halo_follows_the_cameras_orientation() {
    let (race, _) = pulse_blast_after(5);
    let blast = Vec3::new(292.1, -42.7, -194.4);
    let [heading, up, right] = race.core.sim.track_frame_at(blast);
    // The camera's world transform: local -Z is the way it looks.
    let camera = |eye: Vec3, look: Vec3| {
        let right = look.cross(Vec3::Y).normalize();
        Mat4::from_cols(
            right.extend(0.0),
            right.cross(look).extend(0.0),
            (-look).extend(0.0),
            eye.extend(1.0),
        )
    };
    let near = camera(blast - Vec3::X * 100.0, Vec3::X);
    let inside = camera(blast, (Vec3::X + Vec3::Z * 0.2).normalize());
    let (a, b) = (
        race.plasma_blast_draws(near)[0].unwrap(),
        race.plasma_blast_draws(inside)[0].unwrap(),
    );
    for model in [1, 2] {
        assert_eq!(
            a.matrices[model], b.matrices[model],
            "model {model} moved with the camera"
        );
    }
    let basis = |m: Mat4, axis: usize| m.col(axis).truncate().normalize();
    assert!(
        (basis(a.matrices[2], 0) - heading).length() < 1e-5,
        "x is the track heading"
    );
    assert!(
        (heading.cross(up) - right).length() < 1e-5 && heading.dot(up).abs() < 1e-5,
        "a rotation"
    );
    assert!(
        (basis(a.matrices[2], 1) - up).length() < 1e-5,
        "y is the up"
    );
    assert!(
        (basis(a.matrices[2], 2) - right).length() < 1e-5,
        "z is the right"
    );
    // The halo's `z` is the way the camera looks, wherever the camera is.
    assert!((basis(a.matrices[0], 2) - Vec3::X).length() < 1e-5);
    assert!((basis(b.matrices[0], 2) - (Vec3::X + Vec3::Z * 0.2).normalize()).length() < 1e-5);
    assert!((basis(b.matrices[0], 1) - Vec3::Y).length() < 1e-4);
}

/// The clock every Pulse model plays is the age itself. `age * rate` (0.07,
/// 0.1) is what it was, and spun `hemisphere2` six degrees in the time the
/// original spins it 130.
#[test]
fn the_pulse_models_play_their_node_and_texture_tracks_at_the_blast_age() {
    let (_, draw) = pulse_blast_after(43);
    assert!((draw.clock - 43.0 * DT).abs() < 1e-5);
    assert!(!draw.hd);
}

/// The halo stops drawing inside the bracket the dumps give (drawn at 0.55,
/// gone at 0.717) and the hemispheres keep drawing to the retire.
#[test]
fn the_halo_is_hidden_inside_the_measured_bracket() {
    let scale = |ticks, model: usize| pulse_blast_after(ticks).1.matrices[model].x_axis.length();
    assert!(scale(33, 0) > 0.0, "drawn at 0.55 s");
    assert_eq!(scale(43, 0), 0.0, "gone at 0.717 s");
    assert!(scale(43, 1) > 0.0 && scale(43, 2) > 0.0);
}

/// Pulse's hemispheres sit 3.5 below the impact point along the frame's up
/// while the halo stays on it: the dumps put the halo at y -39.31 and both
/// hemispheres at -42.7 under a surface normal of (-0.093, 0.968, 0.234)
/// (`psp-pulse-usa/plasma.md`, "the hemisphere drop"). Fails with a zero drop.
#[test]
fn pulses_hemispheres_sit_three_and_a_half_below_the_halo_along_the_up() {
    let (race, draw) = pulse_blast_after(3);
    let up = race
        .view
        .plasma
        .slots
        .iter()
        .flatten()
        .next()
        .unwrap()
        .frame[1];
    let halo = draw.matrices[0].w_axis.truncate();
    for model in [1, 2] {
        let apart = draw.matrices[model].w_axis.truncate() - halo;
        assert!((apart + up * 3.5).length() < 1e-4, "model {model}: {apart}");
    }
}

fn pure_law() -> oag_title::weapons::PlasmaBlastLaw {
    oag_pure::TITLE
        .weapon_models
        .plasma_blast_pulse
        .expect("Pure's blast")
        .law
}

/// Pure's three key tables (`psp-pure-usa/plasma.md`): the halo to black at
/// 0.5 s, the second model at 1.0 s, the third `1 - age`.
#[test]
fn pures_tints_are_its_own_key_tables() {
    let law = pure_law();
    let early = plasma_tints(&law, 0.1);
    assert_eq!(early[..2], [1.0; 2]);
    assert!((early[2] - 0.9).abs() < 1e-5);
    let at = plasma_tints(&law, 0.35);
    assert!((at[0] - 0.5).abs() < 1e-5, "{at:?}");
    assert!((at[1] - (1.0 - 0.05 / 0.7)).abs() < 1e-5, "{at:?}");
    assert!((at[2] - 0.65).abs() < 1e-5, "{at:?}");
    assert_eq!(plasma_tints(&law, 0.5)[0], 0.0);
    assert_eq!(plasma_tints(&law, 1.0)[1], 0.0);
}

/// Pure's blast lives 2.0 s (Pulse 1.5), keeps its halo drawn to the end (its
/// tint is the only fade) and sinks its hemispheres 3.5 along the track's
/// down while the halo stays at the impact point.
#[test]
fn a_pure_blast_lives_two_seconds_with_dropped_hemispheres() {
    let mut race = race_with_a_grid();
    race.view.plasma.law = Some(pure_law());
    let at = Vec3::new(1.0, 2.0, 3.0);
    race.view.plasma.spawn(&race.core, at);
    for _ in 0..90 {
        race.view.advance_plasma_blast_models(&race.core, DT);
    }
    let draw = race
        .plasma_blast_draws(Mat4::IDENTITY)
        .into_iter()
        .flatten()
        .next()
        .expect("alive at 1.5 s");
    assert!(
        draw.matrices[0].x_axis.length() > 0.0,
        "the halo stays drawn"
    );
    assert_eq!(draw.matrices[0].w_axis.truncate(), at);
    let up = race
        .view
        .plasma
        .slots
        .iter()
        .flatten()
        .next()
        .unwrap()
        .frame[1];
    let hemisphere = draw.matrices[2].w_axis.truncate();
    assert!(
        (hemisphere - (at - up * 3.5)).length() < 1e-4,
        "{hemisphere}"
    );
    for _ in 0..40 {
        race.view.advance_plasma_blast_models(&race.core, DT);
    }
    assert_eq!(
        race.plasma_blast_draws(Mat4::IDENTITY)
            .iter()
            .flatten()
            .count(),
        0
    );
}

fn pure_halo_law() -> oag_title::weapons::DisruptorHalo {
    oag_pure::TITLE
        .weapon_models
        .disruptor_halo
        .expect("Pure's Disruptor halo")
}

/// Pure's Disruptor halo eases to `16` extents at rate `0.05`, fades its grey
/// `1 - age`, faces the camera at the bolt's end and retires at 1.0 s; a title
/// with no such halo spawns none (`DisruptorExplo_Update`, `0x0885a5bc`).
#[test]
fn a_disruptor_halo_eases_fades_and_retires_at_one_second() {
    let mut race = race_with_a_grid();
    race.view.spawn_disruptor_halo(Vec3::ZERO);
    assert!(
        race.view.disruptor_halos.iter().all(Option::is_none),
        "no law, no halo"
    );

    race.view.disruptor_halo_law = Some(pure_halo_law());
    let at = Vec3::new(4.0, 5.0, 6.0);
    race.view.spawn_disruptor_halo(at);
    for _ in 0..30 {
        race.view.advance_plasma_blast_models(&race.core, DT);
    }
    let (matrix, tint, age) = race
        .disruptor_halo_draws(Mat4::IDENTITY)
        .into_iter()
        .flatten()
        .next()
        .expect("alive at 0.5 s");
    let scale = 16.0 * (1.0 - 0.95_f32.powi(30));
    assert!((matrix.x_axis.truncate().length() - scale).abs() < 0.01 * scale);
    assert!((tint - 0.5).abs() < 0.02, "{tint}");
    assert_eq!(matrix.w_axis.truncate(), at);
    assert!((age - 0.5).abs() < 0.02, "{age}");
    for _ in 0..31 {
        race.view.advance_plasma_blast_models(&race.core, DT);
    }
    assert!(
        race.disruptor_halo_draws(Mat4::IDENTITY)
            .iter()
            .all(Option::is_none)
    );
}

/// 2048's own events raise the Plasma's expanding lightning and stand no shell in it: neither
/// HD's three models nor Pulse's flash (`0x8120af60`). A struck craft gets no second blast.
#[test]
fn a_title_with_neither_shell_set_ends_a_bolt_in_the_lightning_alone() {
    use oag_tables::weapons::Weapon;
    let mut race = race_with_a_grid();
    (race.view.plasma.hd, race.view.plasma.law) = (false, None);
    let at = Vec3::new(1.0, 2.0, 3.0);
    assert_eq!(
        race.view.blast_for(&race.core, Weapon::Plasma, at, Some(1)),
        Some((Trigger::PlasmaLightningExpand, at))
    );
    assert_eq!(
        race.view
            .plasma
            .craft_hit_point(&race.core, Weapon::Plasma, Some(1)),
        None
    );
    race.view.plasma.spawn(&race.core, at);
    assert_eq!(
        race.plasma_blast_draws(Mat4::IDENTITY)
            .iter()
            .flatten()
            .count(),
        0
    );
    let models = oag_2048::TITLE.weapon_models;
    assert!(models.plasma_blast_hd.is_none() && models.plasma_blast_pulse.is_none());
}
