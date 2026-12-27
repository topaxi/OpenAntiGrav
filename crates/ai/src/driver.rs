//! Turning a craft's state and a line into the controls a craft is flown with.
//!
//! # The plant, and why the controller has the shape it has
//!
//! `oag_physics::engine::steering` feeds `Accumulators::local_angular`, which is
//! **torque**: steering commands yaw *acceleration*, behind the first-order lag
//! of `controls::ramp_steering`. Proportional feedback on heading around that
//! (a double integrator with a lag) overshoots forever, which is what this
//! crate's first version did, wall to wall.
//!
//! So the geometry produces a **target turn rate** and the loop is closed on
//! the rate the craft has: proportional feedback on a rate is derivative
//! feedback on a heading, the damping the plant needs. `tests/closed_loop.rs` is
//! the regression and was watched failing first.

use oag_core::Rng;
use oag_core::math::Vec3;
use oag_physics::{ShipControls, ShipState, Sideshift};

use crate::field::Field;
use crate::line::{Aim, Line};
use crate::noise::{roll, wobble};
use crate::pilot::Pilot;

pub use avoidance::LOOKAHEAD as AVOIDANCE_LOOKAHEAD;
use pace::{airbrakes, corner_target, curvature_span, throttle, track_peak_curvature, trail};
pub use pads::LOOKAHEAD as PAD_LOOKAHEAD;
pub use personality::Personality;
use planned::plan_slack;
pub use reflex::Reflex;
pub use tuning::{AimTuning, Tuning, WeaponAim};
pub use weapons::{Flight, Patience};

/// Everything a driver reads that is not its own craft.
///
/// A bundle so a new channel is one line per call site, not signature churn.
#[derive(Debug, Clone, Copy)]
pub struct Context<'a> {
    /// The line to follow, and the corridor around it.
    pub line: &'a Line,
    pub tuning: &'a Tuning,
    pub pilot: &'a Pilot,
    /// What this craft can see of the rest of the grid.
    pub field: &'a Field,
    /// The yaw rate **this craft's own hull** can sustain, or `None` to fall
    /// back on [`Tuning::max_turn_rate`] alone.
    ///
    /// The one per-craft number here: `Tuning` is shared by the grid while
    /// `<Turning amount>` is authored per team (1.30 to 1.80). See
    /// [`hull_yaw_ceiling`](pace::hull_yaw_ceiling) and [`pace::corner_target`].
    /// `None` is for a caller with no craft to hand (a synthetic test, a probe).
    pub yaw_ceiling: Option<f32>,
    /// Set for a hull that is flown on its airbrakes ([`AirbrakeHull::of`]),
    /// which then steers with them; `None` for every other craft, and for a
    /// caller with no craft to hand.
    pub airbrakes: Option<AirbrakeHull>,
    /// The speed plan for this line and craft, when the race built one (see
    /// [`crate::plan`]). `None` keeps the corner model (`pace::corner_target`).
    pub plan: Option<&'a crate::SpeedPlan>,
    /// The pitch command ([`ShipControls::steer_y`]) this driver holds while its
    /// hull is airborne: [`air_trim`], or `0.0` for a caller with no craft to hand.
    pub air_trim: f32,
    /// How far this craft is ahead of the field's middle along the lap, in units (negative
    /// behind), when [`Tuning::pack_band`] is on and the caller measured it; `None` otherwise.
    /// See [`pack`].
    pub pack_lead: Option<f32>,
}

impl<'a> Context<'a> {
    /// A context with the balanced pilot, for callers that have not got one.
    #[must_use]
    pub fn new(line: &'a Line, tuning: &'a Tuning) -> Self {
        Self {
            line,
            tuning,
            pilot: &Pilot::BALANCED,
            field: &Field::EMPTY,
            yaw_ceiling: None,
            airbrakes: None,
            plan: None,
            air_trim: 0.0,
            pack_lead: None,
        }
    }

    /// [`Self::new`] with this craft's pilot and view of the field: what
    /// [`Driver::attend`] reads.
    #[must_use]
    pub fn with_field(
        line: &'a Line,
        tuning: &'a Tuning,
        pilot: &'a Pilot,
        field: &'a Field,
    ) -> Self {
        Self {
            pilot,
            field,
            ..Self::new(line, tuning)
        }
    }
}

/// The pitch command that holds a hull's in-air `weight_distribution` torque off.
///
/// **Ours, chosen, not measured.** `Ship_UpdatePitch` adds `<Misc weight_distribution>`
/// to the pitch torque on every airborne frame (`oag_physics::engine::pitch`, measured on
/// Pulse and HD, `docs/physics/airborne-ground-truth.md`), so a hull left alone in the air
/// rotates, nose up or down by team, and lands on its nose or tail. A player who knows their
/// craft holds a little stick against it; this is that stick: `-bias / (100 * pitch_air)`,
/// clamped to full deflection. The pitch-input gate drops it, as it drops a player's,
/// past 26 degrees off the track's up. Zero where the title applies no bias.
#[must_use]
pub fn air_trim(handling: &oag_physics::Handling, bias_on: bool) -> f32 {
    let gain = handling.pitch.pitch_air * oag_physics::controls::CONTROL_RANGE;
    if !bias_on || gain <= 0.0 {
        return 0.0;
    }
    (-handling.dimensions.weight_distribution / gain).clamp(-1.0, 1.0)
}

