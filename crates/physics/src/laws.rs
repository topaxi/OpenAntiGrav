//! The force-law constants a title changes from Pulse's, carried per craft.
//!
//! Pulse's values are the default. Wipeout Pure's craft update is Pulse's in shape and differs
//! in a handful of constants, read off its `BOOT.BIN` and measured live
//! (`docs/physics/pure-physics.md`). The race passes a title's own set in
//! [`crate::Environment::laws`], from `oag_title::craft_laws::CraftLaws`: a title's constants
//! are not per-craft state, so they live outside the hashed world.

/// One title's force-law constants.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Laws {
    /// `Ship_UpdateEngine` doubles its output: `T = T * craft+0x294 * 2.0` on Pulse
    /// ([`crate::engine::ENGINE_OUTPUT_DOUBLE`]). Pure's engine (`0x0892f1f0`) has no such
    /// factor, measured live on 374 frames to `3e-6`.
    pub engine_output_double: bool,
    /// The grounded quadratic drag coefficient: Pulse's [`crate::passive::DRAG_GROUND`],
    /// Pure's [`crate::passive::DRAG_GROUND_PURE`].
    pub drag_ground: f32,
    /// The two-point hover's bank-to-yaw gain: Pulse's [`crate::hover::BANK_TO_YAW_GAIN`]
    /// (`30`), Pure's [`crate::hover::BANK_TO_YAW_GAIN_PURE`] (`50`).
    pub bank_to_yaw: f32,
    /// The bank-to-yaw gain a Zone craft ([`crate::ShipState::four_corner`]) flies: Pulse's
    /// and Pure's four-corner hovers load `50` ([`crate::hover::BANK_TO_YAW_GAIN_FOUR_CORNER`]);
    /// Wipeout HD's Zone runs its racing `Craft_HoverFourPoint`, whose epilogue loads `30`
    /// (`0x008a9198`, `docs/ghidra/functions/ps3-hdfury-eu/hover-four-point.md`).
    pub bank_to_yaw_zone: f32,
    /// The pitch damping while the craft is in the grid state ([`crate::ShipState::on_grid`]),
    /// in place of the racing `pitch_damping`. Pulse's is the racing value throughout
    /// (`None`). Pure's `Ship_ApplyAngularDamping` (`0x0892cc2c`) damps pitch at `3 / c` with
    /// `c` the roll coefficient, `-5` on the grid and `-2` racing, so `0.6` on the grid
    /// against `1.5`: measured live to `2e-6` (`docs/physics/pure-physics.md`).
    pub pitch_damping_grid: Option<f32>,
    /// The craft-wall restitution `e` in `j = -(1 + e) vn / D`: Pulse's
    /// [`crate::wall::BODY_RESTITUTION`] (`0.4`, `body+0x388`). Wipeout HD reads it from its
    /// pair table, which the global `handlingstats.xml`'s `<Collision shipWallCofR>`
    /// overwrites to `0.8`, measured live on 26 of 26 contact records
    /// (`docs/ghidra/functions/ps3-hdfury-eu/wall-response.md`). Data, not a title's const:
    /// the race passes the file's value where it authors one.
    pub wall_restitution: f32,
    /// A **wall** contact whose point already moves out (`vn > 0`) gets nothing: no impulse,
    /// no push-out, no record. Pulse PSP's `Body_ResolveContact` has no such test (a
    /// two-sided, "sticky" contact, [`crate::wall`]); Wipeout HD's returns at `0x000f7880`,
    /// measured live on wall contacts (`docs/ghidra/functions/ps3-hdfury-eu/wall-response.md`).
    /// A floor contact stays two-sided, as [`Self::restitution_against`] keeps Pulse's there.
    pub wall_one_sided: bool,
    /// Each resolved wall contact queues [`crate::wall::steer_away_torque`] for the next
    /// step's integration: Wipeout HD's. Pulse's resolver ends at the record.
    pub wall_steer_away: bool,
    /// A wall contact's point velocity is `v + (R^T omega) x r`, the craft's body-local rate
    /// along `up x forward`, `up`, `forward`, crossed with a world lever arm, where Pulse's is
    /// the textbook `v + omega x r`. Wipeout HD's `Body_ResolveContact` reads its stored rate
    /// (negated, body-local) straight into `cross(r, rate)`; the two agree for a level craft
    /// that only yaws and part with any pitch or roll.
    pub wall_point_rate_body_local: bool,
    /// The pending blast impulse drains along the craft's side axis (basis row 0) rather than
    /// its forward axis. Pulse PSP's `Ship_ApplyCollisionImpulse` (`0x0883f274`) projects onto
    /// row 0 of `*(entity+0x794)`, the left row, measured live on 11 drains
    /// (`docs/ghidra/functions/psp-pulse-usa/contact-response.md`, "The drain pushes along the
    /// side row"); Wipeout HD's drain `0x000d8a28` projects slot `+0x110` onto body `+0x1d0`,
    /// the right row (`docs/ghidra/functions/ps3-hdfury-eu/rocket-craft-blast.md`, "Where the
    /// push goes"). See [`crate::wall::apply_pending_impulse`].
    pub pending_impulse_on_side: bool,
    /// The rigid body's own velocity damping, applied by the integrator
    /// ([`crate::integrate::integrate`]): `0.01` on both halves on every title read.
    pub body_damping: BodyDamping,
    /// How many explicit Euler sub-steps `Body_Integrate` takes over a frame, the forces held:
    /// Pulse's [`crate::ship::SUBSTEPS`]. Wipeout HD's (`0x000f6870`) has no loop and its step
    /// function calls it once per body, so one
    /// (`docs/ghidra/functions/ps3-hdfury-eu/wall-response.md`, "One Euler step").
    pub integrator_steps: u32,
    /// What Omega's airborne craft update adds to HD's ([`AirLaws`]).
    pub air: AirLaws,
    /// The airbrakes' world force loses its component along the travel when that pushes: Omega's
    /// ([`crate::airbrake::without_push`]). Elsewhere the steered airbrake thrusts a little.
    pub airbrake_never_pushes: bool,
    /// The brakes push in the world's horizontal plane alone: Omega's clears the force's `y`
    /// before adding it.
    pub brakes_level: bool,
    /// The body-local force and torque act through the basis the step has already turned, so a
    /// yawing craft's grip leans back against its travel: Omega's integrator (v1.07
    /// `0x013463f0`) rewrites the rows from the opening rate before it reads the accumulators.
    pub local_forces_after_turn: bool,
    /// [`crate::passive::fading_rolling_resistance`] in place of the constant one: Omega's.
    pub rolling_resistance_fades: bool,
    /// The angular momentum is held in the body's own axes, so it turns with the body while the
    /// inertia diagonal stays in the world's ([`crate::InertiaFrame::World`]): Omega's, whose
    /// stored rate equals `R^T diag(I)^-1 R L` to the last printed digit on 1,430 live frames.
    /// Pulse keeps the world-axis rate through the turn.
    pub momentum_rides_body: bool,
    /// The vertical damping acts with no probe touching and not at all otherwise: Omega's. Pulse
    /// scales it by `1 - grounded` ([`crate::passive::vertical_damping`]).
    pub vertical_damping_needs_air: bool,
    /// The clip along the velocity a step opens with ([`crate::wall::OpeningClip`]).
    pub opening_clip: crate::wall::OpeningClip,
    /// The restitution of a floor contact on a title whose resolver has one law for every surface,
    /// and with it the wall's own terms on a floor: [`Self::wall_one_sided`],
    /// [`Self::wall_steer_away`] and [`Self::wall_point_rate_body_local`]. Omega's `1.0`. `None`
    /// keeps a floor contact Pulse's, [`crate::wall::BODY_RESTITUTION`] and two-sided.
    pub floor_restitution: Option<f32>,
    /// The blast's stun is not counted down while the weapon slowdown runs, so the two follow each
    /// other: Omega's grip branch reads `craft+0x660` first and `craft+0x5fc` only past it
    /// (v1.07 `0x01343677`).
    pub stun_waits_for_slowdown: bool,
    /// How the hull's ten points turn into contacts: Pulse's every triangle at its perpendicular
    /// depth, or Omega's nearest one at its depth along the probe ([`crate::wall::HullContacts`]).
    pub hull_contacts: crate::wall::HullContacts,
    /// The friction of a contact that has one, in place of the average of the craft's and the
    /// wall's: Omega's `0.025` in its Zone modes. `None` keeps the average, `0.035` on every title.
    pub wall_friction: Option<f32>,
    /// How two craft's contact is resolved ([`PairLaws`]).
    pub pair: PairLaws,
}

