//! The integrator: three explicit Euler sub-steps of `dt/3`.
//!
//! ```text
//! dt = clamp(measured_dt, 0, 0.06666)
//! evaluate all forces once at full dt
//! integrate 3 explicit Euler sub-steps of dt/3
//! ```
//!
//! From `docs/physics/README.md`, which resolved the question
//! `docs/architecture/adr/0007-fixed-timestep-vs-original.md` left open: the craft path does
//! **not** sub-step at 1/60. The count is fixed at three and the size is `dt/3`, so the
//! original's ship handling is frame-rate dependent; at this project's fixed 60 Hz it
//! degenerates to three sub-steps of 1/180, which is what the original does at its target
//! frame rate.
//!
//! That is Pulse's integrator and Pure's. Wipeout HD's, 2048's and Omega's take the frame in
//! **one** Euler step ([`crate::laws::Laws::integrator_steps`]).
//!
//! # The loop lives here and nowhere else
//!
//! [`crate::forces::evaluate`] has no loop; this module has the loop and cannot evaluate a
//! force, as [`integrate`] is handed a [`Body`], not a ship, parameter set or raycaster.
//! Re-evaluating forces per sub-step is the obvious "improvement" and wrong; the split makes it
//! unavailable rather than merely discouraged.
//!
//! # That split decides the stability margin
//!
//! The acceleration is computed once from the frame's starting state and held, so a stiff
//! term's stability is governed by the **frame** `H = dt`, not the sub-step `H/3`: sub-stepping
//! refines where the state lands, it does not refresh the force. For `a = -k*theta -
//! c*theta_dot`:
//!
//! ```text
//! det = (1 - k*H^2/3)(1 - c*H) + k*H^2 - c*k*H^3/3      stable while det <= 1
//!     <=>  c >= (2/3) * k * H   <=>   H <= 3c / (2k)
//! ```
//!
//! a **stricter** bound than the `h <= c/k` of a force per sub-step. For the alignment torque
//! that is an 11 % overshoot against a 2.22x one (worked numbers and the confirming
//! measurement: `docs/physics/README.md`, "Alignment gain: the measurements behind the
//! numbers", and [`crate::hover::ALIGNMENT_GAIN`]). Anyone re-deriving a stability margin for
//! a term in this engine starts here.

#[cfg(target_os = "psp")]
use oag_core::math::PspSqrt as _;
use oag_core::math::{Quat, Vec3};

use crate::collide::Raycaster;
use crate::forces::{self, Environment, Evaluated};
use crate::hover;
use crate::laws::{BodyDamping, Laws};
use crate::params::Handling;
use crate::ship::{Body, InertiaFrame, MAX_DT, ShipControls, ShipState};
use crate::wall::{self, OpeningClip};

/// Clamps a measured frame delta to what the original will integrate:
/// `clamp(measured_dt, 0, MAX_DT)`. A `NaN` stays `NaN` on purpose: a broken clock should
/// show as a broken simulation, not a ship that quietly stops.
#[must_use]
pub fn clamp_dt(measured_dt: f32) -> f32 {
    measured_dt.clamp(0.0, MAX_DT)
}