/// What a driver carries from one tick to the next.
///
/// Plain integers, so it is `Copy` and `Eq` and sits on a `Ship` inside the
/// world snapshot: state beside the world would be invisible to a replay. See
/// [ADR-0003](../../../docs/architecture/adr/0003-no-ecs.md).
///
/// **The [`Personality`] is not stored**, it is derived from [`Self::seed`]
/// each tick: storing six unchanging `f32`s would cost the type its `Eq`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Driver {
    /// Where on the line this craft was last found: the seed for the next
    /// windowed search, so it stays local and cannot latch onto stacked track.
    pub index: u32,
    /// Which driver this is, as far as [`Personality::from_seed`] is concerned.
    ///
    /// **Zero is the plain line-follower**, so `Driver::default()` has no
    /// character. The caller derives it from the race seed and the slot, so a
    /// replay fields the same field.
    pub seed: u32,
    /// Ticks this driver has driven: the argument its wander is a function of.
    ///
    /// Not a clock (`oag_core::TickClock` is the only time the simulation may
    /// read): a craft wrecked for thirty ticks resumes where it left off.
    pub phase: u32,
    /// Where this driver was placed last tick, `1`-based; `0` before it has
    /// been placed.
    ///
    /// A place that got worse is a craft just passed. **Zero is not first**:
    /// reading it as first would provoke the grid when standings first resolve.
    pub place: u8,
    /// Ticks of provocation still to run, counting down.
    ///
    /// A countdown rather than a level with a decay rate, which would be an
    /// `f32` on an `Eq` type. See [`Personality::provocation_ticks`].
    pub provocation: u16,
    /// A fingerprint of the pilot this craft is flying.
    ///
    /// **Hashed, unlike `Ship::handling`, on purpose.** Handling comes off the
    /// player's disc and matches on every machine with that disc. A pilot can
    /// come out of `<config dir>/oag/pilots/`, which **differs between machines
    /// by design**: left out, two machines running "the same race" with
    /// different `winston.toml` files would hash identically, a gate claiming
    /// an agreement it does not have.
    ///
    /// A digest of the **resolved numbers, not of the name**. `0` for
    /// [`Driver::default`]; no built-in pilot digests to zero.
    ///
    /// It says "these differ", not *which*: 32 bits cannot be inverted, so the
    /// composition root logs every roster entry's name and digest at startup.
    pub pilot: u32,
    /// Ticks left of a braking point this driver is in the middle of missing.
    ///
    /// The whole of mistake injection. `docs/gameplay/ai.md` calls recovery the
    /// expensive half, but this controller follows a line, so recovery is what
    /// it was already doing: a mistake is holding the throttle through a corner
    /// it should have braked for. An integer, for [`Self::provocation`]'s reason.
    pub mistake: u16,
    /// The highest [`pace::corner_target`] curvature seen since the line last
    /// went straight, as `f32::to_bits`.
    ///
    /// Tells [`pace::trail`] the corner is opening up rather than being
    /// entered, which `speed < target` does not on Talon's Junction (see that
    /// function). Bits for [`Self::provocation`]'s reason; `0` is `0.0`.
    pub peak_curvature: u32,
    /// What this driver has noticed of the craft around it, and what it is
    /// still noticing: reaction latency, see [`Reflex`]. Integers, for
    /// [`Self::provocation`]'s reason; `Reflex::IDLE` before the first tick is
    /// not the same as having looked and seen nobody.
    pub reflex: Reflex,
    /// Whether this driver has already decided about a barrel roll during the
    /// flight it is in.
    ///
    /// One decision per airborne window, which is what makes
    /// [`Personality::roll_chance`] a probability rather than a rate. Set on the
    /// first tick past [`Personality::roll_airtime`] whichever way it went, and
    /// cleared on landing.
    pub roll_decided: bool,
    /// Which line it is on and what it decided at the last fork: [`crate::branch`].
    pub branching: crate::branch::Branching,
    /// Whether a craft-to-craft contact the race resolved on this craft since
    /// its last drive was at its own nose ([`Self::feel_craft_contact`]): the
    /// craft is pushing a rival in line ahead. Read and cleared by the next
    /// [`Self::drive`] (a full lift, see `caution`) and cleared by
    /// [`Self::attend`].
    pub nose_contact: bool,
    /// The contact push, as `f32::to_bits`: how far across the corridor craft
    /// contacts have pushed this driver's aim, in the fraction-of-the-room units
    /// of `drift`, positive to the right. The original's `Ai_PlanLane` law
    /// (`driver+0x3b8`, `docs/ghidra/functions/psp-pulse-usa/ai-controls.md`,
    /// "Contact push"): [`CONTACT_PUSH`] away from the contact point per craft
    /// contact ([`Self::feel_craft_contact`]), clamped to
    /// [`CONTACT_PUSH_MAX`], times [`CONTACT_PUSH_DECAY`] every drive. It
    /// reaches the aim through [`Self::contact_lane`], not at once.
    pub contact_push: u32,
    /// The original's lane ring carrying [`Self::contact_push`] to the aim:
    /// see [`ContactLane`].
    pub contact_lane: ContactLane,
}

/// How much of the line either side of the last index a driver looks at.
///
/// Wide enough to find a craft knocked sideways, narrow enough not to cross to
/// a stacked section. Eight craft pay it every tick.
const SEARCH_WINDOW: usize = 48;

/// The pitch command held on the ground over the run-up to a gap the road
/// dives into ([`Line::is_diving_takeoff`]): full deflection, nose up.
///
/// **Chosen, not measured**: what a player does at a lip on a descent. On
/// 2048's `sol` (the gap after the pad at ring sample 3530) a craft that
/// follows the road off the lip sinks under the far side whatever it holds in
/// the air; nose up on the run-up it lands, 5 units/s slower at the lip. Half
/// deflection does not carry the slowest hull over
/// (`docs/gameplay/ai.md`, "A lip on a descent is taken nose up").
const PULL_UP: f32 = 1.0;

/// The most provocation a driver can carry, in ticks (ten seconds), so a craft
/// having a bad race cannot bank grievance forever.
const PROVOCATION_MAX: u16 = 600;

/// The noise stream ramming decisions are rolled against.
const RAM_STREAM: u32 = 1;

/// How often a driver at full `ram` takes a shot at a rival alongside: once a second.
const RAM_RATE: f32 = 1.0 / 60.0;

/// The noise stream mistakes are rolled against.
const MISTAKE_STREAM: u32 = 3;

/// How long a missed braking point lasts. Half a second, which at racing speed
/// is comfortably past the point the driver should have lifted.
const MISTAKE_TICKS: u16 = 30;

/// The noise stream weapon decisions are rolled against.
const WEAPON_STREAM: u32 = 2;

/// The noise stream the barrel roll's commit decision is rolled against.
const ROLL_STREAM: u32 = 4;

/// The stream for which way a roll goes: separate from [`ROLL_STREAM`], else a
/// pilot with a high [`Personality::roll_chance`] would only roll one way.
const ROLL_SIDE_STREAM: u32 = 5;

/// How often a driver at full `trigger` fires once it has a target, per tick.
///
/// **A rate, not a probability**: at `1.0` the median wait is about thirteen
/// ticks, at `0.2` about a second and a half.
const TRIGGER_RATE: f32 = 0.05;

