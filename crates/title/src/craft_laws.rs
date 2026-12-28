//! A title's craft-body laws where they differ from Pulse's: the mass the inertia tensor is built
//! with and whether the steering ramp stops at its target.
//!
//! Wipeout HD's `Ship_Construct` builds the craft's box inertia with mass `1.0` where Pulse passes
//! `0.9`, and its `Craft_UpdateSteering` clamps each ramp step at the target where Pulse's
//! overshoots and cycles (`docs/ghidra/functions/ps3-hdfury-eu/craft-inertia.md`). Data, not a
//! comparison on a title's name (ADR-0058). A title with `None` flies Pulse's laws.

use crate::pre_race::Sourced;

/// One title's craft-body laws.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CraftLaws {
    /// The mass the `(12, 8, 12)` box inertia is built with (Pulse `0.9`).
    pub inertia_mass: Sourced<f32>,
    /// The steering ramp stops at its target rather than overshooting by a step.
    pub steer_ramp_clamped: Sourced<bool>,
    /// `Ship_UpdatePitch` adds the team's `<Misc weight_distribution>` as a pitch torque while
    /// airborne (`oag_physics::engine::pitch`). Measured on Pulse and HD (on) and Pure (off).
    pub air_pitch_bias: Sourced<bool>,
    /// `Ship_UpdatePitch` drops the pitch input unless the hull is within the alignment cone
    /// (`Ship_TestPitchAlignment`, `oag_physics::engine::pitch_aligned`). A title with no
    /// `CraftLaws` (Pulse) runs it.
    pub pitch_gate: Sourced<bool>,
    /// In an Eliminator race a craft pointing more than about 114 degrees off the track's
    /// direction (`dot(forward, tangent) < -0.4`) loses its engine and holds both airbrakes
    /// full: Pulse PSP's `craft+0x1c0 & 0x2000`, set by `FUN_088418e0` in game modes 8 and 18
    /// (`oag_raceplay`'s `wrong_way_kill`). Wipeout Pure's executable reads no such bit. A title
    /// with no `CraftLaws` (Pulse) runs it.
    pub eliminator_wrong_way_kill: Sourced<bool>,
    /// The sideshift gestures are withheld in the grid state (Pulse's `craft+0x1c0 & 2` test in
    /// `Ship_UpdateSideshiftInput_q`). A title with no `CraftLaws` (Pulse) runs it.
    pub sideshift_grid_gate: Sourced<bool>,
    /// A running Turbo (Pulse's `craft+0x1c0 & 0x200`) escapes the engine's stun return,
    /// zeroes a speed pad's force and fades it back in over a second, and lifts with d-pad Up
    /// held. A title with no `CraftLaws` (Pulse) runs them.
    pub turbo_running_laws: Sourced<bool>,
    /// The per-class `<GravityMul>` scale multiplies `flight_gravity` (the airborne term), as
    /// Wipeout HD's `Craft_Update` does, rather than Pulse's `normal_gravity`
    /// (`oag_physics::passive::ClassGravityTerm`).
    pub class_gravity_on_flight: Sourced<bool>,
    /// The inertia diagonal rotates with the craft (`R I R^T`) rather than staying fixed in
    /// world axes as Pulse's `Body_Integrate` keeps it (`oag_physics::InertiaFrame`).
    pub inertia_rotates: Sourced<bool>,
    /// `Ship_UpdateEngine` doubles its output, `T * craft+0x294 * 2.0`, as Pulse's does.
    /// Wipeout Pure's engine has no doubling (`oag_physics::laws::Laws::engine_output_double`).
    pub engine_output_double: Sourced<bool>,
    /// The grounded quadratic drag coefficient, `Ship_ApplyQuadraticDrag`'s: Pulse `-0.005`,
    /// Wipeout Pure `-0.0025` (`oag_physics::laws::Laws::drag_ground`).
    pub drag_ground: Sourced<f32>,
    /// The two-point hover's bank-to-yaw gain, `torque.y += gain * right.y`: Pulse `30`,
    /// Wipeout Pure `50` (`oag_physics::laws::Laws::bank_to_yaw`).
    pub bank_to_yaw: Sourced<f32>,
    /// What the pool regains a second with the Damage option off, and the floor it is raised
    /// to. Pulse: `4` and `20`. 2048: `10` and `20`. Omega: HD's `4` and `20` on its own
    /// circuits, 2048's on a circuit family that says so
    /// ([`crate::race::CircuitLineage::damage_off_recovery`])
    /// (`docs/ghidra/functions/vita-2048-eu-v104/prototype-abilities.md`, "The damage-off
    /// recovery"). A title with no `CraftLaws` (Pulse) runs Pulse's.
    pub damage_off_recovery: Sourced<DamageOffRecovery>,
    /// The bank-to-yaw gain in a Zone race: Pulse's and Pure's four-corner hovers load `50`,
    /// Wipeout HD's Zone keeps its racing hover's `30`
    /// (`oag_physics::laws::Laws::bank_to_yaw_zone`).
    pub bank_to_yaw_zone: Sourced<f32>,
    /// `Body_ResolveContact` applies no impulse to a wall contact whose point already moves out
    /// (`vn > 0`): Wipeout HD's (`0x000f7770`), measured live. Pulse PSP's is two-sided
    /// (`oag_physics::laws::Laws::wall_one_sided`).
    pub wall_one_sided: Sourced<bool>,
    /// Each resolved wall contact queues a yaw torque turning the nose away from the wall,
    /// integrated on the next step: Wipeout HD's `Body_ResolveContact` tail, measured live
    /// (`oag_physics::wall::steer_away_torque`). Pulse has none.
    pub wall_steer_away: Sourced<bool>,
    /// `Body_ResolveContact` crosses the world lever arm with the craft's **body-local** rate,
    /// `v + (R^T omega) x r`, where Pulse's is textbook: Wipeout HD's, measured live
    /// (`oag_physics::laws::Laws::wall_point_rate_body_local`).
    pub wall_point_rate_body_local: Sourced<bool>,
    /// A weapon blast's pending impulse drains along the craft's side axis, not its forward
    /// axis: Wipeout HD's drain `0x000d8a28` projects onto body `+0x1d0`, the right row
    /// (`oag_physics::laws::Laws::pending_impulse_on_side`).
    pub pending_impulse_on_side: Sourced<bool>,
    /// The rigid body's linear velocity damping per second, `velocity -= velocity * h * c` in
    /// `Body_Integrate` (`oag_physics::laws::BodyDamping`): `0.01` on every title read.
    pub body_linear_damping: Sourced<f32>,
    /// The angular twin of [`Self::body_linear_damping`], the same `0.01`.
    pub body_angular_damping: Sourced<f32>,
    /// Explicit Euler sub-steps the rigid body's integrator takes over a frame, the forces held
    /// (`oag_physics::laws::Laws::integrator_steps`): Pulse's and Pure's loop runs three,
    /// Wipeout HD's `Body_Integrate` has no loop.
    pub integrator_steps: Sourced<u32>,
    /// The terms and the order Omega's craft update has of its own.
    pub update: UpdateLaws,
    /// The track header's flag turns on the collision cage, Pulse's `AiTrack_CageEnabled`
    /// (`*(track + 4) + 0x18 & 1`, `oag_gameplay::cage`). Wipeout HD runs no cage off it
    /// (`docs/ghidra/functions/ps3-hdfury-eu/collision-cage.md`). A title with no `CraftLaws`
    /// (Pulse) runs it.
    pub cage_from_track_header: Sourced<bool>,
    /// The chase cameras' view matrix is a shear: the right axis is `forward x up`
    /// unnormalised and the up axis is the craft's own, so the look-at pitch bends the forward
    /// axis alone and the horizon stays on the screen's centre line
    /// (`oag_race::chase_rig::ChaseParams::view_sheared`). Wipeout Pure's, read off its GE view
    /// matrix and its camera tripod live; Pulse's camera node is orthonormal.
    pub chase_view_sheared: Sourced<bool>,
    /// A craft's shield pool is the `<Misc>` slot of the race's difficulty (`easyshield` on
    /// Easy, `mediumshield` on Medium, `hardshield` on Hard, plain `shield` filling any a file
    /// leaves out; `oag_tables::handling::Misc::shield_for`), as Pulse's `Ship_SetShield` indexes
    /// it. Off: the Medium slot whatever the difficulty. A title with no `CraftLaws` (Pulse)
    /// runs it.
    pub shield_by_skill: Sourced<bool>,
    /// The pitch response a title compiles into its engine, used where a `<Class>` authors no
    /// `<pitch>`: Wipeout Pure's. `None`: the file's own block, or the stand-in.
    pub code_pitch: Option<Sourced<CodePitch>>,
    /// The sideshift force a title compiles into its engine, used where a `<Class>` authors no
    /// `<Airbrake sideshift>`: Wipeout Pure's `200`. `None`: the file's, or none at all.
    pub code_sideshift: Option<Sourced<f32>>,
    /// A launch boost a title compiles into its engine rather than authoring as
    /// `<Handling><Global><StartBoost>`: Wipeout Pure's. `None`: the file's, or none.
    pub code_start_boost: Option<Sourced<CodeStartBoost>>,
    /// The drawn hull's steering lean reads the team's `<Tilt shipAmount shipSpeed>` and smooths
    /// at this rate, Wipeout HD's `10.0` (`oag_physics::SteerLean`). `None`: Pulse's compiled-in
    /// gains (`oag_physics::SteerLean::PULSE`), which Pure's executable carries too.
    pub tilt_steer_lean: Option<Sourced<f32>>,
    /// The cockpit camera's lean reads the team's `<Tilt internalAmount internalSpeed>` with
    /// these two code literals, Wipeout HD's (`oag_physics::CameraLean`). `None`: Pulse's
    /// compiled-in gains (`oag_physics::CameraLean::PULSE`).
    pub tilt_camera_lean: Option<Sourced<TiltCameraLean>>,
    /// The cockpit camera rolls by the lean times this literal, in place of the team's
    /// `<InternalCamera headtilt>`: Wipeout HD's `0.5`, the same in Omega's and 2048's code
    /// (`docs/ghidra/functions/psp-pulse-usa/camera.md`, "The tilt is applied twice, and the
    /// look-around offset"). `None`: the file's own attribute.
    pub cockpit_lean_tilt: Option<Sourced<f32>>,
}

