//! `Body_StepWorld`'s pass 1: the pre-integration clip along the velocity.
//!
//! From `Body_StepWorld` (`0x0884f70c`), the first per-body loop, before any force or
//! integration:
//!
//! ```text
//! v      = body+0x140                              ; this frame's velocity
//! if v != 0:
//!     probe = normalise(v) * 10.0                  ; 0x41200000
//!     half  = FUN_0884dcec(body) * 0.5             ; the box's (w, h, l) / 2
//!     du, dr, df = dot(probe, up), dot(probe, right), dot(probe, forward)
//!     if du >  half.h: probe *= half.h /  du       ; each factor from the
//!     if du < -half.h: probe *= half.h / -du       ; UNSCALED dot, applied
//!     if dr >  half.w: probe *= half.w /  dr       ; multiplicatively, in
//!     if dr < -half.w: probe *= half.w / -dr       ; this order
//!     if df >  half.l: probe *= half.l /  df
//!     if df < -half.l: probe *= half.l / -df
//!     start = body+0x30
//!     end   = start + v * dt + probe
//!     if Collision_RaycastWorld(world, start, end, &hit, self, 1, 2):
//!         body+0x30 = start - normalise(probe) * 0.9 * |end - hit.point|
//! ```
//!
//! `Collision_RaycastWorld`'s last two arguments are `1` (Reset colliders **not** skipped) and
//! `2` (box colliders skipped, meshes only), so the clip runs against every track surface
//! (`Wall`, `Floor`, `MagFloor`, `Reset`). There is no velocity change, only
//! `Body_SetPosition` (`0x0884d840`); the `0.9` is `0x3f666666`.
//!
//! The segment reaches from the centre to the box's own face along the velocity plus this
//! frame's travel, so the clip fires whenever the leading face would reach a surface, and
//! moves the body back by nine-tenths of the overshoot. It lifts a craft whose centre is above
//! a floor but whose hull is through it: measured on `03_Track` at spline index 200, placed
//! 3.6 units into the floor, the first frame with downward velocity lifts it `0.757` and
//! `0.9 * (1.3125 + 0.024 - 0.50) = 0.752`.
//!
//! Confidence **85**: constants and argument order read off the decompile and cross-checked
//! against `Collision_RaycastWorld`'s flag handling. The multiplicative clip is reproduced
//! literally though it over-shrinks a probe exceeding two half-extents at once.

use oag_core::math::Vec3;

use super::nearest::nearest_facing;
use crate::collide::{Aabb, Ray, Raycaster};
use crate::forces::Environment;
use crate::params::Handling;
use crate::ship::{Body, ShipState};

/// `0x41200000`: how far along the velocity the probe starts before the clip.
pub const CLIP_PROBE_REACH: f32 = 10.0;

/// `0x3f666666`: the share of the overshoot the body is moved back by.
pub const CLIP_BACKOFF: f32 = 0.9;

/// What the clip did this frame, for reporting.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Clip {
    /// The position change applied, zero when nothing was hit.
    pub moved: Vec3,
    /// The surface the segment met, if any.
    pub surface: Option<crate::collide::Surface>,
}

/// Pass 1 for one body: clip its position back along its velocity if the box's
/// leading face would reach a surface this frame. See the module docs.
pub fn pre_integration_clip<R: Raycaster + ?Sized>(
    state: &mut ShipState,
    handling: &Handling,
    env: &Environment,
    raycaster: &R,
    dt: f32,
) -> Clip {
    let body = &state.body;
    let velocity = body.linear_velocity;
    if velocity == Vec3::ZERO {
        return Clip::default();
    }
    let speed = velocity.length();
    // Bound bools so a `NaN` lands in the early return.
    let moving = speed > 0.0;
    if !moving {
        return Clip::default();
    }

    let probe = probe_to_face(body, handling, velocity * (CLIP_PROBE_REACH / speed));
    let start = body.position;
    let end = start + velocity * dt + probe;
    let offset = end - start;
    let reach = offset.length();
    let reaches = reach > 0.0;
    if !reaches {
        return Clip::default();
    }
    let Some(hit) = raycaster.raycast(
        Ray::new(start, offset / reach, reach),
        env.self_collider,
        true,
    ) else {
        return Clip::default();
    };

    let probe_length = probe.length();
    let direction = if probe_length > 0.0 {
        probe / probe_length
    } else {
        Vec3::ZERO
    };
    let overshoot = (end - hit.point).length();
    let moved = direction * -(CLIP_BACKOFF * overshoot);
    state.body.position = start + moved;
    Clip {
        moved,
        surface: Some(hit.surface),
    }
}