/// How much corridor room a driver wants on the side it is shifting toward,
/// measured **from where the craft is**, not from the line.
///
/// Was `3.0`, under half the median 8.2 units a shift covers on `16_Track`.
/// Twelve plus the craft's own room took the rammer ending up outside the
/// corridor from 54 of 208 to 11 of 138; neither half does much alone. Sweep:
/// `docs/gameplay/ai.md`, guarded by `crates/raceplay/tests/ram_ground_truth.rs`.
///
/// **Ours, and measured against one hull.** Reach scales with
/// `handling.airbrake.sideshift / mass` (`450` against `1` on Pulse), which
/// `Context` cannot see.
const RAM_CLEARANCE: f32 = 12.0;

/// The turn, in radians across the stretch to the aim point, at which
/// [`Personality::inside`] asks for all the room it is allowed.
///
/// `Line::bend` is about a tenth of a radian on a corner taken at speed, so
/// without a scale `inside` would read as broken. Ours, a feel knob: about nine
/// degrees.
const FULL_BEND: f32 = 0.15;

impl Driver {
    /// A driver with a character of its own, from a seed; see
    /// [`Personality::from_seed`] (zero is the plain line-follower).
    #[must_use]
    pub fn seeded(seed: u32) -> Self {
        Self {
            seed,
            ..Self::default()
        }
    }

    /// The driver for one slot of a race, from the race seed and slot alone, so
    /// replays field the same eight characters. Slot zero is the player's and
    /// gets the plain line-follower.
    #[must_use]
    pub fn for_slot(race_seed: u64, slot: u32) -> Self {
        if slot == 0 {
            return Self::default();
        }
        // Mix the slot into the high bits so slots 1 and 2 are not neighbours.
        let mixed = race_seed ^ u64::from(slot).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let seed = Rng::new(mixed).next_u32();
        // Zero is the plain driver; do not field one by accident.
        Self::seeded(if seed == 0 { 1 } else { seed })
    }

    /// This driver's character. Derived, not stored - see [`Self::seed`].
    #[must_use]
    pub fn personality(&self, pilot: &Pilot) -> Personality {
        Personality::from_pilot_seed(pilot, self.seed)
    }

    /// Finds the craft on `line` the way [`Self::drive`] does, without
    /// driving: the windowed search around the last index. For a craft flown
    /// by another driver (the campaign's `crate::original`) whose place on the
    /// line still decides its hover surface, its respawn point and what the
    /// rest of the field sees of it.
    pub fn locate(&mut self, line: &Line, position: Vec3) {
        if !line.is_empty() {
            self.index = line.nearest(position, self.index as usize, SEARCH_WINDOW) as u32;
        }
    }

    /// Notes a craft-to-craft contact the race resolved on this craft, at
    /// `point`, the pair's midpoint (`oag_physics::pair::PairContact::point`):
    /// [`Self::nose_contact`] when it lies in front of the hull's centre and
    /// within `half_width` across it (the collision box's,
    /// `oag_physics::pair::half_extents`), so the rival sits in line ahead
    /// within the two boxes' width. The same record the original's planner reads
    /// for its contact push (`docs/gameplay/ai.md`, "The two rules (what keeps the original's craft apart)"); what this driver
    /// does with it is its own.
    pub fn feel_craft_contact(&mut self, body: &oag_physics::Body, half_width: f32, point: Vec3) {
        let to = point - body.position;
        let across = to.dot(body.right());
        if to.dot(body.forward()) > 0.0 && across.abs() < half_width {
            self.nose_contact = true;
        }
        // Away from the point: a point on the left (`dot(left, to) >= 0`)
        // pushes right.
        let away = if -across >= 0.0 {
            CONTACT_PUSH
        } else {
            -CONTACT_PUSH
        };
        let push =
            (f32::from_bits(self.contact_push) + away).clamp(-CONTACT_PUSH_MAX, CONTACT_PUSH_MAX);
        self.contact_push = push.to_bits();
    }

    /// Whether a takeoff lies within the run-up this driver flies its own way
    /// (no lift, the plan's clearing speed) from where it last located itself.
    #[must_use]
    pub fn on_run_up(&self, line: &Line) -> bool {
        line.takeoff_within(self.index as usize, planned::RUN_UP_REACH)
    }

    /// Advances what [`Self::drive`] advances besides the controls: what the
    /// driver has noticed of `ctx.field`, its noise phase and its provocation.
    /// For a craft another driver steers (the original's, `crate::original`):
    /// the weapon gates (`wants_to_fire`, `wants_to_drop`, `holds_fire`, and
    /// `weapon_ai`'s rolls, which draw on this driver's noise) read all three.
    /// Without it they read a frozen phase, so each craft rolled one constant
    /// number for a whole race, and an opponent flown by the original driver
    /// never spent the weapon it picked up (measured on all five titles,
    /// `docs/gameplay/ai.md`). Call it once a tick, after [`Self::locate`].
    pub fn attend(&mut self, ctx: &Context<'_>) {
        self.nose_contact = false;
        self.contact_push = 0;
        self.contact_lane.forget();
        if ctx.line.is_empty() {
            return;
        }
        self.reflex.advance(ctx.field, ctx.tuning.reaction_ticks);
        let noticed = self.reflex.filter(ctx.field);
        self.phase = self.phase.wrapping_add(1);
        let pilot = ctx.pilot;
        let ctx = &Context {
            field: &noticed,
            ..*ctx
        };
        // Drawing its character costs twenty draws, and only a craft just passed asks for it.
        self.stew(ctx, |driver| driver.personality(pilot).provocation_ticks);
    }

