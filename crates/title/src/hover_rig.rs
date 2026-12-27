//! A title's hover probe set: where the craft's suspension springs hang and how they push.
//!
//! Pulse's racing hover (`Ship_HoverTwoPoint`) is two probes on the centre line, `0.3` of the
//! load each, pushed along the craft's up axis, with the rear hit derived from the front one
//! above 50 units/s. Wipeout HD's craft hangs on four probes, `0.15` each, casts every one every
//! frame and pushes each along its own hit normal (`Craft_IntegrateHull`, `0x000ef450`, and
//! `Craft_HoverFourPoint`, `0x000ede88`; `docs/ghidra/functions/ps3-hdfury-eu/hover-four-point.md`).
//! The probe set is data, so it is here and not a comparison on a title's name (ADR-0058). A
//! title with `None` flies Pulse's two-point law.

use crate::pre_race::Sourced;

/// Whether a probe inside a `MagFloor` moves the body out (`oag_physics::hover::MagFloorEscape`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MagFloorEscape {
    /// Whatever the magnet lock.
    Always,
    /// Unless the craft is at full magnet lock (Wipeout HD's `craft+0x2c0 != 1.0`).
    BelowFullLock,
}

/// One title's hover probe set.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HoverRig {
    /// The probes' body-space offsets `(right, up, back)`, after the craft's `0.75` scale, in the
    /// engine's frame (forward is `-z`).
    pub probes: Sourced<&'static [[f32; 3]]>,
    /// Each spring's share of `mass * (normal_gravity + track_gravity)` per unit of compression.
    pub spring_share: Sourced<f32>,
    /// Every probe is cast every frame, whatever the speed (no derived rear hit).
    pub cast_every_probe: Sourced<bool>,
    /// Each spring pushes along its hit normal rather than the craft's up axis.
    pub along_hit_normal: Sourced<bool>,
    /// The contact normals are summed and scaled by `0.25` (the one normal alone when a single
    /// probe touches) rather than averaged and normalised.
    pub quarter_sum_normal: Sourced<bool>,
    /// Every penetrating probe's escape moves the body, the moves summed, rather than the
    /// largest one alone. HD measures each probe's height off a hull point placed before the
    /// loop, so an escape does not change the next probe's height.
    pub sum_escapes: Sourced<bool>,
    /// A probe under `1.0` unit moves the body out by `1 - h`. Pulse's Zone hover
    /// (`Ship_HoverFourCorner`) has no such escape.
    pub probe_escape: Sourced<bool>,
    /// Whether a probe inside a `MagFloor` escapes. A `Floor` and a `Wall` always do: the
    /// escape's gate is the hit's mesh-shape tag on Pulse and HD alike
    /// (`oag_physics::hover::Rig::mag_floor_escape`).
    pub mag_floor_escape: Sourced<MagFloorEscape>,
    /// The spring is Pulse's Zone law, `Ship_HoverFourCorner`'s: no load factor, no rebound,
    /// no magnet-lock fade, and a fixed `0.8` damper clamped at `1`.
    pub four_corner_spring: Sourced<bool>,
    /// The contact normals are summed and multiplied by `1.0 / n`, not normalised (Pulse's Zone
    /// hover). Ignored when [`Self::quarter_sum_normal`] is set.
    pub plain_mean_normal: Sourced<bool>,
    /// The alignment torque keeps its pitch component: no right-axis projection (Pulse's Zone
    /// hover).
    pub alignment_pitches: Sourced<bool>,
    /// The downforce is `-track_gravity * mass` along the normal on any contact, with no
    /// grounded fraction and no magnet-lock fade (Pulse's Zone hover).
    pub downforce_unscaled: Sourced<bool>,
    /// The trailing 10-unit ray that pulls the craft down toward `3.0` above what it hits, every
    /// frame, closing this share of the gap: Pulse's Zone hover `0.25`, Wipeout HD's `0.5`.
    /// `None`: no ray.
    pub snap: Sourced<Option<f32>>,
    /// The craft update skips the brakes in the mode this rig flies (Pulse's Zone).
    pub brakes_off: Sourced<bool>,
    /// A craft standing on the grid is damped harder: a rebound of `1.0` and the yaw's damping on
    /// the roll (`oag_physics::hover::Rig::grid_damped`). Omega's.
    pub grid_damped: Sourced<bool>,
}
