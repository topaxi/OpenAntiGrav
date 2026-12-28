//! The internal camera: the cockpit view, one of the three the player cycles.
//!
//! Its five parameters are **data, not code**, exactly as [`super::chase`]'s
//! seven are: they come from `<InternalCamera fov headtilt height length pitch/>`
//! in the ship's own `Data\Ships\<Team>\handlingstats.xml`. See
//! `docs/formats/handling-stats.md` for the schema and
//! `docs/ghidra/functions/psp-pulse-usa/camera.md` for how the original consumes
//! them.
//!
//! [`InternalParams`] therefore has **no `Default`**, for the same reason
//! [`oag_race::chase_rig::ChaseParams`] does not.
//!
//! # What is recovered and what is not
//!
//! The geometry below was read at instruction level out of the original's
//! internal-rig update (`FUN_088455ec`, which is the only caller that builds the
//! `player internal tripod` at `craft+0xa0`), so unusually little of this module
//! is a reading of parameter *names*:
//!
//! - **The eye is rigid.** `eye = position + forward * length + up * height`,
//!   with no spring and no lag of any kind - there are no spring constants on
//!   this element, and the original applies none. That also matches the measured
//!   `+3.000` forward / `0.000` up sample `camera.md` records against a ship
//!   whose `<InternalCamera>` authors `length` 3 and `height` 0.
//! - **`pitch` is a rise over a fixed run of [`AIM_DISTANCE`], not an angle.**
//!   The original aims at `eye + forward * 10.0 + up * pitch`, with the `10.0` a
//!   code literal. So a `pitch` of 1 tilts the view up by `atan(1/10)`, and
//!   reading the attribute as degrees or radians would be wrong by whatever the
//!   ship happens to author. Confidence **85**: one site, read as instructions,
//!   with the literal visible.
//! - **`headtilt` rolls the up vector by the steering lean.** The original takes
//!   `up - side * (craft[0x844] * headtilt)`, with `craft+0x844` the smoothed raw
//!   stick (`oag_physics::ShipState::camera_lean`, `-1..=1`). See [`view`] and
//!   `camera.md`. The external rigs never read the lean at all.
//! - **No `0.75`.** The original scales both *external* rigs by a global length
//!   factor of `0.75` and does not touch the internal one with it. That factor is
//!   a scale on craft-space geometry generally (it also shrinks the hull the
//!   collider is built from and the hover-probe corners), not a camera tweak, and
//!   this project scales none of those - so it applies it nowhere. See
//!   `camera.md`.
//!
//! Under the original's camera the aim point also bobs with the craft's acceleration
//! ([`AimBob`], `craft+0x810`) and the tilt lands twice where the title's basis does that
//! ([`InternalParams::up_through_transpose`]).

use oag_core::math::{Mat4, Vec3, camera};

use oag_race::chase_rig::Target;

/// How far ahead of the eye the aim point sits, in world units.
///
/// A code literal in the original, and the run that `<InternalCamera pitch>` is
/// the rise over: the aim point is `eye + forward * AIM_DISTANCE + up * pitch`.
/// Recovered, not chosen - see the module documentation.
pub const AIM_DISTANCE: f32 = 10.0;

/// The five values one `<InternalCamera>` block carries.
///
/// Deliberately not `Default`: see the module documentation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InternalParams {
    /// Field of view, vertical degrees at the authored 480x272 aspect - the same
    /// unit and the same aspect as `<ExternalCameraFar fov>`, both measured at
    /// confidence 95 in `camera.md`. Nothing here converts it; a caller that
    /// wants a projection matrix passes radians to [`super::projection`].
    pub fov: f32,
    /// How far the view rolls with the steering lean: the up vector is moved by
    /// `side * lean * headtilt` before the view is built. See [`view`].
    ///
    /// `None` where the document omits the attribute, which Wipeout HD's team
    /// files do. Carried as an absence rather than defaulted to zero at this
    /// boundary, though an absence and a zero tilt the view identically.
    pub headtilt: Option<f32>,
    /// Eye offset along the ship's up axis.
    pub height: f32,
    /// Eye offset along the ship's forward axis, positive toward the nose.
    pub length: f32,
    /// How far the aim point rises above the eye, over a run of
    /// [`AIM_DISTANCE`]. **Not an angle** - see the module documentation.
    pub pitch: f32,
    /// The up vector goes through the roll's basis and back by its transpose, which is no
    /// inverse once the head is tilted, so the tilt lands about twice. See [`view`].
    pub up_through_transpose: bool,
}