    /// Chooses this tick's controls and advances the driver's place on the line.
    ///
    /// Returns released controls when there is no line, which leaves opponents
    /// on the grid.
    pub fn drive(&mut self, state: &ShipState, ctx: &Context<'_>) -> ShipControls {
        let _span = oag_physics::tick_span::enter(oag_physics::tick_span::Part::Ai);
        let (line, tuning) = (ctx.line, ctx.tuning);
        if line.is_empty() {
            return ShipControls::default();
        }

        let pushing = std::mem::take(&mut self.nose_contact);
        // What this driver has noticed, not what the caller measured. Advanced
        // before it is read so a wait that runs out this tick is acted on now.
        self.reflex.advance(ctx.field, tuning.reaction_ticks);
        let noticed = self.reflex.filter(ctx.field);
        let ctx = &Context {
            field: &noticed,
            ..*ctx
        };

        let personality = self.personality(ctx.pilot);
        // On a plan a line is a handicap (`Personality::spent`, `plan_slack`).
        // Off one it is untouched, not multiplied by one: that moves bits.
        let personality = if ctx.plan.is_some_and(|plan| plan.len() == line.len()) {
            personality.spent(plan_slack(ctx, &personality, self.index as usize))
        } else {
            personality
        };
        let body = &state.body;
        let forward = body.forward();

        let index = line.nearest(body.position, self.index as usize, SEARCH_WINDOW);
        self.index = index as u32;
        self.contact_lane.advance(
            f32::from_bits(self.contact_push),
            lap_fraction(line, index),
            self.branching.route,
        );
        // Only ticks this driver actually drove. See [`Self::phase`].
        self.phase = self.phase.wrapping_add(1);
        self.stew(ctx, |_| personality.provocation_ticks);

        // Forward speed: a craft sliding sideways is not approaching its corner
        // at that speed.
        let speed = body.linear_velocity.dot(forward).max(0.0);
        let look =
            (tuning.look_min + tuning.look_speed * speed).min(tuning.look_max) * personality.look;

        let steer = self.steering(state, ctx, look, speed, &personality);
        self.contact_push = (f32::from_bits(self.contact_push) * CONTACT_PUSH_DECAY).to_bits();
        let window = look * tuning.brake_lookahead * personality.patience;
        let step = curvature_span(tuning, look);
        let curvature =
            line.max_curvature_stepped(index, window, pace::curvature_chord(tuning, step), step);
        // The plan when the race built one, else the corner model. A level and
        // a pilot handicap the plan by [`plan_margin`], not by believing in
        // less grip.
        let followed = ctx.plan.filter(|plan| plan.len() == line.len());
        let target = match followed {
            Some(plan) => {
                let run_up = line.takeoff_within(index, planned::RUN_UP_REACH);
                let approach = planned::Approach::at(line, index, run_up);
                let target = planned::target(plan, index, speed, tuning, &personality, approach);
                // A plan learned on a quicker-turning hull is followed at the
                // share this one can carry (`SpeedPlan::share_for`), in corners
                // only: the speed a gap needs is the gap's, whatever the hull
                // turns at. A gap too short to be a takeoff needs its speed too.
                if run_up || line.is_gap_approach(index) {
                    target
                } else {
                    target * plan.share_for(ctx.yaw_ceiling)
                }
            }
            None => corner_target(curvature, tuning, &personality, ctx.yaw_ceiling),
        };
        // Every tick, saturated or not - see [`track_peak_curvature`]'s own doc.
        self.peak_curvature =
            track_peak_curvature(curvature, f32::from_bits(self.peak_curvature), tuning).to_bits();
        self.blunder(tuning, speed, target, followed, index);
        let (thrust, brake) = if self.mistake > 0 {
            // Sailing through it. See [`Self::mistake`].
            (1.0, 0.0)
        } else if state.time_airborne > 0.0 {
            // No lateral grip airborne, so a symmetric brake is pure loss of the
            // forward speed a landing needs. Chosen, not measured, no confidence
            // score: our own behaviour. See `docs/gameplay/ai.md`, "The
            // jump-clearing failure".
            (1.0, 0.0)
        } else if followed.is_some() {
            // The plan's own follower, the law it was learned with.
            crate::plan::longitudinal(speed, target)
        } else {
            throttle(speed, target, tuning)
        };
        // No lift on the run-up to a gap: clearing speed cannot be bought back
        // in the air. Chosen, not measured.
        let thrust = if line.is_takeoff(index) || line.is_diving_approach(index) {
            thrust
        } else {
            thrust * self.caution(ctx, &personality, pushing)
        };
        // Too slow to clear a gap whose run-up carries its climb: lift, and fall
        // short under the far side rather than into its face. See
        // [`planned::short_of_gap`].
        let thrust = if state.time_airborne <= 0.0
            && followed.is_some_and(|plan| planned::short_of_gap(line, plan, index, speed))
        {
            0.0
        } else {
            thrust
        };
        let thrust = if state.time_airborne > 0.0 {
            thrust
        } else {
            pack::eased_thrust(thrust, line, index, tuning.pack_band, ctx.pack_lead)
        };
        // A hull flown on its airbrakes shifts back when it runs wide of a corner,
        // and lifts once outside the corridor ([`airbrake_turning::Wide`]).
        let wide = ctx
            .airbrakes
            .and_then(|_| airbrake_turning::Wide::of(state, line, index, steer.command));
        let thrust = if wide.is_some_and(|wide| wide.lift) {
            0.0
        } else {
            thrust
        };
        // Both timers are seconds still running, so "recovering" lasts while
        // either does: the window the differential buys nothing in (see `trail`).
        let recovering = state.slowdown_timer > 0.0 || state.stun_timer > 0.0;
        // A hull flown on its airbrakes holds the side it steers to as hard as
        // it steers; every other hull spends a differential only where the
        // stick has run out ([`trail`]).
        let differential = match ctx.airbrakes {
            Some(_) => steer.command,
            None => trail(
                &steer,
                curvature,
                f32::from_bits(self.peak_curvature),
                recovering,
                tuning,
                &personality,
            ),
        };
        let (airbrake_left, airbrake_right) = match ctx.airbrakes {
            Some(_) => fold_airbrakes(ctx.airbrakes, brake, differential, tuning),
            None if followed.is_some() => crate::plan::airbrakes(brake, differential),
            None => airbrakes(brake, differential, tuning.brake_floor),
        };

        ShipControls {
            steer_x: steer.command,
            // `oag_physics::forces::evaluate` reads `grounded` (last frame's contacts) on entry, as this does.
            steer_y: if state.grounded <= 0.0 {
                ctx.air_trim
            } else if line.is_diving_takeoff(index) {
                PULL_UP
            } else {
                0.0
            },
            thrust,
            airbrake_left,
            airbrake_right,
            sideshift: match (self.ram(state, ctx, &personality), wide) {
                (Sideshift::None, Some(wide)) => wide.shift(state),
                (ram, _) => ram,
            },
            roll_request: self.wants_to_roll(state, &personality),
            // Every tick: it also gates the gesture, which this driver's own
            // steering can complete by accident. See
            // `oag_physics::barrel_roll::within_budget`.
            roll_shield_floor: personality.roll_floor,
            ..ShipControls::default()
        }
    }