/// Integrates a body over `dt` in [`SUBSTEPS`] explicit Euler sub-steps.
///
/// Force and torque become accelerations **once**, from the state at the start of the frame,
/// and every sub-step reuses them. The accumulators are not cleared ([`step`]).
///
/// # Explicit, not semi-implicit
///
/// Each sub-step reads start-of-sub-step values for *both* updates: position advances by the
/// old velocity, then velocity by the acceleration. `v += a*h` then `p += v*h` is
/// semi-implicit (symplectic) Euler, a different integrator with different stability, which
/// one writes by reflex and the page does not specify.
///
/// # The angular-velocity sign convention, a whole-crate contract
///
/// This uses the **textbook** derivative, `q' = (omega as a pure quaternion) * q / 2`
/// (`e' = omega x e` on the basis rows). **The original does not**: `Body_Integrate`'s skew
/// matrix, with its base constants confirmed zero, builds `d(row0) = h * (-z * row1 + y *
/// row2)`, i.e. `e' = e x omega`. The engine's angular velocity is the negation of this one,
/// `w_game = -w_physics`, consistently everywhere.
///
/// That explains two apparent errors: `Body_AddForceAtPoint` computing torque as `F x r`, and
/// the alignment being `-400 * cross(up, avgNormal)`; under `w_game = -w_physics` both equal
/// the textbook `r x F` and `+400 * cross(up, n)`. Nothing in the original is inverted. The
/// two candidates hunted (a pre-negated force at the call site, the matrix at `body+0xc0`) are
/// ruled out, the latter because it is the basis's rotation inverse and a determinant of `+1`
/// cannot flip a sign. **This is not the handedness question**, separately settled:
/// `cross(row0, row1) = row2` on the PSP measurement, and the PS2's orthonormaliser rebuilds
/// `row0 = row1 x row2`, the same statement.
///
/// # The rule, and what breaks if it is half-applied
///
/// Exactly **one** flip, applied consistently: every torque expression inherited from the
/// disassembly is negated once on the way in. Today three places:
///
/// - [`crate::ship::Body::add_force_at_point`], `r x F` against a read `F x r`.
/// - [`crate::hover::ALIGNMENT_GAIN`], `+400` against a read `-400`.
/// - [`crate::passive::WEATHERVANE_GROUND`], `+0.1` against a read `-0.1`.
///
/// Each carries its own sound local argument, but they are **one convention**, not three
/// coincidences, and "correcting" any one back to the literal gives **unconditional
/// divergence**, not the mild instability of a mistuned magnitude.
/// `crate::ship::tests::a_force_at_a_point_makes_torque_the_textbook_way_round` pins the
/// first. Angular damping is excluded: `tau = -c * w` is a negative multiple of `w` under
/// either convention, so [`crate::passive::angular_damping`] is right and must not be flipped.
///
/// # Angular integration, in the title's [`InertiaFrame`]
///
/// Torque is world space. A zero inertia component contributes zero acceleration, not
/// infinity, so a zeroed parameter set is safe. The diagonal is applied in one of two frames:
///
/// - [`InertiaFrame::World`], Pulse's: `Body_Integrate`'s `R I R^T` is only the trip in and out
///   of the frame its fields are stored in, so the engine divides a world torque by a
///   world-axis constant. It explains `100.00 %` of the recorded momentum column on three
///   Talon's Junction captures (`docs/physics/cornering-ground-truth.md`, "The tensor is a
///   world-axis diagonal"), and on Fort Gale Black's banked ramp and jump it halves the
///   one-step yaw and roll residual of the original's own frames and takes an open-loop
///   rollout's vertical velocity error 30 ticks after lift-off from `12.4` to `1.5`
///   (`docs/physics/airborne-ground-truth.md`). Under player input on the same ramp it
///   cuts the median one-step residual on every axis but the grounded pitch, which does not
///   depend on the frame (air yaw `0.384` to `0.032`). Confidence 93.
/// - [`InertiaFrame::Body`], Wipeout HD's: it rotates the body tensor, `body+0x50` read live as
///   `R I R^T` (`docs/ghidra/functions/ps3-hdfury-eu/craft-inertia.md`). The torque is rotated
///   into the body, divided component-wise and rotated back once, using the frame's starting
///   orientation.
///
/// On a level craft the two agree exactly (`diag(a, b, a)` is yaw-invariant); they part under
/// pitch and roll. Neither carries a gyroscopic `omega x (I omega)` term, and the rotation is
/// evaluated once per frame.
///
/// The orientation advances by `q + 0.5 * (omega as a pure quaternion) * q * h` and is
/// **renormalised every sub-step**: explicit Euler grows a quaternion's norm, and drifting for
/// three sub-steps would put the error into the next sub-step's `up` axis. `sin`/`cos` of the
/// angle would be more accurate but transcendentals resolve to the platform's libm, a
/// portability risk (`docs/architecture/determinism.md`).
///
/// # The body's own damping
///
/// After the forces, each sub-step takes `damping` off both velocities, `v -= v * h * c`, as
/// the original's `Body_Integrate` does with the pair of coefficients its body carries
/// ([`BodyDamping`]). A zero coefficient skips the subtraction, so a title without it
/// integrates bit for bit as before.
pub fn integrate(body: &mut Body, frame: InertiaFrame, damping: BodyDamping, dt: f32) {
    let laws = Laws {
        body_damping: damping,
        ..Laws::PULSE
    };
    integrate_under(body, frame, &laws, dt);
}