/// Where the eye sits: rigidly on the ship, with no spring, raised by `lift`.
///
/// `lift` is the craft's smoothed Quake wave height (`entity+0x870`), added to
/// the eye height along the ship's up (confidence 92,
/// `docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md`). The caller
/// passes the value after this tick's update, where the original's rig reads
/// last frame's: one tick apart, **chosen, not measured**.
#[must_use]
pub fn eye(target: Target, params: &InternalParams, lift: f32) -> Vec3 {
    target.position + target.forward * params.length + target.up * (params.height + lift)
}

/// The point the camera aims at: [`AIM_DISTANCE`] ahead of the eye, raised by
/// `pitch`.
#[must_use]
pub fn look_at_point(target: Target, params: &InternalParams, lift: f32) -> Vec3 {
    eye(target, params, lift) + target.forward * AIM_DISTANCE + target.up * params.pitch
}

/// The aim point's bob: an offset the craft's changes of velocity push along its up, and that
/// springs back (`craft+0x810`, fed through `craft+0x800`).
///
/// Speeding up raises the aim and being thrown upwards lowers it. Read and replayed exactly:
/// `docs/ghidra/functions/psp-pulse-usa/camera.md`, "The tilt is applied twice, and the
/// look-around offset".
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AimBob {
    velocity: Vec3,
    swing: Vec3,
    offset: Vec3,
}

impl AimBob {
    /// At rest on a craft moving at `velocity`.
    #[must_use]
    pub fn at(velocity: Vec3) -> Self {
        Self {
            velocity,
            ..Self::default()
        }
    }

    /// One tick: the last one's decay, which the original takes after it aimed, then this
    /// one's push.
    pub fn advance(&mut self, target: Target, velocity: Vec3, dt: f32) {
        self.offset -= self.offset * (dt * 5.0);
        self.swing -= self.swing * (2.0 * dt);
        self.swing += (velocity - self.velocity) * 0.1;
        self.velocity = velocity;
        self.offset += target.up * (self.swing.dot(target.forward) * 0.015);
        self.offset += target.up * (self.swing.dot(target.up) * -0.04);
    }

    /// [`Self::advance`] over `ticks` at once, of which only the last is known: the ones between
    /// spring back undisturbed and the last takes the whole change of velocity.
    pub fn advance_over(&mut self, ticks: u64, target: Target, velocity: Vec3, dt: f32) {
        for _ in 1..ticks {
            self.advance(target, self.velocity, dt);
        }
        self.advance(target, velocity, dt);
    }

    /// What the aim point is moved by.
    #[must_use]
    pub fn offset(&self) -> Vec3 {
        self.offset
    }
}

/// The view matrix for the cockpit view, its aim moved by `bob` ([`AimBob::offset`]).
///
/// `target.up` is the up vector, so the horizon rolls with the ship - which for
/// an in-cockpit view is not a choice at all, since the cockpit is bolted to the
/// hull.
///
/// `roll_phase` - `oag_physics::ShipState::roll_phase`, taken as a plain
/// `f32` for the reason [`Target`] already is one - rolls that up vector
/// further, about the view axis: `FUN_088455ec`'s own last step before
/// `Tripod_LookAt_q` is `up = Rot(craft[0x880] * 6.28) * up`, applied to the
/// same up vector `<InternalCamera headtilt>` would lean, and *alongside* it
/// rather than instead of it - see the module documentation for why
/// `headtilt` itself still is not applied. Only the eye's own basis is
/// rolled; [`eye`] and [`look_at_point`] read `target.up` unrolled, matching
/// the original, whose `row1` offsets both before this rotation is taken.
/// See `oag_race::roll`.
///
/// This call site inherits [`oag_race::roll::ROLL_DIRECTION`]'s sign (a left roll tips
/// the up vector left, as the hull rolls) on the argument that the VFPU register-naming ambiguity it settles is one
/// binary-wide fact rather than a per-call-site choice - `FUN_088455ec`'s own
/// `up = Rot(...) * up` was not itself captured, only the ship's display
/// matrix in `FUN_088418e0` was. Labelled here so that distinction is not
/// lost: the ship's roll is measured, the cockpit's is inferred from it.
#[must_use]
pub fn view(
    target: Target,
    params: &InternalParams,
    roll_phase: f32,
    camera_lean: f32,
    lift: f32,
    bob: Vec3,
) -> Mat4 {
    let eye = eye(target, params, lift);
    let aim = look_at_point(target, params, lift) + bob;
    let up = up(target, params, aim - eye, roll_phase, camera_lean);
    camera::look_at(eye, aim, up)
}