    /// Whether the line for `distance` ahead allows `speed`.
    ///
    /// The cornering limit [`throttle`] brakes against, asked about a speed the
    /// craft does not have yet: **a boost wants to know**. The braking horizon
    /// is built from the current speed, so a Turbo at 126 puts a craft through
    /// the next corner at 270 having checked 160 units (measured on `16_Track`,
    /// `docs/gameplay/ai.md`).
    #[must_use]
    pub fn allows_speed(&self, ctx: &Context<'_>, speed: f32, distance: f32) -> bool {
        if ctx.line.is_empty() || distance <= 0.0 {
            return true;
        }
        let look = ctx.tuning.look_min + ctx.tuning.look_speed * speed;
        let step = curvature_span(ctx.tuning, look);
        let curvature = ctx.line.max_curvature_stepped(
            self.index as usize,
            distance,
            pace::curvature_chord(ctx.tuning, step),
            step,
        );
        speed
            <= corner_target(
                curvature,
                ctx.tuning,
                &self.personality(ctx.pilot),
                ctx.yaw_ceiling,
            )
    }

    /// Whether a boost to `peak` lasting `ticks` is safe from where this
    /// driver is: the gate an opponent's Turbo is fired on.
    ///
    /// **Chosen, not measured.** The original's weapon AI has no such gate:
    /// its Turbo goes on the fire roll alone (`docs/ghidra/functions/
    /// psp-pulse-usa/weapon-ai.md`, "The Turbo has no gate in the original").
    /// This driver brakes for what it follows, and a boost is thrust it cannot
    /// lift off, so it asks first.
    ///
    /// Two tests over the stretch `peak` covers in `ticks`, and both must pass:
    ///
    /// - **the plan**, when one matches the line: every target at least
    ///   `peak`, at the share this hull carries
    ///   ([`crate::SpeedPlan::share_for`]). The targets hold their braking
    ///   zones, so a stretch that clears leaves room to brake after it;
    /// - **the corner model** ([`Self::allows_speed`]), because a plan's
    ///   target where its search never had to slow is unbounded rather than
    ///   verified. Alone, the plan passed three Turbos on `03`, `04` and
    ///   `16_Track` that met a wall 25 to 40 ticks later; alone, the corner
    ///   model passed five of eight that did the same elsewhere.
    ///
    /// And a third: **no takeoff** ([`Line::takeoff_within`]) in that stretch. A jump is
    /// cleared at the speed its run-up gives; a boost carried onto the lip flies the craft
    /// past the landing (`docs/gameplay/ai.md`, "The Turbo gate reads the plan"). The Turbo
    /// is held until the craft is past the takeoff.
    ///
    /// And a fourth, given the hull's `gravity`: **no crest in that stretch the peak
    /// leaves the road over and comes down further off the line than the corridor is wide**
    /// ([`Line::flight_strays`]). The corner model reads a crest as a bend to turn
    /// through, not one to fly off; a boosted craft over a long convex climb flies
    /// straight on while the road turns under it (`docs/gameplay/ai.md`, "The Turbo
    /// gate reads the plan"). `None` for a caller with no hull to hand.
    #[must_use]
    pub fn affords_boost(
        &self,
        ctx: &Context<'_>,
        peak: f32,
        ticks: f32,
        gravity: Option<crate::Gravity>,
    ) -> bool {
        let stretch = peak * ticks * planned::PLAN_DT;
        if ctx.line.takeoff_within(self.index as usize, stretch) {
            return false;
        }
        let plan_allows = ctx
            .plan
            .filter(|plan| plan.len() == ctx.line.len())
            .is_none_or(|plan| {
                let lowest = plan.target_ahead(self.index as usize, peak, ticks, planned::PLAN_DT);
                lowest * plan.share_for(ctx.yaw_ceiling) >= peak
            });
        // The flights last: they cost many times the other tests together, and a craft that
        // waits with a Turbo asks every tick.
        plan_allows
            && self.allows_speed(ctx, peak, stretch)
            && gravity.is_none_or(|gravity| {
                !ctx.line
                    .flight_strays(self.index as usize, stretch, peak, gravity)
            })
    }

    /// The steering command, as a turn-rate error.
    ///
    /// Pure pursuit: the arc to a point on the line has curvature
    /// `k = 2 * e / L^2` (`e` the aim point's offset from the nose, `L` its
    /// distance). Times speed that is the yaw rate needed, and the loop closes
    /// on its difference from the rate the craft has.
    ///
    /// **`L` is the measured distance, not the requested lookahead**: they
    /// differ on a curve and `k` divides by the square. It is the 3D distance,
    /// not the one in the craft's plane: a road bending vertically has a 3D chord
    /// within `θ²/24` of the distance unrolled along it, and the in-plane one
    /// moves with the craft's pitch. Cross-track error needs no term of its own,
    /// the aim point already carries it (a second term double-counted it).
    ///
    /// **The command feeds the wanted rate forward through the hull's steady yaw
    /// per unit of input**, [`pace::hull_yaw_ceiling`] (the rate held at full
    /// lock), and closes the loop on what is left. A proportional loop alone holds
    /// any turn only by a standing error, `command / rate_gain`: 11 to 14 per
    /// cent of the wanted rate on every held turn, which left a Pulse-handled
    /// craft a steady six units wide up Sebenco Climb's bend (`docs/gameplay/ai.md`,
    /// "The 3D distance is the law, and the rate loop's standing error is the
    /// cause"). No feed-forward without a hull (`Context::yaw_ceiling` `None`).
    ///
    /// **Nor where the line from the craft to its aim point crosses a sample
    /// with no road under it** ([`Line::unsupported_between`]): the hull's
    /// steady yaw is a rate held with grip, and a turn whose far end lies past
    /// a gap is not one the craft holds on the ground. Fed forward there, it
    /// carried a turn onto the lip that the loop alone had already unwound, and
    /// the craft left `06_Track`'s drop at sample 1196 rotated against the
    /// landing. **Nor while the craft is off the ground**, for the same reason:
    /// fed forward again once the aim had cleared a gap but the craft had not,
    /// 2048 `sol`'s Novice field flew past the landing of its jump at 4390 and
    /// one craft was put back before it ten times (`docs/gameplay/ai.md`,
    /// "A turn past a gap is not fed forward").
    fn steering(
        &self,
        state: &ShipState,
        ctx: &Context<'_>,
        look: f32,
        speed: f32,
        personality: &Personality,
    ) -> Steer {
        let (line, tuning) = (ctx.line, ctx.tuning);
        let body = &state.body;
        let aim = line.aim(self.index as usize, look);
        let held_with_grip =
            state.is_grounded() && !line.unsupported_between(self.index as usize, aim.index);
        // The drift moves the aim point, not the command: noise on a rate loop
        // with gain five is unfiltered, noise on the aim is a different line.
        let aim = aim.point + self.drift(&aim, look, ctx, personality, Some(body));
        let to_aim = aim - body.position;
        let distance = to_aim.length();
        if distance <= f32::EPSILON {
            return Steer::STRAIGHT;
        }

        // Positive is to the craft's right.
        let offset = to_aim.dot(body.right());
        let curvature = 2.0 * offset / (distance * distance);
        let wanted =
            (curvature * speed.max(1.0)).clamp(-tuning.max_turn_rate, tuning.max_turn_rate);

        // Positive yaw about the craft's up turns it left (right-hand rule,
        // forward on -Z); using "turning right" keeps signs equal to the
        // steering input's. Craft up, never world up: wrong once the track rolls.
        let actual = -body.angular_velocity.dot(body.up());

        let rate_error = wanted - actual;
        // An airbrake's yaw grows with speed, so a hull that turns on them is
        // fed forward through what it has at the speed it is at.
        let ceiling = ctx
            .airbrakes
            .map(|hull| hull.yaw_at(speed))
            .or(ctx.yaw_ceiling);
        let feed = ceiling
            .filter(|&ceiling| ceiling > 0.0 && held_with_grip)
            .map_or(0.0, |ceiling| wanted / ceiling);
        let gain = if ctx.airbrakes.is_some() {
            tuning.rate_gain * airbrake_turning::FEEDBACK
        } else {
            tuning.rate_gain
        };
        Steer {
            command: (feed + gain * rate_error).clamp(-1.0, 1.0),
            rate_error,
        }
    }