/// [`integrate`] under a title's laws: its damping, its count of sub-steps
/// ([`Laws::integrator_steps`]) and which frame keeps the angular momentum while the body turns
/// ([`Laws::momentum_rides_body`]).
///
/// The count is not a precision setting. Position advances by the velocity of the start of each
/// sub-step, so `n` of them put the body `a * dt^2 * (n - 1) / 2n` further along its
/// acceleration than one does, and that is part of how deep a craft pressed against a wall sits
/// in it.
pub fn integrate_under(body: &mut Body, frame: InertiaFrame, laws: &Laws, dt: f32) {
    let damping = laws.body_damping;
    let steps = laws.integrator_steps;
    debug_assert!(steps > 0, "an integrator that takes no step");
    // A `NaN` or infinite delta is a no-op, not a body full of `NaN`. `clamp_dt` preserves a
    // `NaN` so a broken clock is visible at the boundary; past this point it would poison the
    // snapshot with no way back to its cause.
    if dt <= 0.0 || !dt.is_finite() {
        return;
    }

    let acceleration = if body.mass > 0.0 {
        body.force / body.mass
    } else {
        Vec3::ZERO
    };

    let angular_acceleration = match frame {
        InertiaFrame::World => divide_by_inertia(body.torque, body.inertia),
        InertiaFrame::Body => {
            let local_torque = body.orientation.inverse() * body.torque;
            body.orientation * divide_by_inertia(local_torque, body.inertia)
        }
    };

    let h = dt / (steps as f32);

    for _ in 0..steps {
        let velocity = body.linear_velocity;
        let angular_velocity = body.angular_velocity;

        body.position += velocity * h;
        body.linear_velocity = damped(velocity + acceleration * h, h, damping.linear);

        let before = body.orientation;
        body.orientation = turned(before, angular_velocity, h);
        if laws.momentum_rides_body {
            let momentum = before.inverse() * (angular_velocity * body.inertia);
            let carried = body.orientation * momentum + body.torque * h;
            body.angular_velocity =
                divide_by_inertia(damped(carried, h, damping.angular), body.inertia);
            continue;
        }
        body.angular_velocity = damped(
            angular_velocity + angular_acceleration * h,
            h,
            damping.angular,
        );
    }
}

/// `orientation` turned at the world-axis `rate` for `h` seconds, one Euler step of the quaternion.
pub(crate) fn turned(orientation: Quat, rate: Vec3, h: f32) -> Quat {
    let spin = Quat::from_xyzw(rate.x, rate.y, rate.z, 0.0);
    let derivative = spin * orientation * 0.5;
    normalise_or_identity(orientation + derivative * h)
}

/// `v - v * h * c`, in the original's order; `v` untouched for a zero coefficient.
fn damped(velocity: Vec3, h: f32, coefficient: f32) -> Vec3 {
    if coefficient == 0.0 {
        velocity
    } else {
        velocity - velocity * h * coefficient
    }
}

/// `torque / inertia` component-wise, a zero axis giving zero.
fn divide_by_inertia(torque: Vec3, inertia: Vec3) -> Vec3 {
    Vec3::new(
        divide_or_zero(torque.x, inertia.x),
        divide_or_zero(torque.y, inertia.y),
        divide_or_zero(torque.z, inertia.z),
    )
}

/// Component-wise division that treats a zero denominator as a zero result.
fn divide_or_zero(numerator: f32, denominator: f32) -> f32 {
    if denominator > 0.0 {
        numerator / denominator
    } else {
        0.0
    }
}