/// The up vector [`view`] looks along `dir` with: tilted by the lean, then rolled.
#[must_use]
pub fn up(
    target: Target,
    params: &InternalParams,
    dir: Vec3,
    roll_phase: f32,
    camera_lean: f32,
) -> Vec3 {
    let up = tilted_up(target, params, dir, camera_lean);
    if params.up_through_transpose {
        rolled_through_transpose(target, up, roll_phase)
    } else {
        oag_race::roll::rotation(target.forward, roll_phase) * up
    }
}

/// `up` rolled in the basis of the ship's side and `up` itself, taken into it and back by the
/// one matrix, as `FUN_088455ec` does (`docs/ghidra/functions/psp-pulse-usa/camera.md`, "The
/// tilt is applied twice, and the look-around offset").
///
/// The side leans on a tilted `up`, so its share of `up` is added on top: at no roll the
/// result is `up + side * side.dot(up)`. The direction of the roll is [`view`]'s own.
fn rolled_through_transpose(target: Target, up: Vec3, roll_phase: f32) -> Vec3 {
    let side = target.forward.cross(target.up) * HEADTILT_SIDE_SIGN;
    let (sin, cos) =
        oag_core::math::sin_cos(oag_race::roll::angle(roll_phase) * HEADTILT_SIDE_SIGN);
    let share = side.dot(up);
    side * (share * cos + sin) + up * (cos - share * sin)
}

/// The up vector after `<InternalCamera headtilt>`: `u = up - side * (lean *
/// headtilt)`, then `u` taken perpendicular to the view direction, as
/// `FUN_088455ec` does with `cross(d, cross(u, d))`.
///
/// `side` is the original's side row, which is this engine's left; see
/// [`HEADTILT_SIDE_SIGN`]. An absent `headtilt` tilts nothing, as the original
/// never reads one it was not given.
fn tilted_up(target: Target, params: &InternalParams, dir: Vec3, camera_lean: f32) -> Vec3 {
    let Some(headtilt) = params.headtilt.filter(|_| camera_lean != 0.0) else {
        return target.up;
    };
    let side = target.forward.cross(target.up) * HEADTILT_SIDE_SIGN;
    let u = target.up - side * (camera_lean * headtilt);
    let perp = u * dir.length_squared() - dir * dir.dot(u);
    perp.normalize_or_zero()
}

/// Which way the original's `craft+0x37c` side row points relative to this
/// engine's right (`forward x up`): **its left**, so `-1.0`.
///
/// The original's body row 0 is the ship's left: `oag-trace run --basis
/// left-up-forward` is the measured reading of the recorded `right_*` columns,
/// and a right-handed `+Y` up, `+Z` forward frame puts `up x forward` on the left
/// as well. So `up - side * (lean * headtilt)` is `up + right * (lean *
/// headtilt)` here: the view's up vector leans **into** the turn, which is also
/// what the arithmetic's own sign pattern (a positive stick gives a positive lean)
/// predicts. The recorded tripod up is consistent with this sign and scale
/// (`camera.md`, "headtilt") but the fit leaves too much unexplained to prove it:
/// the evidence is the instruction-level minus and the measured basis reading.
pub const HEADTILT_SIDE_SIGN: f32 = -1.0;

#[cfg(test)]
mod tests {
    use super::*;

    /// A ship at the origin facing +X, upright. No number here claims to be the
    /// game's; they are round values picked to make the geometry readable.
    fn target() -> Target {
        Target {
            position: Vec3::ZERO,
            forward: Vec3::X,
            up: Vec3::Y,
        }
    }

    fn params() -> InternalParams {
        InternalParams {
            fov: 65.0,
            headtilt: Some(7.0),
            height: 2.0,
            length: 3.0,
            pitch: 0.0,
            up_through_transpose: false,
        }
    }

    /// The sign that is cheapest to get backwards, and the one the original's
    /// own measured sample pins: the cockpit is at the **nose**, not behind.
    #[test]
    fn the_eye_sits_ahead_of_the_ship_by_length() {
        assert_eq!(eye(target(), &params(), 0.0), Vec3::new(3.0, 2.0, 0.0));
    }