/// Where Omega's craft update and integrator part from Pulse's and Wipeout HD's as read
/// (`docs/ghidra/functions/ps4-omega-eu/craft-update.md`, "What is Omega's own").
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UpdateLaws {
    /// The in-air torque `forward * right.y * gain` that levels a rolled craft, Omega's `5`
    /// (`oag_physics::laws::AirLaws::roll_level`). Pulse computes it and drops it: `0`.
    pub air_roll_level: Sourced<f32>,
    /// The in-air `weight_distribution` torque ([`CraftLaws::air_pitch_bias`]) needs the craft's up
    /// within `0.9` of the world's: Omega's (`oag_physics::laws::AirLaws::bias_needs_upright`).
    pub air_bias_needs_upright: Sourced<bool>,
    /// The airbrakes never push the craft along its travel: Omega's
    /// (`oag_physics::laws::Laws::airbrake_never_pushes`).
    pub airbrake_never_pushes: Sourced<bool>,
    /// The brakes push in the world's horizontal plane alone: Omega's
    /// (`oag_physics::laws::Laws::brakes_level`).
    pub brakes_level: Sourced<bool>,
    /// Body-local forces act through the basis the step has already turned: Omega's integrator
    /// (`oag_physics::laws::Laws::local_forces_after_turn`).
    pub local_forces_after_turn: Sourced<bool>,
    /// The rolling resistance fades out below `2` units/s: Omega's
    /// (`oag_physics::laws::Laws::rolling_resistance_fades`).
    pub rolling_resistance_fades: Sourced<bool>,
    /// The angular momentum turns with the body: Omega's
    /// (`oag_physics::laws::Laws::momentum_rides_body`).
    pub momentum_rides_body: Sourced<bool>,
    /// The vertical damping waits for every probe to leave the floor: Omega's
    /// (`oag_physics::laws::Laws::vertical_damping_needs_air`).
    pub vertical_damping_needs_air: Sourced<bool>,
    /// The clip that opens a step also takes speed off a craft about to cross a surface: Omega's
    /// (`oag_physics::wall::slowing_clip`). Off: Pulse's, which moves the body alone
    /// (`oag_physics::wall::pre_integration_clip`).
    pub opening_clip_slows: Sourced<bool>,
    /// A floor contact resolved as a wall's is, with this restitution: Omega's `1.0`
    /// (`oag_physics::laws::Laws::floor_restitution`). `None`: Pulse's floor contact.
    pub floor_restitution: Sourced<Option<f32>>,
    /// A blast's stun is counted down only once the weapon slowdown has run out: Omega's
    /// (`oag_physics::laws::Laws::stun_waits_for_slowdown`).
    pub stun_waits_for_slowdown: Sourced<bool>,
    /// A hull point touches the nearest triangle alone, at its depth along the probe, the left
    /// points first: Omega's (`oag_physics::wall::HullContacts::Nearest`). Off: Pulse's, every
    /// triangle at its perpendicular depth.
    pub hull_touches_nearest: Sourced<bool>,
    /// The wall friction of a Zone or Detonator race (`oag_race::Mode::on_zone_mask`), where it is not the other modes': Omega's `0.025`
    /// (`oag_physics::laws::Laws::wall_friction`).
    pub zone_wall_friction: Sourced<Option<f32>>,
    /// Two craft's contact reads `1 +` the global file's `<Collision shipShipCofR>` in place of a
    /// literal `1.1` (`oag_physics::laws::PairLaws::restitution_plus_one`): HD's, 2048's, Omega's.
    pub pair_restitution_from_file: Sourced<bool>,
    /// Each craft of a pair is turned by the impulse it takes at the contact point
    /// (`oag_physics::laws::PairLaws::spins`): HD's, 2048's, Omega's.
    pub pair_spins: Sourced<bool>,
    /// A pair's impulses and push are weighted by the craft's `<BespokeStats><Misc immovability>`
    /// (`oag_physics::laws::PairLaws::immovability`): 2048's and Omega's.
    pub pair_immovability: Sourced<bool>,
    /// A touching pair is resolved once from each craft's side
    /// (`oag_physics::laws::PairLaws::from_both_sides`): Wipeout HD's.
    pub pair_from_both_sides: Sourced<bool>,
    /// A craft is put back on its grid slot after every step until the green light
    /// (`oag_physics::grid_hold`): Omega's. Off: the force law alone holds it there.
    pub grid_holds: Sourced<bool>,
}