    /// Decides whether this driver is about to miss a braking point, and
    /// counts down one it is already missing.
    ///
    /// Rolled only where it would otherwise brake: a mistake on a straight
    /// shows nothing and would waste the rate. The rate is per tick *of
    /// braking*, roughly once a second spent slowing.
    ///
    /// **Never within [`planned::TIGHT_REACH`] of a sample the plan passed a wall
    /// closely**, the same corners [`plan_slack`] holds to the plan's line:
    /// there the line is the only one known to fit at the plan's speed, so a missed
    /// braking point has no recovery short of the wall. Under a weaker brake (Wipeout
    /// Pure's half drag) the craft cannot shed the overshoot in time, and those
    /// mistakes were the whole of the Novice field's extra walls (`docs/gameplay/ai.md`,
    /// "Mistakes are never into a tight corner").
    fn blunder(
        &mut self,
        tuning: &Tuning,
        speed: f32,
        target: f32,
        plan: Option<&crate::SpeedPlan>,
        index: usize,
    ) {
        if self.mistake > 0 {
            self.mistake -= 1;
            return;
        }
        // Seed zero never errs, like its missing personality: `Driver::default()`
        // is what every exact assertion here and in `oag-trace` is written
        // against. See `Personality::from_seed`.
        if self.seed == 0 || tuning.mistake_rate <= 0.0 || speed <= target {
            return;
        }
        if plan.is_some_and(|plan| plan.tight_within(index, planned::TIGHT_REACH)) {
            return;
        }
        if roll(self.seed, self.phase, MISTAKE_STREAM) < tuning.mistake_rate {
            self.mistake = MISTAKE_TICKS;
        }
    }

    /// Advances the grudge: notices being overtaken, and lets it cool.
    ///
    /// A worse place is a craft just passed. Both places must be real: `0`
    /// means unplaced. Provocation does **not** touch
    /// [`Personality::commitment`]: an angry AI driving into the scenery reads
    /// as a bug. It scales what a driver does to *other craft*.
    ///
    /// `sting` is [`Personality::provocation_ticks`], asked for only when it counts.
    fn stew(&mut self, ctx: &Context<'_>, sting: impl Fn(&Self) -> f32) {
        let now = ctx.field.place;
        if now != 0 && self.place != 0 && now > self.place {
            let sting = sting(self) as u16;
            self.provocation = self.provocation.saturating_add(sting).min(PROVOCATION_MAX);
        }
        self.provocation = self.provocation.saturating_sub(1);
        self.place = now;
    }

    /// How provoked this driver is, `0.0..=1.0`.
    fn provoked(&self) -> f32 {
        f32::from(self.provocation) / f32::from(PROVOCATION_MAX)
    }

    /// How much of its thrust this driver keeps when closing on a craft ahead,
    /// `0.0..=1.0`.
    ///
    /// **A lift, never a brake**: braking mid-corner spends the grip holding
    /// it. The speed target still owns braking. Exists because [`Self::social`]
    /// and [`Personality::inside`] sometimes move craft toward each other and
    /// nothing else reacts to a closing gap.
    ///
    /// # A craft pushing another nose to tail lifts fully, whoever drives it
    ///
    /// `pushing` is [`Driver::nose_contact`]: last tick this craft's nose was
    /// in a craft contact with a rival in line ahead. Then the whole lift,
    /// whatever the personality and the closing speed. Such a rival is filed
    /// [`Field::alongside`], and while the hulls touch the pair resolver holds
    /// the closing speed near zero, so the closing-gated lift below never saw
    /// it: the follower held full thrust into a leader braking for its own
    /// target for up to 627 ticks (`docs/gameplay/ai.md`, "This project's
    /// driver does not push a craft nose to tail").
    fn caution(&self, ctx: &Context<'_>, personality: &Personality, pushing: bool) -> f32 {
        if pushing {
            return 0.0;
        }
        if personality.caution <= 0.0 {
            return 1.0;
        }
        let Some(rival) = ctx.field.ahead else {
            return 1.0;
        };
        if rival.gap <= 0.0 || rival.gap >= CAUTION_RANGE || rival.closing <= 0.0 {
            return 1.0;
        }
        let closeness = (CAUTION_RANGE - rival.gap) / CAUTION_RANGE;
        let closing = (rival.closing / CLOSING_FULL).clamp(0.0, 1.0);
        (1.0 - personality.caution * closeness * closing).clamp(0.0, 1.0)
    }