/// Craft against craft: what a title's pair resolver does that Pulse's does not. Wipeout HD's
/// (`docs/ghidra/functions/ps3-hdfury-eu/craft-pair-contact.md`) is elastic and spins, 2048's
/// (`docs/ghidra/functions/vita-2048-eu-v104/craft-pair-contact.md`) and Omega's
/// (`docs/ghidra/functions/ps4-omega-eu/craft-pair-contact.md`) add the weights.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PairLaws {
    /// `1 + e` in `j = -(1 + e) vn / D`: Pulse's [`crate::pair::PAIR_RESTITUTION_PLUS_ONE`], a
    /// literal. The others' is `1 +` the global file's `<Collision shipShipCofR>`, data, so the race
    /// passes it where the title's resolver reads the file.
    pub restitution_plus_one: f32,
    /// Each craft's impulse is applied at the contact point, so a hit that is off a craft's
    /// centre turns it ([`crate::wall::ANGULAR_IMPULSE_SCALE`] of the turn the tensor gives).
    /// Pulse applies it at each centre and spins nothing.
    pub spins: bool,
    /// The craft's `immovability` (`<BespokeStats><Misc>`) weights the impulse and the push
    /// ([`crate::pair::IMMOVABILITY_IMPULSE`], [`crate::pair::IMMOVABILITY_PUSH`]). Off: every
    /// craft counts as `0`.
    pub immovability: bool,
    /// The pair is resolved a second time from the other craft's side: Wipeout HD's, whose
    /// broadphase lists every overlap once for each craft. After a real hit the pair parts
    /// faster than [`crate::pair::SEPARATING_LIMIT`] and the second pass does nothing; after a
    /// touch it takes the bounce back and pushes the craft apart again.
    pub from_both_sides: bool,
}