    /// A Quake's wave height lifts the eye along the ship's up, and the aim point
    /// with it (`eye + forward * 10 + up * pitch`).
    #[test]
    fn the_wave_height_lifts_the_eye_and_the_aim_point_along_up() {
        let lifted = eye(target(), &params(), 1.5) - eye(target(), &params(), 0.0);
        assert_eq!(lifted, Vec3::new(0.0, 1.5, 0.0));
        let aim = look_at_point(target(), &params(), 1.5) - look_at_point(target(), &params(), 0.0);
        assert_eq!(aim, lifted);
        let tilted_ship = Target {
            up: Vec3::Z,
            ..target()
        };
        assert_eq!(
            eye(tilted_ship, &params(), 1.5) - eye(tilted_ship, &params(), 0.0),
            Vec3::new(0.0, 0.0, 1.5)
        );
    }

    #[test]
    fn a_zero_offset_block_puts_the_eye_on_the_ship() {
        let params = InternalParams {
            height: 0.0,
            length: 0.0,
            ..params()
        };
        assert_eq!(eye(target(), &params, 0.0), Vec3::ZERO);
    }

    #[test]
    fn the_aim_point_is_ten_units_ahead_of_the_eye() {
        let params = params();
        let ahead = look_at_point(target(), &params, 0.0);
        assert_eq!(ahead, Vec3::new(3.0 + AIM_DISTANCE, 2.0, 0.0));
    }

    /// `pitch` is a rise over `AIM_DISTANCE`, so it moves the aim point and not
    /// the eye - which is what makes it an offset rather than an angle.
    #[test]
    fn pitch_raises_the_aim_point_and_leaves_the_eye_alone() {
        let flat = params();
        let tilted = InternalParams { pitch: 1.0, ..flat };
        assert_eq!(eye(target(), &tilted, 0.0), eye(target(), &flat, 0.0));

        let raised = look_at_point(target(), &tilted, 0.0) - look_at_point(target(), &flat, 0.0);
        assert_eq!(raised, Vec3::Y);
        // And the angle it produces is `atan(pitch / AIM_DISTANCE)`, stated as a
        // test because reading the attribute as degrees is the mistake this
        // module exists to prevent.
        let angle = (1.0f32 / AIM_DISTANCE).atan();
        assert!((angle - 0.09966865f32).abs() < 1e-6, "{angle}");
    }

    /// Everything is taken in the ship's own frame, so an inverted craft's
    /// cockpit is still in its cockpit.
    #[test]
    fn an_inverted_ship_keeps_its_offsets_in_its_own_frame() {
        let target = Target {
            position: Vec3::ZERO,
            forward: Vec3::X,
            up: -Vec3::Y,
        };
        let params = params();
        assert_eq!(eye(target, &params, 0.0), Vec3::new(3.0, -2.0, 0.0));
    }

    /// The view has to look at what `look_at_point` reports: the eye maps to the
    /// origin of view space and the aim point onto the negative Z axis, which is
    /// the convention `oag_core::math::camera` is right-handed about.
    #[test]
    fn the_view_matrix_looks_from_the_eye_at_the_aim_point() {
        let params = params();
        let target = target();
        let matrix = view(target, &params, 0.0, 0.0, 0.0, Vec3::ZERO);

        let at_eye = matrix.transform_point3(eye(target, &params, 0.0));
        assert!(at_eye.length() < 1e-5, "{at_eye}");

        let at_aim = matrix.transform_point3(look_at_point(target, &params, 0.0));
        assert!(at_aim.x.abs() < 1e-4 && at_aim.y.abs() < 1e-4, "{at_aim}");
        assert!(at_aim.z < 0.0, "the aim point is down -Z: {at_aim}");
    }

    /// A level stick leans nothing, whatever the ship authors, so a straight run
    /// draws what it drew before the lean landed.
    #[test]
    fn a_centred_stick_changes_nothing() {
        let tilted = InternalParams {
            headtilt: Some(45.0),
            ..params()
        };
        assert_eq!(
            view(target(), &tilted, 0.0, 0.0, 0.0, Vec3::ZERO),
            view(target(), &params(), 0.0, 0.0, 0.0, Vec3::ZERO)
        );
    }