/// `unscaled` shortened to the box's own face: each half-extent it passes multiplies the whole
/// probe, up first, then across, then along.
fn probe_to_face(body: &Body, handling: &Handling, unscaled: Vec3) -> Vec3 {
    let scale = crate::hover::TARGET_GLOBAL_SCALE * 0.5;
    let dimensions = &handling.dimensions;
    let half_width = dimensions.width * scale;
    let half_height = dimensions.height * scale;
    let half_length = dimensions.length * scale;

    let along_up = unscaled.dot(body.up());
    let along_right = unscaled.dot(body.right());
    let along_forward = unscaled.dot(body.forward());

    let mut probe = unscaled;
    for (along, half) in [
        (along_up, half_height),
        (along_right, half_width),
        (along_forward, half_length),
    ] {
        if half < along {
            probe *= half / along;
        }
        if along < -half {
            probe *= half / -along;
        }
    }
    probe
}

/// Which clip opens a title's step ([`crate::laws::Laws::opening_clip`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpeningClip {
    /// Pulse's [`pre_integration_clip`]: back by nine tenths of the overshoot, speed untouched.
    Back,
    /// Omega's [`slowing_clip`]: back by the overshoot, and the speed into the surface with it.
    Slowing,
}

/// What [`slowing_clip`] carries from step to step.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ClipState {
    /// Steps in a row the clip has caught the craft, `craft+0x330`.
    pub run: u32,
    /// Seconds a hover probe has been touching without a break, `craft+0x5f0`.
    pub touching_secs: f32,
}

impl ClipState {
    /// The end of a step: another `dt` of touching, or none.
    pub(crate) fn note_contact(&mut self, touching: bool, dt: f32) {
        self.touching_secs = if touching {
            self.touching_secs + dt
        } else {
            0.0
        };
    }
}

/// How far along the velocity [`slowing_clip`]'s probe starts before it is cut to the box.
pub const SLOWING_PROBE_REACH: f32 = 20.0;

/// How many steps in a row [`slowing_clip`] acts on; the next one lets the craft go and the count
/// starts over.
pub const SLOWING_RUN: u32 = 60;

/// How long a probe must have been touching before a shallow overshoot is given back in part.
const SETTLED_SECS: f32 = 0.1;

/// The Omega Collection's opening clip (v1.07 `0x01344410`, the craft's `vtable+0x60`;
/// `docs/ghidra/functions/ps4-omega-eu/box-mesh-contacts.md`, "The clip that opens a step").
///
/// The segment is Pulse's, from the centre over this step's travel to the box's face. Where a
/// triangle facing the craft stands in it, `f` is the share of the segment behind the triangle, and
///
/// ```text
/// position -= dt * probe + s * (end - hit)
/// v_i      *= (1 - |n_i|) * (1 - |down_i|) * f + (1 - f)
/// ```
///
/// `s` is one until the craft has been riding for a tenth of a second. From then on an overshoot
/// under half the segment is given back by `(2 f)^2`, or by more in the first five steps of a run.
///
/// Writes the velocity and returns the move, which the caller applies once the forces are
/// evaluated: the original casts its hover probes from where the last step left the craft.
/// Reset volumes are left to [`crate::reset`], where the original's segment sees them too.
#[must_use]
pub fn slowing_clip<R: Raycaster + ?Sized>(
    state: &mut ShipState,
    handling: &Handling,
    env: &Environment,
    raycaster: &R,
    dt: f32,
) -> Vec3 {
    let body = &state.body;
    let velocity = body.linear_velocity;
    let speed_squared = velocity.length_squared();
    let probe = if speed_squared > 0.0001 {
        let unscaled = velocity * (SLOWING_PROBE_REACH / speed_squared.sqrt());
        probe_to_face(body, handling, unscaled)
    } else {
        Vec3::ZERO
    };
    let segment = velocity * dt + probe;
    let reach = segment.length();
    let moving = reach > 0.0;
    let hit = moving
        .then(|| Ray::new(body.position, segment / reach, reach))
        .and_then(|ray| {
            let region = raycaster.region(&Aabb::from_segment(ray.origin, ray.end()));
            nearest_facing(raycaster, &region, ray, env.self_collider).0
        })
        .filter(|hit| hit.distance < reach && state.clip.run < SLOWING_RUN);
    let Some(hit) = hit else {
        state.clip.run = 0;
        return Vec3::ZERO;
    };

    let behind = body.position + segment - hit.point;
    let share = behind.length() / reach;
    let mut given = 1.0;
    if share > 0.0 && state.clip.touching_secs > SETTLED_SECS {
        let shallow = if share < 0.5 {
            (share + share) * (share + share)
        } else {
            1.0
        };
        let fresh = (state.clip.run as f32 * -0.2 + 1.0).max(0.0);
        given = (1.0 - shallow) * fresh + shallow;
    }

    let down = env
        .track_sample
        .map_or_else(|| -body.up(), |sample| sample.down)
        .abs();
    let into = hit.normal.abs();
    let kept = (Vec3::ONE - into) * (Vec3::ONE - down) * share + Vec3::splat(1.0 - share);
    state.body.linear_velocity = velocity * kept;
    state.clip.run += 1;
    -(probe * dt + behind * given)
}