/// Normalises a quaternion, falling back to the identity for a degenerate one that a hard
/// Euler sub-step spin would otherwise turn into `NaN` for the whole snapshot.
fn normalise_or_identity(q: Quat) -> Quat {
    let length_squared = q.length_squared();
    if length_squared > 0.0 && length_squared.is_finite() {
        q / length_squared.sqrt()
    } else {
        Quat::IDENTITY
    }
}

/// The clip the title's step opens with. Pulse's moves the body here; Omega's returns its move,
/// for the caller to apply after the forces ([`wall::slowing_clip`]).
pub fn open_step<R: Raycaster + ?Sized>(
    state: &mut ShipState,
    handling: &Handling,
    env: &Environment,
    raycaster: &R,
    dt: f32,
) -> Vec3 {
    match env.laws.opening_clip {
        OpeningClip::Back => {
            wall::pre_integration_clip(state, handling, env, raycaster, dt);
            Vec3::ZERO
        }
        OpeningClip::Slowing => wall::slowing_clip(state, handling, env, raycaster, dt),
    }
}

/// One frame: clamp, evaluate once, integrate in the title's number of sub-steps.
///
/// Returns what the force evaluation produced, for tests and debug views. The accumulators
/// are cleared at the top of the frame and left populated on exit.
///
/// `state.body.mass` is what the integrator divides by and `handling.physical.mass` what the
/// hover spring multiplies by: one quantity stored twice, kept equal by the caller (the
/// `oag-gameplay` integration layer sets both). Nothing copies one over the other, because a
/// mismatch is a bug worth seeing.
///
/// # The wall constraint runs last
///
/// After the body moves, [`crate::wall::resolve`] pushes the hull out of any non-hoverable
/// surface and removes the inward velocity. A projection, not a force term: a contact spring
/// stiff enough to stop a ship in one frame is the stiffness a force held across three
/// sub-steps cannot carry. The sweep starts from the position **after** force evaluation,
/// because the hover path's penetration escape is a deliberate teleport and sweeping across it
/// would invent a contact.
///
/// # The energy pool is charged after the contacts are resolved
///
/// [`crate::damage`] turns the frame's contact impulses into a subtraction from
/// [`ShipState::shield`]. It runs here because its input, `WallResponse::impulse_sum`, is
/// derived state a caller is told not to read, and a pool written outside this crate is a
/// field the determinism gate cannot see. The original does the same at the same point
/// (`FUN_088418e0`'s contact loop over the ring the step just filled). [`Evaluated::shield`]
/// carries what it did; ignoring it loses a sound cue only.
pub fn step<R: Raycaster + ?Sized>(
    state: &mut ShipState,
    controls: &ShipControls,
    handling: &Handling,
    env: &Environment,
    raycaster: &R,
    measured_dt: f32,
) -> Evaluated {
    let _span = crate::tick_span::enter(crate::tick_span::Part::Physics);
    let dt = clamp_dt(measured_dt);

    state.body.clear_accumulators();
    // Last step's wall contacts' torque, which the original's integrator reads after its
    // accumulators were cleared ([`ShipState::wall_torque`]).
    state.body.torque += state.wall_torque;
    state.wall_torque = Vec3::ZERO;
    #[cfg(feature = "moving-parts")]
    let (moves, from) = (raycaster.moves(), state.body.position);
    let clipped = open_step(state, handling, env, raycaster, dt);
    #[cfg(feature = "moving-parts")]
    let floor = moves.then(|| hover::carry::onto(state, handling, env, raycaster, dt));
    let mut evaluated = forces::evaluate(state, controls, handling, env, raycaster, dt);
    #[cfg(feature = "moving-parts")]
    if let Some(floor) = floor {
        floor.off(&mut state.body);
    }
    state.body.position += clipped;

    let before_integration = state.body.position;
    integrate_under(&mut state.body, state.inertia_frame, &env.laws, dt);

    // **Ours, the only mechanism this crate adds rather than reproduces.** The recovered
    // contact test casts downward only, so a hull that crosses a surface between ticks stays
    // on the wrong side and no probe can find its way back ([`hover::sweep`]).
    //
    // Not on a title whose opening clip takes the speed off a craft about to cross: its centre
    // never passes a surface.
    //
    // Unconditional otherwise. Gating on `state.grounded == 0` was exactly wrong: `evaluate` sets it
    // *before* the integrator moves the craft, so on the tick the hull crosses the surface it
    // still reads the contact from the way in.
    if env.laws.opening_clip == OpeningClip::Back
        && let Some((correction, velocity)) =
            hover::sweep(state, env, raycaster, before_integration)
    {
        state.body.position += correction;
        state.body.linear_velocity = velocity;
    }

    #[cfg(feature = "moving-parts")]
    if moves {
        wall::moving::set_back(state, handling, env, raycaster, from);
    }
    evaluated.wall = wall::resolve(state, handling, env, raycaster);
    #[cfg(feature = "moving-parts")]
    if moves {
        evaluated.wall.caught = wall::moving::caught(state, handling, env, raycaster, from);
    }
    // `Ship_ApplyCollisionImpulse`'s port: consumes `state.pending_impulse` every tick, as the
    // original does for `entity->0x4c + 0x110` (`FUN_0883f540`, unconditionally per ship).
    // The axis it drains along is the title's (`crate::laws::Laws::pending_impulse_on_side`).
    wall::apply_pending_impulse(state, env.laws.pending_impulse_on_side);
    evaluated.shield = crate::damage::apply_contact(
        state,
        &handling.dimensions,
        &evaluated.wall,
        env.damage_rules,
    );
    crate::damage::regenerate(state, &handling.dimensions, env.damage_rules, dt);
    crate::damage::advance_state(state, dt, &env.destroy_sequence);
    // After `evaluate`, so the tick a pickup is fired on gets the boost (`advance_turbo`).
    crate::engine::advance_turbo(state, dt);
    // After `apply_contact`, so the tick a Shield is fired on is protected, not skipped: same
    // argument, as the damage path reads this timer.
    crate::damage::advance_shield_pickup(state, dt);

    evaluated
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_delta_is_clamped_to_what_the_original_integrates() {
        assert_eq!(clamp_dt(-1.0), 0.0);
        assert_eq!(clamp_dt(0.0), 0.0);
        assert_eq!(clamp_dt(1.0 / 60.0), 1.0 / 60.0);
        assert_eq!(clamp_dt(10.0), MAX_DT);
    }

    #[test]
    fn a_sixtieth_of_a_second_is_never_clamped() {
        const { assert!(1.0f32 / 60.0 < MAX_DT) };
        assert_eq!(clamp_dt(1.0 / 60.0), 1.0 / 60.0);
    }

    /// Explicit Euler advances position by the *old* velocity, so after one frame
    /// from rest under a constant acceleration the position has not moved yet
    /// while the velocity has. Semi-implicit Euler would have moved it.
    #[test]
    fn the_first_frame_from_rest_changes_velocity_before_position() {
        let mut body = Body {
            force: Vec3::new(0.0, 3.0, 0.0),
            ..Body::default()
        };
        integrate(&mut body, InertiaFrame::World, BodyDamping::NONE, 3.0);

        // Three sub-steps of h = 1.0 at an acceleration of 3. Position advances by
        // the velocity the sub-step *started* with, so by 0, then 3, then 6: nine
        // units. Semi-implicit Euler would advance by 3, 6, then 9 and finish at
        // eighteen, which is what this test exists to exclude.
        assert_eq!(body.linear_velocity, Vec3::new(0.0, 9.0, 0.0));
        assert_eq!(body.position, Vec3::new(0.0, 9.0, 0.0));
    }

    #[test]
    fn a_zero_delta_is_a_no_op() {
        let before = Body {
            linear_velocity: Vec3::new(1.0, 2.0, 3.0),
            angular_velocity: Vec3::new(0.1, 0.2, 0.3),
            force: Vec3::new(4.0, 5.0, 6.0),
            torque: Vec3::new(0.4, 0.5, 0.6),
            ..Body::default()
        };
        let mut after = before;
        integrate(&mut after, InertiaFrame::World, BodyDamping::NONE, 0.0);
        assert_eq!(after, before);
    }

    #[test]
    fn a_negative_delta_is_a_no_op() {
        let before = Body {
            force: Vec3::new(0.0, 1.0, 0.0),
            ..Body::default()
        };
        let mut after = before;
        integrate(&mut after, InertiaFrame::World, BodyDamping::NONE, -0.5);
        assert_eq!(after, before);
    }

    #[test]
    fn a_massless_body_does_not_accelerate_to_infinity() {
        let mut body = Body {
            mass: 0.0,
            force: Vec3::new(0.0, 1.0, 0.0),
            ..Body::default()
        };
        integrate(
            &mut body,
            InertiaFrame::World,
            BodyDamping::NONE,
            1.0 / 60.0,
        );
        assert_eq!(body.linear_velocity, Vec3::ZERO);
        assert!(body.position.is_finite());
    }

    #[test]
    fn a_body_with_no_inertia_does_not_spin_up_to_infinity() {
        let mut body = Body {
            inertia: Vec3::ZERO,
            torque: Vec3::new(0.0, 1.0, 0.0),
            ..Body::default()
        };
        integrate(
            &mut body,
            InertiaFrame::World,
            BodyDamping::NONE,
            1.0 / 60.0,
        );
        assert_eq!(body.angular_velocity, Vec3::ZERO);
        assert_eq!(body.orientation, Quat::IDENTITY);
    }

    #[test]
    fn the_orientation_stays_a_unit_quaternion_over_many_frames() {
        let mut body = Body {
            angular_velocity: Vec3::new(3.0, -7.0, 11.0),
            ..Body::default()
        };
        for _ in 0..6000 {
            integrate(
                &mut body,
                InertiaFrame::World,
                BodyDamping::NONE,
                1.0 / 60.0,
            );
        }
        assert!(
            (body.orientation.length() - 1.0).abs() < 1e-4,
            "length drifted to {}",
            body.orientation.length()
        );
    }

    #[test]
    fn a_torque_free_body_keeps_its_angular_velocity() {
        let mut body = Body {
            angular_velocity: Vec3::new(0.0, 1.0, 0.0),
            ..Body::default()
        };
        integrate(
            &mut body,
            InertiaFrame::World,
            BodyDamping::NONE,
            1.0 / 60.0,
        );
        assert_eq!(body.angular_velocity, Vec3::new(0.0, 1.0, 0.0));
    }

    /// The sub-step count is fixed at three, so an integration of `dt` is not the
    /// same as three integrations of `dt/3` - the latter is nine sub-steps. Pinned
    /// because the difference is the whole reason the count matters.
    #[test]
    fn three_sub_steps_of_a_third_are_not_the_same_as_nine() {
        let start = Body {
            force: Vec3::new(0.0, 1.0, 0.0),
            ..Body::default()
        };

        let mut one_frame = start;
        integrate(&mut one_frame, InertiaFrame::World, BodyDamping::NONE, 0.03);

        let mut three_frames = start;
        for _ in 0..3 {
            integrate(
                &mut three_frames,
                InertiaFrame::World,
                BodyDamping::NONE,
                0.01,
            );
        }

        assert_ne!(one_frame.position, three_frames.position);
    }

    /// With the momentum riding the body, a turn carries it: a yawing craft with a pitch rate
    /// keeps that rate about its own right axis, where Pulse's world-axis rate stays put.
    #[test]
    fn a_momentum_that_rides_the_body_turns_with_it() {
        let laws = Laws {
            integrator_steps: 1,
            body_damping: BodyDamping::NONE,
            momentum_rides_body: true,
            ..Laws::PULSE
        };
        let start = Body {
            angular_velocity: Vec3::new(0.2, 1.5, 0.0),
            inertia: Vec3::new(17.333, 24.0, 17.333),
            ..Body::default()
        };
        let mut body = start;
        integrate_under(&mut body, InertiaFrame::World, &laws, 0.02);
        let local =
            |body: &Body| body.orientation.inverse() * (body.angular_velocity * body.inertia);
        let (before, after) = (local(&start), local(&body));
        assert!(
            (after - before).length() < 1.0e-4,
            "{before:?} to {after:?}"
        );
        assert!(
            body.angular_velocity.z.abs() > 1.0e-3,
            "the world rate moved"
        );

        let mut pulse = start;
        integrate(&mut pulse, InertiaFrame::World, BodyDamping::NONE, 0.02);
        assert_eq!(pulse.angular_velocity, start.angular_velocity);
    }

    /// The body's damping takes `v * h * c` off both velocities each sub-step, after the
    /// forces: with no force, three sub-steps leave `v * (1 - h * c)^3`.
    #[test]
    fn the_body_damping_takes_its_fraction_off_both_velocities_each_sub_step() {
        let start = Body {
            linear_velocity: Vec3::new(120.0, 0.0, 0.0),
            angular_velocity: Vec3::new(0.0, 1.5, 0.0),
            ..Body::default()
        };
        let damping = BodyDamping {
            linear: 0.01,
            angular: 0.02,
        };
        let dt = 1.0 / 60.0;
        let mut body = start;
        integrate(&mut body, InertiaFrame::World, damping, dt);

        let h = dt / 3.0;
        let (mut speed, mut rate) = (120.0_f32, 1.5_f32);
        for _ in 0..3 {
            speed -= speed * h * 0.01;
            rate -= rate * h * 0.02;
        }
        assert_eq!(body.linear_velocity, Vec3::new(speed, 0.0, 0.0));
        assert_eq!(body.angular_velocity, Vec3::new(0.0, rate, 0.0));
        // `0.01` a second at 120 units/s is `0.02` units/s a frame.
        assert!((120.0 - speed - 0.02).abs() < 1e-4, "{speed}");
    }

    /// The damping reads the velocity the forces have just updated, not the one the sub-step
    /// started with.
    #[test]
    fn the_body_damping_follows_the_forces_in_each_sub_step() {
        let mut body = Body {
            force: Vec3::new(6.0, 0.0, 0.0),
            ..Body::default()
        };
        let damping = BodyDamping {
            linear: 0.5,
            angular: 0.0,
        };
        integrate(&mut body, InertiaFrame::World, damping, 3.0);

        // Three sub-steps of h = 1 at an acceleration of 6, each halved after the force.
        let mut speed = 0.0_f32;
        for _ in 0..3 {
            speed += 6.0;
            speed -= speed * 0.5;
        }
        assert_eq!(body.linear_velocity, Vec3::new(speed, 0.0, 0.0));
    }

    /// A zero coefficient leaves the velocities bit for bit.
    #[test]
    fn no_body_damping_leaves_the_velocities_untouched() {
        let start = Body {
            linear_velocity: Vec3::new(1.5, 3.0, -7.5),
            angular_velocity: Vec3::new(0.1, 0.25, -0.3),
            ..Body::default()
        };
        let mut body = start;
        integrate(
            &mut body,
            InertiaFrame::World,
            BodyDamping::NONE,
            1.0 / 60.0,
        );
        let bits = |v: Vec3| [v.x.to_bits(), v.y.to_bits(), v.z.to_bits()];
        assert_eq!(bits(body.linear_velocity), bits(start.linear_velocity));
        assert_eq!(bits(body.angular_velocity), bits(start.angular_velocity));
    }

    /// One Euler step leaves the position where the old velocity takes it; three sub-steps add
    /// `a * dt^2 / 3`. The velocity is the same either way.
    #[test]
    fn a_single_step_moves_the_body_by_its_old_velocity_alone() {
        let body = Body {
            mass: 1.0,
            linear_velocity: Vec3::new(1.0, 0.0, 0.0),
            force: Vec3::new(0.0, 6.0, 0.0),
            ..Body::default()
        };
        let moved = |steps| {
            let mut body = body;
            let laws = Laws {
                integrator_steps: steps,
                body_damping: BodyDamping::NONE,
                ..Laws::PULSE
            };
            integrate_under(&mut body, InertiaFrame::World, &laws, 1.0);
            body
        };
        let (one, three) = (moved(1), moved(3));
        assert_eq!(one.position, Vec3::new(1.0, 0.0, 0.0));
        assert!((three.position - Vec3::new(1.0, 2.0, 0.0)).length() < 1e-5);
        assert!((one.linear_velocity - three.linear_velocity).length() < 1e-5);
    }
}