impl UpdateLaws {
    /// Pulse's, for a title whose own update nobody has searched for these.
    pub const PULSE: Self = Self {
        air_roll_level: Sourced::inherited(0.0, "Pulse"),
        air_bias_needs_upright: Sourced::inherited(false, "Pulse"),
        airbrake_never_pushes: Sourced::inherited(false, "Pulse"),
        brakes_level: Sourced::inherited(false, "Pulse"),
        local_forces_after_turn: Sourced::inherited(false, "Pulse"),
        rolling_resistance_fades: Sourced::inherited(false, "Pulse"),
        momentum_rides_body: Sourced::inherited(false, "Pulse"),
        vertical_damping_needs_air: Sourced::inherited(false, "Pulse"),
        opening_clip_slows: Sourced::inherited(false, "Pulse"),
        floor_restitution: Sourced::inherited(None, "Pulse"),
        stun_waits_for_slowdown: Sourced::inherited(false, "Pulse"),
        hull_touches_nearest: Sourced::inherited(false, "Pulse"),
        zone_wall_friction: Sourced::inherited(None, "Pulse"),
        pair_restitution_from_file: Sourced::inherited(false, "Pulse"),
        pair_spins: Sourced::inherited(false, "Pulse"),
        pair_immovability: Sourced::inherited(false, "Pulse"),
        pair_from_both_sides: Sourced::inherited(false, "Pulse"),
        grid_holds: Sourced::inherited(false, "Pulse"),
    };
}