    /// The lean is `up - side * lean * headtilt`: a positive lean moves the up
    /// vector off the ship's up, sideways, by `lean * headtilt` before it is
    /// renormalised, and a ship that authors no `headtilt` is left alone.
    #[test]
    fn the_lean_tilts_the_up_vector_by_lean_times_headtilt() {
        let target = target();
        let tilted = InternalParams {
            headtilt: Some(0.5),
            pitch: 0.0,
            ..params()
        };
        let up = tilted_up(target, &tilted, Vec3::X * 10.0, 0.4);
        let side = target.forward.cross(target.up) * HEADTILT_SIDE_SIGN;
        let expect = (target.up - side * 0.2).normalize();
        assert!((up - expect).length() < 1.0e-6, "{up} vs {expect}");
        assert!(
            up.dot(target.forward.cross(target.up)) > 0.0,
            "a positive lean tips the up vector toward the ship's right: {up}"
        );
        let none = InternalParams {
            headtilt: None,
            ..tilted
        };
        assert_eq!(tilted_up(target, &none, Vec3::X, 0.4), target.up);
        assert_ne!(
            view(target, &tilted, 0.0, 0.4, 0.0, Vec3::ZERO),
            view(target, &tilted, 0.0, 0.0, 0.0, Vec3::ZERO)
        );
    }

    /// Through the transposed basis the tilt lands a second time, near twice the authored one
    /// and short of it; a level head is left alone, and the roll turns the way it always did.
    #[test]
    fn the_transposed_basis_tilts_a_second_time() {
        let target = target();
        let once = InternalParams {
            headtilt: Some(0.3),
            ..params()
        };
        let twice = InternalParams {
            up_through_transpose: true,
            ..once
        };
        let lean_of = |params: &InternalParams, lean: f32| {
            let up = view(target, params, 0.0, lean, 0.0, Vec3::ZERO)
                .row(1)
                .truncate();
            up.dot(target.forward.cross(target.up)) / up.dot(target.up)
        };
        // up' = (0.24, 1) / n over (right, up), plus right * 0.24 / n.
        assert!((lean_of(&once, 0.8) - 0.24).abs() < 1.0e-5);
        assert!((lean_of(&twice, 0.8) - 0.48).abs() < 1.0e-5);
        assert_eq!(lean_of(&twice, 0.0), 0.0);

        for phase in [-0.7, -0.2, 0.3, 0.6] {
            let gap = view(target, &once, phase, 0.0, 0.0, Vec3::ZERO)
                - view(target, &twice, phase, 0.0, 0.0, Vec3::ZERO);
            assert!(gap.abs_diff_eq(Mat4::ZERO, 1.0e-5), "phase {phase}: {gap}");
        }
    }

    /// The original's own cockpit through a loop, six ticks of a capture
    /// (`docs/ghidra/functions/psp-pulse-usa/camera.md`, "The tilt is applied twice"): the craft
    /// authors a tilt of 0.3, and only the transposed basis lands on the recorded up.
    #[test]
    fn the_transposed_basis_is_the_originals_recorded_up() {
        // Lean, the craft's forward and up, the camera's direction and up.
        let recorded = [
            (
                -0.755213,
                Vec3::new(-0.897169, 0.147922, 0.41618),
                Vec3::new(0.141756, 0.988838, -0.045873),
                Vec3::new(-0.900499, 0.12181, 0.417449),
                Vec3::new(0.280326, 0.896489, 0.343112),
            ),
            (
                -0.553833,
                Vec3::new(-0.989755, -0.066523, -0.126331),
                Vec3::new(-0.056425, 0.995042, -0.081898),
                Vec3::new(-0.990565, -0.050008, -0.127591),
                Vec3::new(-0.079301, 0.968495, 0.23607),
            ),
            (
                -0.431139,
                Vec3::new(0.979594, 0.198476, -0.03168),
                Vec3::new(-0.195169, 0.976995, 0.085968),
                Vec3::new(0.979423, 0.19929, -0.031846),
                Vec3::new(-0.201805, 0.965233, -0.166131),
            ),
            (
                0.550183,
                Vec3::new(-0.235354, -0.012964, 0.971823),
                Vec3::new(-0.423273, 0.901473, -0.090482),
                Vec3::new(-0.218696, -0.047913, 0.974616),
                Vec3::new(-0.684723, 0.71914, -0.118293),
            ),
            (
                0.679876,
                Vec3::new(-0.69404, -0.07878, -0.715613),
                Vec3::new(-0.097188, 0.995148, -0.015294),
                Vec3::new(-0.695127, -0.068095, -0.715654),
                Vec3::new(0.186338, 0.944412, -0.270856),
            ),
            (
                0.83464,
                Vec3::new(-0.903735, -0.216243, -0.369463),
                Vec3::new(-0.155993, 0.970051, -0.18619),
                Vec3::new(-0.910646, -0.164282, -0.379124),
                Vec3::new(0.082622, 0.826628, -0.55665),
            ),
        ];
        let once = InternalParams {
            headtilt: Some(0.3),
            ..params()
        };
        let twice = InternalParams {
            up_through_transpose: true,
            ..once
        };
        for (lean, forward, craft_up, dir, wanted) in recorded {
            let craft = Target {
                position: Vec3::ZERO,
                forward,
                up: craft_up,
            };
            let off = |params: &InternalParams| {
                let up = up(craft, params, dir, 0.0, lean);
                up.reject_from(dir).angle_between(wanted).to_degrees()
            };
            assert!(off(&twice) < 0.05, "lean {lean}: {} degrees", off(&twice));
            assert!(off(&once) > 2.0, "lean {lean}: {} degrees", off(&once));
        }
    }