    /// Yielding and blocking, as **one signed lean** toward or away from the
    /// craft behind, in the fraction-of-the-room units of [`Self::drift`].
    ///
    /// One term, not two: separately gated courtesy and defence fight and the
    /// craft jitters; as two signs of one number a pilot sits at
    /// `defence - courtesy`. Continuous in the gap, so no slew limiter or state.
    ///
    /// # A touching rival is `alongside`, not `behind`
    ///
    /// Found from play 2026-09-07: two touching craft produced no lateral
    /// response, since this read only [`Field::behind`] while `field_for`
    /// buckets a rival as [`Field::alongside`] inside `ALONGSIDE_GAP` (16) and
    /// `ALONGSIDE_WIDTH` (12). The lean dropped to zero at contact, and
    /// `oag_physics::pair::resolve`'s nudge fought both drivers' aim, which
    /// read as sticking. So `alongside` is read too and preferred, being the
    /// more urgent. No new constant, and none of the existing ones moved.
    ///
    /// `ALONGSIDE_GAP` is a little past [`SOCIAL_MIN_GAP`] (14), so blocking
    /// can still fire between 14 and 16, before anything touches; a real hull
    /// touch (3-6 units, `oag_physics::pair::overlap`) is well inside.
    /// **Chosen, not measured**, no confidence score: the original has no
    /// social term. Before the fix a real 8-craft `VENOM` race's pair `(4,7)`
    /// resolved on 90 consecutive ticks; the acceptance test is the longest
    /// streak (see the ground-truth test added with it).
    ///
    /// It will not:
    ///
    /// - **Take over the whole line**: capped at [`SOCIAL_MAX`].
    /// - **Swerve into somebody already there**: below [`SOCIAL_MIN_GAP`] it
    ///   stops, a block is something you do early.
    /// - **Act mid-corner**: both are straight-line manoeuvres. The gate is the
    ///   normalised `bend` the inside line uses.
    /// - **React equally to a craft holding station and one closing**: closing
    ///   earns the rest of the lean on top of [`PRESENCE_SHARE`].
    /// - **Guess a side from noise**: a rival dead astern has a meaningless
    ///   offset sign, so inside a deadband the side comes from the corner ahead
    ///   (yield toward its outside).
    fn social(&self, ctx: &Context<'_>, personality: &Personality, bend: f32) -> f32 {
        let touching = ctx.field.alongside;
        let Some(rival) = touching.or(ctx.field.behind) else {
            return 0.0;
        };
        // Provocation scales covering, not yielding: a passed driver defends
        // harder, it does not get more polite (see `Self::stew`). Clamped before
        // the budget scale so the lean saturates rather than overrunning the
        // aim budget.
        let lean =
            (personality.defence * (1.0 + self.provoked()) - personality.courtesy).clamp(-1.0, 1.0);

        let gap = rival.gap.abs();
        if gap >= AWARENESS_RANGE {
            return 0.0;
        }
        // Inside the close range only yielding survives ([`SOCIAL_MIN_GAP`]),
        // and everybody yields at least [`CONTACT_FLOOR`] when alongside.
        let lean = if touching.is_some() && gap < SOCIAL_MIN_GAP {
            lean.min(-CONTACT_FLOOR)
        } else if gap < SOCIAL_MIN_GAP {
            lean.min(0.0)
        } else {
            lean
        };
        if lean == 0.0 {
            return 0.0;
        }
        let closeness = (AWARENESS_RANGE - gap) / AWARENESS_RANGE;
        let closing = (rival.closing / CLOSING_FULL).clamp(0.0, 1.0);
        let pressure = closeness * (PRESENCE_SHARE + (1.0 - PRESENCE_SHARE) * closing);
        // `bend` is normalised by `FULL_BEND` and clamped: one at a corner,
        // zero on a straight.
        let corner_gate = 1.0 - bend.abs().min(1.0);

        // Dead astern the sign is noise: use the corner's outside instead.
        let side = if rival.offset.abs() > ASTERN_DEADBAND {
            rival.offset.signum()
        } else if bend.abs() > f32::EPSILON {
            -bend.signum()
        } else {
            return 0.0;
        };

        // Two budgets, since the halves fail differently: blocking swerves into
        // somebody and is kept tight; yielding gets more, but not the corridor,
        // or a craft reads as having given up.
        let budget = if lean > 0.0 { SOCIAL_MAX } else { YIELD_MAX };
        lean * side * pressure * corner_gate * budget
    }

    /// How far off the authored line this driver is aiming, as a world-space
    /// vector across it.
    ///
    /// A constant lean plus a slow drift, as a fraction of the room on the side
    /// being leant toward (the sides differ), scaled by
    /// [`Tuning::corridor_use`] and clamped against the corridor anyway.
    ///
    /// Zero when the line has no corridor (a synthetic line, driven exactly):
    /// guessing a lateral axis from world up is wrong once the track rolls
    /// (`docs/formats/track.md`).
    ///
    /// `body` is this craft's own, which lining up a shot needs to place the rival
    /// (`aim.rs`); `None` leaves that term out.
    fn drift(
        &self,
        aim: &Aim,
        look: f32,
        ctx: &Context<'_>,
        personality: &Personality,
        body: Option<&oag_physics::Body>,
    ) -> Vec3 {
        let Some(frame) = aim.corridor else {
            return Vec3::ZERO;
        };
        let phase = self.phase as f32 * personality.wander_rate;
        // The seed is the driver's, so equal amplitudes still wander apart.
        let wobbled = personality.wander * wobble(self.seed, phase);
        // Which way the corner goes, not how hard: an inside line swaps sides
        // with the corner, so this axis reads geometry. Fades to zero on a
        // straight. Measured from the craft's own index, not the aim point's,
        // which is already `look` downtrack: three spans of `look / 3.0` sample
        // the stretch being steered through.
        let bend = (ctx
            .line
            .bend(self.index as usize, look / 3.0, frame.lateral)
            / FULL_BEND)
            .clamp(-1.0, 1.0);
        let inside = personality.inside * bend;
        let social = self.social(ctx, personality, bend);
        // Summed, not overriding, so a driver dodging a mine still drives a
        // line; avoidance has the largest budget and still has to win. See
        // [`Driver::avoidance`].
        let avoidance = self.avoidance(ctx.field.hazard);
        // The ring is read where the aim is, as the original reads it at its
        // lookahead sample (`AiLane_At(ahead.progress)`).
        let push = self.contact_lane.at(lap_fraction(ctx.line, aim.index));
        // On a plan the bias, wander and inside line arrive already spent
        // (`Personality::spent`). Avoidance and the social terms are about other
        // craft and are never scaled.
        let wanted =
            (personality.line_bias + wobbled + inside + social + avoidance + push).clamp(-1.0, 1.0);
        // Fractions of the room are clamped once here; the pad pull is in units,
        // and the corridor clamp backstops both.
        let mut offset = wanted * frame.room(wanted) * ctx.tuning.corridor_use * personality.width;
        if let Some(lane) = self.lane_offset(ctx, &frame) {
            offset += lane;
        }
        let pad = ctx.field.pad.filter(|pad| {
            !pad.optional
                || !ctx.plan.is_some_and(|plan| {
                    plan.len() == ctx.line.len()
                        && plan.tight_within(self.index as usize, planned::TIGHT_REACH)
                })
        });
        let offset = Self::toward_pad(offset, pad, avoidance != 0.0);
        let offset = body.map_or(offset, |body| {
            self.toward_target(offset, ctx, aim, &frame, body)
        });
        frame.lateral * frame.clamp(offset)
    }