/// The damage-off recovery's two figures (`oag_physics::Recovery`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DamageOffRecovery {
    /// Shield a second.
    pub per_second: f32,
    /// The least the pool is raised to.
    pub floor: f32,
}

/// The literals Wipeout HD's cockpit camera lean adds to `<Tilt>`'s `internalAmount` and
/// `internalSpeed` (`oag_physics::CameraLean`); a title that has them also bounds the follower's
/// step the way HD does (`oag_physics::CameraClamp::Hd`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TiltCameraLean {
    /// The first-order rate between the follower and the lean: HD `6.0`.
    pub smooth_rate: f32,
    /// What a running sideshift timer adds to or takes off the target: HD `0.5`.
    pub sideshift_offset: f32,
}

/// A launch boost compiled into the engine: the seven figures Pulse's `<StartBoost>` authors,
/// with the same meaning (`oag_physics::launch::StartBoost`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CodeStartBoost {
    /// Seconds after GO at which the perfect window opens.
    pub window_start: f32,
    /// Seconds after GO at which the perfect window closes.
    pub window_end: f32,
    /// Seconds after GO at which the stall window closes.
    pub stall_end: f32,
    /// How long the multiplier is held, in seconds.
    pub overall_duration: f32,
    /// The multiplier for a stall (thrust before the window, or just after it).
    pub stall_mul: f32,
    /// The multiplier for a normal launch.
    pub normal_mul: f32,
    /// The multiplier for a perfect launch.
    pub boost_mul: f32,
    /// Only the player's engine reads the multiplier (Pure: `0x0892f60c` tests the craft's
    /// entity against the race's player), so the field launches unboosted.
    pub player_only: bool,
}

/// A pitch response compiled into the engine rather than authored as `<pitch>`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CodePitch {
    /// Torque per unit of pitch input while airborne (Pulse's `pitch_air`).
    pub air: f32,
    /// Torque per unit of pitch input while grounded (Pulse's `pitch_ground`).
    pub ground: f32,
    /// The racing pitch damping (Pulse's `pitch_damping`).
    pub damping: f32,
    /// The pitch damping in the grid state (`oag_physics::laws::Laws::pitch_damping_grid`).
    pub grid_damping: f32,
}