impl PairLaws {
    /// Pulse's resolver.
    pub const PULSE: Self = Self {
        restitution_plus_one: crate::pair::PAIR_RESTITUTION_PLUS_ONE,
        spins: false,
        immovability: false,
        from_both_sides: false,
    };
}

/// The two in-air terms the Omega Collection's `Craft_Update` has and Pulse's does not
/// (`docs/ghidra/functions/ps4-omega-eu/craft-update.md`, "What is Omega's own").
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AirLaws {
    /// `torque += forward * right.y * roll_level` while no probe touches and the craft is upright
    /// ([`crate::passive::air_roll_level`]). Pulse computes the same term and never stores it.
    pub roll_level: f32,
    /// The in-air `weight_distribution` torque needs the craft's up within `0.9` of the world's.
    pub bias_needs_upright: bool,
}

impl AirLaws {
    /// Neither term.
    pub const NONE: Self = Self {
        roll_level: 0.0,
        bias_needs_upright: false,
    };
}

/// The rigid body's velocity damping: `velocity -= velocity * h * linear` and
/// `angular_velocity -= angular_velocity * h * angular`, after the forces of each integration
/// step.
///
/// Pulse's `Body_Integrate` reads the pair at `body+0x384` and `body+0x380`
/// (`docs/ghidra/functions/psp-pulse-usa/rigid-body.md`), Wipeout HD's at `body+0x4bc` and
/// `body+0x4b8`. The linear term is measured live on HD: with it off, one step of this crate
/// from each frame of a held-throttle run lands `0.01 * dt * speed` fast at every speed from 8
/// to 121 units/s (`docs/ghidra/functions/ps3-hdfury-eu/body-damping.md`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BodyDamping {
    /// Per second, on the linear velocity.
    pub linear: f32,
    /// Per second, on the angular velocity.
    pub angular: f32,
}