    /// This driver's lane ([`Tuning::lanes`]) as an offset across `frame`, in units. Whatever
    /// the driver's level, except where only the plan's line is known to fit
    /// (`planned::lane_share`).
    fn lane_offset(&self, ctx: &Context<'_>, frame: &crate::Frame) -> Option<f32> {
        let lanes = ctx.tuning.lanes?;
        let share = planned::lane_share(ctx, self.index as usize);
        let lane = lanes.lane(self.seed, self.phase) * share;
        Some(lane * frame.room(lane) * lanes.reach)
    }
}

/// How far behind a rival has to be before it stops being this driver's
/// problem, in units along the track. Ours: wide enough to see a closing craft
/// before it arrives, narrow enough not to defend against one a corner away.
pub const AWARENESS_RANGE: f32 = 120.0;

/// The closing speed, in units a second, at which a rival counts as closing as
/// hard as it will. Small on purpose: two racing craft differ by a few units a
/// second, and a "obviously catching up" threshold reads zero in a real battle.
const CLOSING_FULL: f32 = 8.0;

/// How much of the social lean a rival gets for merely being close.
///
/// **Not zero**: a craft on another's tail at matched pace is when yielding
/// matters, and a term gated purely on closing would do nothing there.
const PRESENCE_SHARE: f32 = 0.5;

/// How far off-centre a rival must sit before its offset's *sign* means
/// anything. Ours, about a hull's width.
const ASTERN_DEADBAND: f32 = 2.0;

/// How much of the aim budget a fully committed **block** is worth. Yielding is
/// not scaled by it.
///
/// **A scale, not a clamp**: a clamp swallowed provocation (an aggressive
/// pilot already sits near the top, so provoked and calm came out identical).
///
/// Reported from play: opponents turned almost ninety degrees into the player
/// to block, then hit a wall. `defence` scaled by provocation reached about
/// 1.9, nearly twice the `-1..1` budget, so it saturated the aim clamp alone
/// and squeezed every other term out of the sum.
const SOCIAL_MAX: f32 = 0.45;

/// And how much a full yield is worth.
///
/// **More than a block, far less than the corridor.** Yielding cannot swerve
/// into anybody, but a craft that hands over the whole track looks like it has
/// given up; what is wanted is room to be passed in.
const YIELD_MAX: f32 = 0.55;

/// How close a rival behind has to get before **blocking** stops: you cover a
/// line early, and past this a move across is a swerve into somebody.
///
/// **Yielding is deliberately not gated on it.** The first version suppressed
/// the whole term, and since a packed grid is permanently inside fourteen
/// units, craft stopped getting out of each other's way and the field lost
/// about an eighth of its pace (119 against 95 at elite, measured).
const SOCIAL_MIN_GAP: f32 = 14.0;

/// The minimum yield every driver gives a rival it is **already alongside**,
/// whatever its personality says.
///
/// **Chosen, not measured. No confidence score**: the original has no social
/// term, and opponent behaviour is a design axis here.
///
/// Inside [`SOCIAL_MIN_GAP`] only the yielding half of
/// [`Driver::social`]'s `defence - courtesy` survives, so every driver whose
/// defence is at least its courtesy (including `Personality::from_seed(0)`)
/// contributed zero at contact: two touching craft had nothing steering them
/// apart. That is the residue `craft_sticking_ground_truth`'s header records
/// after the `alongside` fix.
///
/// Small on purpose: a floor, not a policy. Scaled by [`YIELD_MAX`], pressure
/// and the corner gate, so it fades out mid-corner.
const CONTACT_FLOOR: f32 = 0.25;

/// What one craft contact adds to [`Driver::contact_push`]: the original's
/// `0.2` per kind-`1` record (`Ai_PlanLane`, `0x08855224..0x088552b8`,
/// confidence 92). One per pair a tick, as the race counts them for the
/// original's own driver (`docs/gameplay/ai.md`, "The two rules").
const CONTACT_PUSH: f32 = 0.2;

/// The bound on [`Driver::contact_push`], the original's clamp `[-2, 2]`.
const CONTACT_PUSH_MAX: f32 = 2.0;

/// What is left of [`Driver::contact_push`] after a tick, the original's `0.95`.
const CONTACT_PUSH_DECAY: f32 = 0.95;

/// Where `index` is along `line`, as a fraction of its lap: the progress
/// [`ContactLane`]'s slots are counted in.
fn lap_fraction(line: &Line, index: usize) -> f32 {
    index as f32 / line.len() as f32
}

/// How close a craft ahead has to be before a driver lifts for it, in units
/// along the track. Shorter than [`AWARENESS_RANGE`].
const CAUTION_RANGE: f32 = 45.0;

/// The steering command, and the turn-rate error it was computed from.
///
/// **The error travels with the command because [`trail`] must be a function
/// of the signal the rate loop closed on.** Feeding it `command` would be a
/// second loop around the first, the shape this crate was rewritten to remove.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Steer {
    /// The steering input, `-1.0..=1.0`, positive to the right.
    command: f32,
    /// Wanted turn rate minus actual, in radians per second, positive to the
    /// right.
    rate_error: f32,
}

impl Steer {
    const STRAIGHT: Self = Self {
        command: 0.0,
        rate_error: 0.0,
    };
}

mod aim;
mod airbrake_turning;
pub use airbrake_turning::AirbrakeHull;
pub(crate) use airbrake_turning::fold as fold_airbrakes;
mod avoidance;
mod contact_lane;
pub use contact_lane::ContactLane;
mod lanes;
mod pack;
pub use pack::{PackBand, lead_over, pack_middle};
mod pace;
pub use lanes::Lanes;
mod pads;
pub use pace::hull_yaw_ceiling;
mod personality;
pub(crate) mod planned;
mod ram;
mod reflex;
mod roll;
mod tuning;
mod weapons;

#[cfg(test)]
mod tests;