    /// Speeding up lifts the aim, being thrown up lowers it, and both spring back.
    #[test]
    fn the_aim_bobs_with_the_crafts_acceleration() {
        let dt = 1.0 / 60.0;
        let mut bob = AimBob::at(Vec3::X * 50.0);
        bob.advance(target(), Vec3::X * 50.0, dt);
        assert_eq!(bob.offset(), Vec3::ZERO, "a steady craft");
        bob.advance(target(), Vec3::X * 60.0, dt);
        assert!((bob.offset() - Vec3::Y * 0.015).length() < 1.0e-6);

        let mut thrown = AimBob::at(Vec3::ZERO);
        thrown.advance(target(), Vec3::Y * 10.0, dt);
        assert!((thrown.offset() - Vec3::Y * -0.04).length() < 1.0e-6);
        for _ in 0..600 {
            thrown.advance(target(), Vec3::Y * 10.0, dt);
        }
        assert!(thrown.offset().length() < 1.0e-6, "{}", thrown.offset());

        let aimed = view(target(), &params(), 0.0, 0.0, 0.0, Vec3::Y);
        let risen = InternalParams {
            pitch: 1.0,
            ..params()
        };
        assert_eq!(aimed, view(target(), &risen, 0.0, 0.0, 0.0, Vec3::ZERO));
    }

    /// A zero roll phase changes nothing, so a race that never rolls draws
    /// exactly what it drew before this landed: `ease(0.0)` is exactly `0.0`
    /// and rotating by an angle of exactly `0.0` is the identity.
    #[test]
    fn a_level_roll_phase_changes_nothing() {
        let target = target();
        let params = params();
        assert_eq!(
            view(target, &params, 0.0, 0.0, 0.0, Vec3::ZERO),
            camera::look_at(
                eye(target, &params, 0.0),
                look_at_point(target, &params, 0.0),
                target.up
            )
        );
    }

    /// The roll moves the eye and the aim point nowhere - only the final up
    /// vector - which is what makes it a camera roll and not a
    /// repositioning. Matches the original: `row1`, the unrolled up axis, is
    /// what `eye` and `look_at_point` are built from, and the rotation is
    /// taken after, so a rolled view still puts the eye at view space's
    /// origin and the aim point the same distance down `-Z`.
    #[test]
    fn the_roll_moves_neither_the_eye_nor_the_aim_point() {
        let target = target();
        let params = params();
        let matrix = view(target, &params, 0.4, 0.0, 0.0, Vec3::ZERO);

        let at_eye = matrix.transform_point3(eye(target, &params, 0.0));
        assert!(at_eye.length() < 1e-4, "{at_eye}");

        let at_aim = matrix.transform_point3(look_at_point(target, &params, 0.0));
        let unrolled_aim = view(target, &params, 0.0, 0.0, 0.0, Vec3::ZERO)
            .transform_point3(look_at_point(target, &params, 0.0));
        assert!(
            (at_aim.length() - unrolled_aim.length()).abs() < 1e-4,
            "at_aim = {at_aim}, unrolled_aim = {unrolled_aim}"
        );
    }

    /// Rolling by a full turn's worth of phase in each direction produces
    /// opposite views - sign-agnostic on purpose, the same reasoning
    /// `oag_race::roll::ROLL_DIRECTION`'s own test gives.
    #[test]
    fn opposite_roll_phases_produce_different_and_symmetric_views() {
        let target = target();
        let params = params();
        let level = view(target, &params, 0.0, 0.0, 0.0, Vec3::ZERO);
        let rolled_one_way = view(target, &params, 0.5, 0.0, 0.0, Vec3::ZERO);
        let rolled_the_other_way = view(target, &params, -0.5, 0.0, 0.0, Vec3::ZERO);
        assert_ne!(level, rolled_one_way);
        assert_ne!(rolled_one_way, rolled_the_other_way);
    }
}