impl BodyDamping {
    /// No damping: the integrator leaves both velocities as the forces put them.
    pub const NONE: Self = Self {
        linear: 0.0,
        angular: 0.0,
    };

    /// Pulse's pair, `0.01` on both, written by its body constructor and read by
    /// `Body_Integrate` (`docs/ghidra/functions/psp-pulse-usa/rigid-body.md`). The linear half is
    /// measured per frame on a held-throttle PSP capture and the angular half on roll steps
    /// (`docs/physics/body-damping.md`).
    pub const PULSE: Self = Self {
        linear: 0.01,
        angular: 0.01,
    };
}

impl Laws {
    /// The restitution a contact against `surface` takes. [`Self::wall_restitution`] is
    /// measured on walls alone (HD's material `3`, 26 of 26 records): a floor or reset
    /// surface keeps Pulse's [`crate::wall::BODY_RESTITUTION`], as nothing measured says what
    /// HD's pair table gives it (`(0, 2)` and `(0, 4)` read `1.0`, a pair outside it `0.0`).
    #[must_use]
    pub fn restitution_against(&self, surface: crate::Surface) -> f32 {
        if surface == crate::Surface::Wall {
            self.wall_restitution
        } else {
            self.floor_restitution
                .unwrap_or(crate::wall::BODY_RESTITUTION)
        }
    }

    /// The friction of a contact whose two sides combine to `average`: [`Self::wall_friction`]
    /// where there is any at all.
    #[must_use]
    pub fn contact_friction(&self, average: f32) -> f32 {
        match self.wall_friction {
            Some(friction) if average > 0.0 => friction,
            _ => average,
        }
    }

    /// Whether a contact on `surface` takes the wall's terms.
    #[must_use]
    pub fn resolves_as_wall(&self, surface: crate::Surface) -> bool {
        surface == crate::Surface::Wall || self.floor_restitution.is_some()
    }

    /// Pulse's laws, every title's unless it measured its own.
    pub const PULSE: Self = Self {
        engine_output_double: true,
        drag_ground: crate::passive::DRAG_GROUND,
        bank_to_yaw: crate::hover::BANK_TO_YAW_GAIN,
        bank_to_yaw_zone: crate::hover::BANK_TO_YAW_GAIN_FOUR_CORNER,
        pitch_damping_grid: None,
        wall_restitution: crate::wall::BODY_RESTITUTION,
        wall_one_sided: false,
        wall_steer_away: false,
        wall_point_rate_body_local: false,
        pending_impulse_on_side: true,
        // `Body_Integrate`'s `0.01` pair, measured per frame (`docs/physics/body-damping.md`).
        body_damping: BodyDamping::PULSE,
        integrator_steps: crate::ship::SUBSTEPS,
        air: AirLaws::NONE,
        airbrake_never_pushes: false,
        brakes_level: false,
        local_forces_after_turn: false,
        rolling_resistance_fades: false,
        momentum_rides_body: false,
        vertical_damping_needs_air: false,
        opening_clip: crate::wall::OpeningClip::Back,
        floor_restitution: None,
        stun_waits_for_slowdown: false,
        hull_contacts: crate::wall::HullContacts::EveryTriangle,
        wall_friction: None,
        pair: PairLaws::PULSE,
    };
}

impl Default for Laws {
    fn default() -> Self {
        Self::PULSE
    }
}
