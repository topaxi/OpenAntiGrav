//! A speed plan: the fastest speed this craft can carry at each point of the
//! racing line, found by driving the line in our own physics.
//!
//! The driver's own target (`driver::pace::corner_target`) is a model, and every
//! gap between it and the physics is a wall the craft finds: a crest read as a
//! corner, an apex the chord averages away, a braking zone that starts late.
//! [`SpeedPlan::build`] instead drives the authored line with the race's own
//! steering controller and `oag_physics::step` and **learns** a ceiling per
//! sample: where the craft touches a wall or leaves its line, the ceilings over
//! the stretch that led there are lowered, a backward braking pass re-derives
//! where braking must start, and the run rewinds to a checkpoint before that
//! zone. What survives is a profile the craft has been *seen* to drive cleanly.
//!
//! Nothing is invented: line, collision and handling come off the disc, speeds
//! from our own physics. The search's own knobs below are all **chosen, not
//! measured**. **It is not the original's behaviour**, which schedules speed on
//! the player's position (`docs/gameplay/ai.md`, "Speed, in Pulse") and which
//! this project refuses to port; the plan uses nothing a player's craft lacks.
//!
//! # Determinism
//!
//! `f32` only, no `mul_add`, no hashed containers, no clock, no randomness: a
//! pure function of its inputs. The cross-platform gate is
//! `crates/ai/tests/determinism.rs`'s `the_speed_plan_matches_the_committed_reference`
//! (the plan learned on `probe::circuit` hashed against a committed constant on
//! all three CI platforms); `plan/tests.rs` only checks two builds in one
//! process agree.

use oag_physics::{CraftState, Environment, Handling, Raycaster, ShipControls, ShipState};

use std::collections::{BTreeMap, BTreeSet};

use crate::{Context, Driver, Line, Tuning};

mod adapt;
mod brake;
mod clearance;
mod clearing;
mod driven;
mod harden;
mod landing;
mod launch;
mod lower;

use clearing::Cleared;
use driven::{Driven, Reader};
use lower::Lowering;

/// How much faster, as a ratio `(numerator, denominator)` of verification-lap
/// ticks, the trough plan must be to replace the whole-window one: 49/50, a 2 %
/// win. Below it the measured gains were hair-thin and moved two ground truths
/// (`21_Track` RAPIER 1.3 %, HD `05_Track` VENOM 0.6 %). **Chosen, not
/// measured.**
const TROUGH_WIN: (u64, u64) = (49, 50);

/// What one learning pass may spend, and how it lowers.
#[derive(Debug, Clone, Copy)]
struct Pass {
    /// The build's step budget.
    budget: u64,
    /// [`Run::stuck_limit`] for this pass's runs.
    stuck: u32,
    lowering: Lowering,
    /// The share of the plan the craft drives, one but in [`Self::harden`].
    margin: f32,
}
pub mod probe;
#[cfg(test)]
mod tests;

pub use brake::Decel;

/// The corridor latch of the rescue for a road under the line, one tick on:
/// whether a craft has left its corridor. It is read off the road only: a
/// grounded tick not under the line sets it to `outside` (which already carries
/// the margin, [`crate::line::WIDE_MARGIN`]); a tick in the air or under the line
/// (`held`) holds it. The race's rescue (`oag_raceplay`'s `beneath_too_long`) calls this
/// too, so the two cannot differ.
#[must_use]
pub fn latch_wide(wide: bool, outside: bool, held: bool) -> bool {
    if held { wide } else { outside }
}

/// Where the plan is driven: the line, what is under it, and how the world
/// reads to the physics.
#[allow(missing_debug_implementations)]
pub struct Course<'a, R: Raycaster + ?Sized> {
    pub line: &'a Line,
    /// The track sample under each line point, **index-parallel to `line`**, or
    /// empty for a course with no magstrips to hold.
    ///
    /// The caller maps it: on a real circuit the line is a permutation of the
    /// spline (`ai_order`), and the spline's own order would put every craft on
    /// the wrong track piece.
    pub samples: &'a [Option<oag_physics::TrackSample>],
    pub raycaster: &'a R,
    /// Everything else the force law reads: class gravity, damage rules. The
    /// track samples in it are overwritten per tick.
    pub env: Environment,
    /// The fixed timestep. ADR-0007.
    pub dt: f32,
    /// How far from its own line point a craft may get before the plan treats
    /// it as having left the circuit. The race passes its own rescue distance.
    pub off_line: f32,
    /// A fresh craft placed on the line at an index, as the race's own rescue
    /// places one. See [`SpeedPlan::learn`] for when the search uses it.
    pub respawn: &'a dyn Fn(usize) -> ShipState,
    /// Whether the craft touched a reset volume this tick, given its state, the
    /// environment and where it started the tick (the race passes
    /// `oag_physics::reset::contact`).
    pub reset: &'a dyn Fn(&ShipState, &Environment, oag_core::math::Vec3) -> bool,
    /// Seconds without a hover contact after which the race rescues a craft.
    pub max_airborne: f32,
    /// How far under its line point, on the ground on a supported sample, a
    /// craft that left its corridor counts as on another road, and for how
    /// many ticks in a row before that is a failure ([`Failure::Beneath`]);
    /// an infinite distance for a course with no such rule. The race passes
    /// its own rescue's two.
    pub beneath: f32,
    pub beneath_ticks: u32,
    /// The push direction of the speed pad the craft is inside, given where it
    /// started the previous tick and this one: the race's own pad test, so the
    /// plan is learned with the boosts the race gives.
    pub pad: &'a dyn Fn(
        Option<oag_core::math::Vec3>,
        oag_core::math::Vec3,
    ) -> Option<oag_core::math::Vec3>,
    /// Whether every run from the grid is driven in full, with nothing read
    /// back from the run before it (`driven`). False in a race; a test sets it
    /// to compare the plans the two ways learn.
    pub drive_again: bool,
}

/// The craft the plan is for, and where it starts.
#[derive(Debug, Clone, Copy)]
pub struct Craft {
    /// Its handling, off the disc.
    pub handling: Handling,
    pub start: ShipState,
    pub start_index: u32,
}

/// The fastest speed to carry at each line sample, braking zones included.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SpeedPlan {
    /// What the search learned the craft can carry *at* each sample.
    ceiling: Vec<f32>,
    /// `ceiling` with the braking zones added: the speed at each sample from
    /// which every ceiling ahead can still be met. What a driver follows.
    target: Vec<f32>,
    /// Samples the backward pass may not brake through, because a takeoff
    /// ahead needs its run-up. See [`SpeedPlan::build`].
    hold: Vec<bool>,
    /// Distance along the line from each sample to the next.
    spacing: Vec<f32>,
    /// The forward speed the last verification run did at each sample on its
    /// flying lap, or infinity where it never stood: what `Tuning::pace_share`
    /// is a share of.
    pace: Vec<f32>,
    /// Samples where the last verification run passed a wall closer than
    /// [`clearance::MARGIN`] without touching it: where the plan is clean only on
    /// its own line. See [`Self::tight_within`].
    tight: Vec<bool>,
    /// The braking the backward pass was built with.
    decel: Decel,
    /// The yaw ceiling ([`crate::hull_yaw_ceiling`]) of the hull the plan was
    /// learned on, `None` for [`Self::unlimited`]. A slower-turning hull that
    /// follows the plan anyway follows it at the ratio of the two: see
    /// [`Self::share_for`].
    yaw: Option<f32>,
    /// A further share of its speeds this plan is followed at, below the yaw
    /// ratio: one, except on a copy a race made for a hull the plan was only
    /// verified on at less ([`Self::at_share`]).
    share: f32,
    /// Per sample, the forward speed below which a craft cannot land beyond the gap
    /// ahead, or empty: see [`Self::clearing`].
    clearing: Vec<f32>,
}

/// What a build did, for a loader report and for the tests.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Report {
    /// Physics steps the whole build took, calibration and every rewind
    /// included. Multiply by the per-step cost for a build time.
    pub steps: u64,
    pub passes: u32,
    /// Ceilings lowered, summed over every pass.
    pub lowerings: u32,
    /// Line samples where the search gave up: the craft still failed there
    /// after [`MAX_TRIES`] lowerings. Each is a corner the plan cannot promise.
    pub unresolved: Vec<(u32, Failure)>,
    /// Times the search put the craft back on the line past a spot no speed
    /// could get it through - see [`SpeedPlan::learn`]'s doc.
    pub respawns: u32,
    /// Failure ticks on the final, non-learning verification lap pair.
    pub verify_failures: u32,
    pub verify_contacts: u32,
    /// Times the verification run was put back on the line, either lap.
    pub verify_respawns: u32,
    /// Line index of each rescue on the verification's first (standing) lap,
    /// in order. A subset of `verify_respawns`; flying-lap rescues are not
    /// listed, they are failures.
    pub verify_standing_rescues: Vec<u32>,
    /// Ticks the verification run's second lap took, when it completed one
    /// without being put back.
    pub verify_lap_ticks: Option<u32>,
}

/// Seconds in the air past which a wall contact is a fall, not a hop.
/// **Chosen, not measured**: `06_Track`'s gap at samples 1196-1200 falls over a
/// second, a crest hop lands inside a quarter.
const FELL_SECONDS: f32 = 0.5;

/// How far past a spot no speed gets through the search puts the craft back
/// down, in samples. **Chosen, not measured.**
const RESPAWN_SKIP: usize = 32;

/// How far back, in ticks of travel, a failure's lowering reaches. About the
/// length of a corner entry. **Chosen, not measured.**
const LOOKBACK_TICKS: usize = 45;

/// How many lowerings one place on the line gets before the search accepts it
/// as unresolved and drives on. **Chosen, not measured.**
pub const MAX_TRIES: u32 = 14;

/// How wide "one place" is, in samples, for counting tries. **Chosen, not
/// measured.**
const SITE: u32 = 24;

/// Ticks between checkpoints. **Chosen, not measured.**
const CHECK_EVERY: u32 = 15;

/// Learning passes before the build stops whatever the verification says.
/// **Chosen, not measured.**
const MAX_PASSES: u32 = 4;

/// How far ahead, in ticks of travel, the follower reads the plan, for the
/// airbrakes' ramp. **Chosen, not measured.**
pub const LEAD_TICKS: f32 = 6.0;

/// How hard the follower brakes per unit of fractional overspeed. **Chosen,
/// not measured.**
const BRAKE_GAIN: f32 = 25.0;

/// Ticks a craft may sit below [`STALL_SPEED`] before the plan calls it
/// stalled. **Chosen, not measured.**
const STALL_TICKS: u32 = 120;

/// Forward speed under which a craft counts as stopped. **Chosen.**
const STALL_SPEED: f32 = 4.0;

/// Ticks a craft may go without reaching a new furthest point on the line before
/// the plan calls it stalled whatever its velocity reads ([`Run::best`]). Ten
/// seconds: a hull wedged on `01_Track` at RAPIER with every law off frees
/// itself inside that. **Chosen, not measured.**
const STUCK_TICKS: u32 = 600;

/// A [`Run::stuck_limit`] that never fires.
const NEVER_STUCK: u32 = u32::MAX;

/// Ticks from the grid before a stall can be called, for the standing start.
const STALL_GRACE: u32 = 240;

/// A target past this is no target (no class reaches it, pad boost included),
/// so the backward pass does not carry a braking zone round the ring.
/// **Chosen, not measured.**
const UNLIMITED: f32 = 1_000.0;

/// A hard budget on a build, in physics steps, so a course nothing converges
/// on still returns. **Chosen, not measured**: about thirty laps.
const STEP_BUDGET: u64 = 120_000;

impl SpeedPlan {
    /// A plan that never asks for less than full throttle.
    #[must_use]
    pub fn unlimited(line: &Line) -> Self {
        let n = line.len();
        Self {
            ceiling: vec![f32::INFINITY; n],
            target: vec![f32::INFINITY; n],
            hold: vec![false; n],
            spacing: spacing_of(line),
            pace: vec![f32::INFINITY; n],
            tight: vec![false; n],
            decel: Decel::FALLBACK,
            yaw: None,
            share: 1.0,
            clearing: Vec::new(),
        }
    }

    /// Whether every per-sample table is as long as the plan, which each reader indexes by.
    /// True of every plan built here; asked of one read from outside.
    #[must_use]
    pub fn is_consistent(&self) -> bool {
        let n = self.target.len();
        n > 0
            && [
                self.ceiling.len(),
                self.hold.len(),
                self.spacing.len(),
                self.pace.len(),
                self.tight.len(),
            ]
            .iter()
            .all(|&len| len == n)
            && (self.clearing.is_empty() || self.clearing.len() == n)
    }

    /// Samples in the plan; the same as the line's.
    #[must_use]
    pub fn len(&self) -> usize {
        self.target.len()
    }

    /// Whether the plan is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.target.is_empty()
    }

    /// The speed to be doing at `index`, braking zones included.
    #[must_use]
    pub fn target(&self, index: usize) -> f32 {
        if self.target.is_empty() {
            return f32::INFINITY;
        }
        self.target[index % self.target.len()]
    }

    /// The learned ceiling at `index`, before braking zones.
    #[must_use]
    pub fn ceiling(&self, index: usize) -> f32 {
        if self.ceiling.is_empty() {
            return f32::INFINITY;
        }
        self.ceiling[index % self.ceiling.len()]
    }

    /// Whether `index` is a takeoff's run-up, which nothing brakes through.
    #[must_use]
    pub fn holds(&self, index: usize) -> bool {
        !self.hold.is_empty() && self.hold[index % self.hold.len()]
    }

    /// The forward speed the plan's own verification lap did at `index`, or
    /// infinity where it has none.
    #[must_use]
    pub fn pace(&self, index: usize) -> f32 {
        if self.pace.is_empty() {
            return f32::INFINITY;
        }
        self.pace[index % self.pace.len()]
    }

    /// Whether a sample the plan passed a wall within [`clearance::MARGIN`] of
    /// lies within `distance` along the line ahead of `index`.
    #[must_use]
    pub fn tight_within(&self, index: usize, distance: f32) -> bool {
        let n = self.tight.len();
        if n == 0 {
            return false;
        }
        let mut at = index % n;
        let mut travelled = 0.0;
        for _ in 0..n {
            if self.tight[at] {
                return true;
            }
            if travelled >= distance {
                break;
            }
            travelled += self.spacing[at];
            at = (at + 1) % n;
        }
        false
    }

    /// This plan with sample `index` marked tight, for a test of what a driver
    /// does near one.
    #[cfg(test)]
    pub(crate) fn with_tight(mut self, index: usize) -> Self {
        self.tight[index] = true;
        self
    }

    /// This plan with sample `index`'s target set to `target`, for a test of
    /// what a driver asks of a braking zone ahead.
    #[cfg(test)]
    pub(crate) fn with_target(mut self, index: usize, target: f32) -> Self {
        self.target[index] = target;
        self
    }

    /// How many samples [`Self::tight_within`] can find, for a loader report.
    #[must_use]
    pub fn tight_samples(&self) -> usize {
        self.tight.iter().filter(|&&tight| tight).count()
    }

    /// The braking the plan was built with.
    #[must_use]
    pub fn decel(&self) -> &Decel {
        &self.decel
    }

    /// The yaw ceiling of the hull the plan was learned on, if any.
    #[must_use]
    pub fn learned_yaw(&self) -> Option<f32> {
        self.yaw
    }

    /// The share of this plan's speeds a hull with yaw ceiling `yaw` follows
    /// it at: one for the hull it was learned on or any that turns as well,
    /// the ratio of the two ceilings for one that turns slower. Applies only
    /// where a craft follows a plan learned on another hull, which
    /// [`Self::adapt`] did not make its own. **Chosen, not measured.**
    ///
    /// Times [`Self::at_share`]'s share, one on every plan a search built.
    #[must_use]
    pub fn share_for(&self, yaw: Option<f32>) -> f32 {
        let ratio = match (self.yaw, yaw) {
            (Some(learned), Some(own)) if learned > 0.0 && own < learned => own / learned,
            _ => 1.0,
        };
        ratio * self.share
    }

    /// This plan, followed at a further `share` of what [`Self::share_for`]
    /// gives: for a hull whose verification at the yaw ratio alone failed
    /// ([`Self::verify_at`]). **Chosen, not measured.**
    #[must_use]
    pub fn at_share(&self, share: f32) -> Self {
        Self {
            share: self.share * share,
            ..self.clone()
        }
    }

    /// The lowest target over the stretch a craft at `speed` covers in
    /// `lead_ticks` ticks from `index`: what a follower compares its speed to,
    /// since the airbrakes ramp in and reading only the sample under the craft
    /// starts every brake late.
    #[must_use]
    pub fn target_ahead(&self, index: usize, speed: f32, lead_ticks: f32, dt: f32) -> f32 {
        let n = self.target.len();
        if n == 0 {
            return f32::INFINITY;
        }
        let reach = speed.max(0.0) * lead_ticks * dt;
        let mut best = self.target[index % n];
        let mut travelled = 0.0;
        let mut at = index % n;
        for _ in 0..n {
            if travelled >= reach {
                break;
            }
            travelled += self.spacing[at];
            at = (at + 1) % n;
            best = best.min(self.target[at]);
        }
        best
    }

    /// Rebuilds [`Self::target`] from the ceilings: the backward braking pass.
    ///
    /// How fast could the craft be one sample earlier and still brake to this
    /// target? `v0^2 = v1^2 + 2 a ds`, `a` the measured deceleration at `v1`.
    /// Twice round the ring so a corner past the start line brakes the samples
    /// before it. A [`Self::holds`] sample keeps its own ceiling.
    fn derive_targets(&mut self) {
        let n = self.ceiling.len();
        self.target.clone_from(&self.ceiling);
        if n < 2 {
            return;
        }
        for _ in 0..2 {
            for k in (0..n).rev() {
                let next = self.target[(k + 1) % n];
                if self.hold[k] || !next.is_finite() {
                    continue;
                }
                let a = self.decel.at(next);
                let reach = (next * next + 2.0 * a * self.spacing[k]).sqrt();
                if reach < self.target[k] && reach < UNLIMITED {
                    self.target[k] = reach;
                }
            }
        }
    }
}

/// Throttle and symmetric brake for a craft at `speed` that wants `target`:
/// full throttle under it, over it the airbrakes come in in proportion to the
/// overspeed. **Ours, chosen, not measured.**
#[must_use]
pub fn longitudinal(speed: f32, target: f32) -> (f32, f32) {
    if speed <= target {
        return (1.0, 0.0);
    }
    let over = speed / target - 1.0;
    (0.0, (over * BRAKE_GAIN).min(1.0))
}

/// Folds a symmetric brake and a signed differential into the two airbrakes.
/// `differential` is `right - left`, `Driver::drive`'s convention; the
/// difference between the sides survives the brake whole.
#[must_use]
pub fn airbrakes(brake: f32, differential: f32) -> (f32, f32) {
    let width = differential.abs().min(1.0);
    let low = brake.clamp(0.0, 1.0 - width);
    let high = low + width;
    if differential >= 0.0 {
        (low, high)
    } else {
        (high, low)
    }
}

fn spacing_of(line: &Line) -> Vec<f32> {
    let n = line.len();
    (0..n)
        .map(|i| line.point(i).distance(line.point((i + 1) % n)))
        .collect()
}

/// Forward speed, the quantity the driver and the plan both speak.
fn forward_speed(state: &ShipState) -> f32 {
    state
        .body
        .linear_velocity
        .dot(state.body.forward())
        .max(0.0)
}

/// One craft being driven along the course: the state a checkpoint copies.
#[derive(Debug, Clone, Copy)]
struct Run {
    state: ShipState,
    driver: Driver,
    /// Samples travelled since the grid, signed.
    progress: i64,
    /// Ticks since the grid.
    tick: u32,
    /// Consecutive ticks under [`STALL_SPEED`].
    slow: u32,
    /// The furthest [`Self::progress`] reached: a craft that stops gaining it is
    /// stalled whatever its velocity reads. Chosen, not measured: a hull wedged
    /// into the floor after a landing kept a forward velocity of 165 while its
    /// line index stood still for a whole verification (`01_Track` PHANTOM,
    /// Triakis, world-axis inertia), so no failure fired and `adapt` never learned.
    best: i64,
    /// The tick [`Self::best`] was reached on.
    best_tick: u32,
    /// Ticks without a new [`Self::best`] after which the run is stalled:
    /// [`STUCK_TICKS`] in [`SpeedPlan::adapt`], [`NEVER_STUCK`] elsewhere, where a
    /// wedged hull that frees itself was already part of every committed plan.
    stuck_limit: u32,
    /// Where the craft started the previous tick, for the pad sweep; `None`
    /// on the grid and after a rescue, as the race's own is.
    last_position: Option<oag_core::math::Vec3>,
    /// Consecutive ticks on the ground beneath the line
    /// ([`Course::beneath_the_line`]) after leaving its corridor.
    beneath: u32,
    /// Whether the craft was outside the line's corridor when it was last on
    /// the ground and not beneath the line, or at any tick in the air since.
    wide: bool,
}

/// Why a tick counted as a failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// In contact with a wall: what the clean-lap board counts.
    Wall,
    /// Further from its line point than [`Course::off_line`].
    OffLine,
    /// No longer racing: the pool ran out.
    Wrecked,
    /// Stopped for longer than [`STALL_TICKS`].
    Stalled,
    /// Something the race rescues a craft for that is not a wall: a reset
    /// volume touched, or longer in the air than [`Course::max_airborne`].
    Rescued,
    /// On the ground further under its line point than [`Course::beneath`]
    /// for [`Course::beneath_ticks`], having left the line's corridor to get
    /// there: it ran wide onto another road, which the race rescues a craft
    /// from. A craft under its line inside its corridor all along is where
    /// the line's road is, as far as a speed can tell (2048 `arena`'s line
    /// runs over a deck the field drives 21 units under, for 230 samples). **Chosen, not measured**
    /// (`docs/gameplay/ai.md`, "A road under the line is a failure").
    Beneath,
}

/// What one tick did.
struct Tick {
    failure: Option<Failure>,
    contact: bool,
    /// Whether the craft ended the tick on the ground beneath the line, having
    /// left its corridor ([`Run::beneath`]).
    beneath: bool,
    /// The steering the driver asked for, for [`probe`].
    steer: f32,
}

impl<R: Raycaster + ?Sized> Course<'_, R> {
    fn env_at(&self, index: usize) -> Environment {
        let n = self.samples.len();
        if n == 0 {
            return self.env;
        }
        Environment {
            track_sample: self.samples[index % n],
            track_sample_next: self.samples[(index + 1) % n].or(self.samples[index % n]),
            ..self.env
        }
    }

    /// Steps `run` one tick: the driver steers, `longitudinal` decides
    /// throttle and brake, the physics moves it.
    fn tick(
        &self,
        run: &mut Run,
        craft: &Craft,
        tuning: &Tuning,
        ceiling: f32,
        speed_of: impl Fn(&Run, &ShipControls) -> (f32, f32),
    ) -> Tick {
        let ctx = Context {
            yaw_ceiling: Some(ceiling),
            airbrakes: crate::AirbrakeHull::of(&craft.handling, &run.state.body),
            air_trim: crate::air_trim(&craft.handling, run.state.air_pitch_bias),
            pack_lead: None,
            ..Context::new(self.line, tuning)
        };
        let before = run.driver.index;
        let mut controls = run.driver.drive(&run.state, &ctx);
        let (thrust, brake) = speed_of(run, &controls);
        let differential = controls.airbrake_right - controls.airbrake_left;
        let (left, right) =
            crate::driver::fold_airbrakes(ctx.airbrakes, brake, differential, tuning);
        controls.thrust = thrust;
        controls.airbrake_left = left;
        controls.airbrake_right = right;

        let index = run.driver.index as usize;
        let position_before = run.state.body.position;
        let env = Environment {
            pad_hit: (self.pad)(run.last_position, position_before),
            ..self.env_at(index)
        };
        run.last_position = Some(position_before);
        let evaluated = oag_physics::step(
            &mut run.state,
            &controls,
            &craft.handling,
            &env,
            self.raycaster,
            self.dt,
        );
        run.tick += 1;
        run.progress += ring_delta(before, run.driver.index, self.line.len());

        let speed = forward_speed(&run.state);
        run.slow = if speed < STALL_SPEED { run.slow + 1 } else { 0 };
        if run.progress > run.best {
            run.best = run.progress;
            run.best_tick = run.tick;
        }
        let contact = evaluated.wall.contacts > evaluated.wall.floor_contacts;
        let under = self.beneath_the_line(&run.state, index);
        if self.beneath.is_finite() {
            let outside = self
                .line
                .outside_the_corridor(index, run.state.body.position);
            run.wide = latch_wide(run.wide, outside, under || run.state.time_airborne > 0.0);
        }
        let beneath = under && run.wide;
        run.beneath = if beneath { run.beneath + 1 } else { 0 };
        let away = run.state.body.position.distance(self.line.point(index));
        let failure = if run.state.craft_state != CraftState::Racing {
            Some(Failure::Wrecked)
        } else if contact {
            Some(Failure::Wall)
        } else if away > self.off_line || !run.state.body.position.is_finite() {
            Some(Failure::OffLine)
        } else if run.state.time_airborne > self.max_airborne
            || (self.reset)(&run.state, &env, position_before)
        {
            // The race's own two rescues: a reset volume, and four seconds
            // without a hover contact. A plan counting only walls drove
            // `01_Track` at PHANTOM clean in isolation and was rescued four
            // times in the race, in the air off a crest.
            Some(Failure::Rescued)
        } else if beneath && run.beneath >= self.beneath_ticks {
            Some(Failure::Beneath)
        } else if run.tick > STALL_GRACE
            && (run.slow > STALL_TICKS || run.tick - run.best_tick > run.stuck_limit)
        {
            Some(Failure::Stalled)
        } else {
            None
        };
        Tick {
            failure,
            contact,
            beneath,
            steer: controls.steer_x,
        }
    }
}

impl<R: Raycaster + ?Sized> Course<'_, R> {
    /// Whether a craft whose driver stands on line sample `index` is on the
    /// ground more than [`Self::beneath`] under that line point, along the
    /// sample's own up: the race's test for a road under the circuit. Never
    /// in the air, and never where the line has no road under it (it arcs
    /// over a gap there, and a craft that comes down early is under it on the
    /// road it was always going to land on).
    fn beneath_the_line(&self, state: &ShipState, index: usize) -> bool {
        if state.time_airborne > 0.0 || self.line.is_unsupported(index) || self.samples.is_empty() {
            return false;
        }
        let Some(sample) = self.samples[index % self.samples.len()] else {
            return false;
        };
        (self.line.point(index) - state.body.position).dot(sample.normal()) > self.beneath
    }
}

/// Signed samples from `from` to `to` round a ring of `n`, the short way.
fn ring_delta(from: u32, to: u32, n: usize) -> i64 {
    if n == 0 {
        return 0;
    }
    let n = n as i64;
    let mut d = (i64::from(to) - i64::from(from)).rem_euclid(n);
    if d > n / 2 {
        d -= n;
    }
    d
}

impl SpeedPlan {
    /// Drives `course` with `craft` until it has a plan the craft laps cleanly
    /// on, or the search runs out of tries.
    ///
    /// `tuning` steers; pass the top level's and handicap the plan at the
    /// driver, so one plan serves every difficulty. Where only the trough
    /// search verifies (`06_Track` RAPIER), its plan is taken once `harden`
    /// also verifies it at a top level's share (`docs/gameplay/ai.md`, "Where
    /// only the trough plan verifies"); [`Self::build_within`] never does.
    #[must_use]
    pub fn build<R: Raycaster + ?Sized>(
        course: &Course<'_, R>,
        craft: &Craft,
        tuning: &Tuning,
    ) -> (Self, Report) {
        Self::choose(course, craft, tuning, STEP_BUDGET, true).cleared(course, craft, tuning)
    }

    /// [`Self::build`] with its own step budget, for a caller that would
    /// rather give up early - a fork's route that cannot be lapped.
    ///
    /// **Two searches** ([`Lowering`]): the whole-window search as it always
    /// was, and the trough search, which clears the floors the first leaves in
    /// hairpins. The trough plan is kept only where both verify clean and it
    /// laps its verification [`TROUGH_WIN`] faster; anywhere else the race
    /// gets exactly the plan it got before. The whole-window search alone
    /// verifies `07_Track` VENOM and HD `04_Track` PHANTOM. The trough search
    /// runs only after a clean whole-window one, and the report counts both
    /// searches' steps. Chosen, not measured off the original.
    #[must_use]
    pub fn build_within<R: Raycaster + ?Sized>(
        course: &Course<'_, R>,
        craft: &Craft,
        tuning: &Tuning,
        budget: u64,
    ) -> (Self, Report) {
        Self::choose(course, craft, tuning, budget, false).cleared(course, craft, tuning)
    }

    /// One search with one way of lowering: calibration, learning passes and
    /// their verification.
    ///
    /// `braking` is the calibration, measured here if no search of this craft
    /// on this course has yet. `known` is the last run from the grid, in and
    /// out ([`Driven`]).
    fn search<R: Raycaster + ?Sized>(
        course: &Course<'_, R>,
        craft: &Craft,
        tuning: &Tuning,
        budget: u64,
        lowering: Lowering,
        braking: &mut Option<brake::Calibration>,
        known: &mut Driven,
    ) -> (Self, Report) {
        let mut plan = Self::unlimited(course.line);
        let mut report = Report::default();
        if plan.len() < 3 {
            return (plan, report);
        }
        let yaw = crate::hull_yaw_ceiling(&craft.handling, &craft.start.body);
        if course.drive_again {
            *braking = None;
        }
        let braking =
            braking.get_or_insert_with(|| brake::Calibration::measure(course, craft, tuning, yaw));
        // The run-up is the longest stretch a first pass, on a plan with no
        // ceilings yet, can read back.
        known.clone_from(&braking.run_up);
        report.steps += braking.steps;
        plan.decel = braking.decel;
        plan.yaw = Some(yaw);
        plan.derive_targets();

        for _ in 0..MAX_PASSES {
            report.passes += 1;
            plan.learn(
                course,
                craft,
                tuning,
                yaw,
                &mut report,
                Pass {
                    budget,
                    stuck: NEVER_STUCK,
                    lowering,
                    margin: 1.0,
                },
                known,
            );
            let verify = plan.verify(course, craft, tuning, yaw, &mut report, 1.0, known);
            if verify == 0 || report.steps >= budget {
                break;
            }
        }
        (plan, report)
    }

    fn start_run(craft: &Craft) -> Run {
        Run {
            state: craft.start,
            driver: Driver {
                index: craft.start_index,
                ..Driver::default()
            },
            progress: 0,
            tick: 0,
            slow: 0,
            best: 0,
            best_tick: 0,
            stuck_limit: NEVER_STUCK,
            last_position: None,
            beneath: 0,
            wide: false,
        }
    }

    /// Two laps from the grid that follow the plan and change nothing; returns
    /// the failure ticks and fills the verification fields of `report`.
    ///
    /// `known` is the last run from the grid: what of it this run would repeat
    /// is read back, not driven, and it leaves as this run's record.
    #[allow(clippy::too_many_arguments)]
    fn verify<R: Raycaster + ?Sized>(
        &mut self,
        course: &Course<'_, R>,
        craft: &Craft,
        tuning: &Tuning,
        yaw: f32,
        report: &mut Report,
        margin: f32,
        known: &mut Driven,
    ) -> u32 {
        self.verify_stuck(
            course,
            craft,
            tuning,
            yaw,
            report,
            margin,
            NEVER_STUCK,
            known,
        )
    }

    /// [`Self::verify`] with its runs stalled after `stuck` ticks without progress.
    #[allow(clippy::too_many_arguments)]
    fn verify_stuck<R: Raycaster + ?Sized>(
        &mut self,
        course: &Course<'_, R>,
        craft: &Craft,
        tuning: &Tuning,
        yaw: f32,
        report: &mut Report,
        margin: f32,
        stuck: u32,
        known: &mut Driven,
    ) -> u32 {
        let n = self.len() as i64;
        report.verify_lap_ticks = None;
        report.verify_respawns = 0;
        report.verify_standing_rescues.clear();
        let mut seen = Verified {
            failures: 0,
            contacts: 0,
            lap_mark: None,
            pace: vec![f32::INFINITY; self.len()],
            tight: vec![false; self.len()],
            respawned_on_flying_lap: false,
            climb: launch::Climb::default(),
        };
        let limit = (4 * n as u64).max(4_000) as u32 * 2;
        let kept = known.keep_for(
            self,
            course,
            margin,
            stuck,
            u64::from(limit),
            Reader::Verify,
        );
        let mut run = if let Some(run) = kept {
            for (k, lived) in known.ticks.iter().enumerate() {
                seen.count(lived, k as u32 + 1, course, craft, report);
            }
            run
        } else {
            let mut run = Self::start_run(craft);
            run.stuck_limit = stuck;
            known.begin(run);
            run
        };
        while run.progress < 2 * n && run.tick < limit {
            let (_, lived) = course.lived(&mut run, craft, tuning, yaw, |run| {
                self.follow(run, course.dt, margin)
            });
            known.push(lived, &run);
            if !seen.count(&lived, run.tick, course, craft, report) {
                continue;
            }
            // Put back past the spot, as the race's rescue would: on the
            // standing lap the underpowered case `learn` accepts, on the flying
            // lap a failure of the plan.
            let to = (run.driver.index as usize + RESPAWN_SKIP) % n as usize;
            run = Run {
                state: (course.respawn)(to),
                driver: Driver {
                    index: to as u32,
                    ..Driver::default()
                },
                progress: run.progress + RESPAWN_SKIP as i64,
                tick: run.tick,
                slow: 0,
                best: run.progress + RESPAWN_SKIP as i64,
                best_tick: run.tick,
                stuck_limit: run.stuck_limit,
                last_position: None,
                beneath: 0,
                wide: false,
            };
            known.respawn(run);
        }
        if run.progress >= 2 * n && !seen.respawned_on_flying_lap {
            report.verify_lap_ticks = seen.lap_mark.map(|mark| run.tick - mark);
        }
        self.pace = seen.pace;
        self.tight = seen.tight;
        report.verify_failures = seen.failures;
        report.verify_contacts = seen.contacts;
        seen.failures
    }

    fn follow(&self, run: &Run, dt: f32, margin: f32) -> (f32, f32) {
        self.follow_at(
            run.driver.index,
            forward_speed(&run.state),
            run.state.time_airborne > 0.0,
            dt,
            margin,
        )
    }

    /// The throttle and brake for a craft whose driver stands on line sample
    /// `index` at forward speed `speed`, following `margin` of the plan.
    fn follow_at(
        &self,
        index: u32,
        speed: f32,
        airborne: bool,
        dt: f32,
        margin: f32,
    ) -> (f32, f32) {
        if airborne {
            // No grip to brake against in the air; the same rule the driver
            // keeps. See `Driver::drive`.
            return (1.0, 0.0);
        }
        let target = self.target_ahead(index as usize, speed, LEAD_TICKS, dt) * margin;
        longitudinal(speed, target)
    }

    /// One learning pass: drive two laps from the grid, lowering ceilings and
    /// rewinding wherever the craft fails. By what led to a failure:
    ///
    /// - **Off a jump, after braking for it**: the run-up is marked
    ///   [`Self::holds`] and its ceilings lifted; a craft falling short needs
    ///   more speed at the lip.
    /// - **Off a jump, or stopped, at full throttle**: no plan fixes it (the
    ///   standing start's first lap up `05_Track`'s crest). The craft is put
    ///   back past the spot as the race's rescue would, and the spot recorded.
    /// - **Anything else**: ceilings over the stretch are lowered to [`LOWER`]
    ///   of what the craft did, braking zones re-derived, and the run rewinds
    ///   to before the earliest one that moved.
    #[allow(clippy::too_many_arguments)]
    fn learn<R: Raycaster + ?Sized>(
        &mut self,
        course: &Course<'_, R>,
        craft: &Craft,
        tuning: &Tuning,
        yaw: f32,
        report: &mut Report,
        pass: Pass,
        known: &mut Driven,
    ) {
        let Pass {
            budget,
            stuck,
            lowering,
            margin,
        } = pass;
        let n = self.len();
        let goal = 2 * n as i64;
        // What each recent tick did, so a failure knows what led to it.
        let mut recent: Vec<Trace> = Vec::new();
        // The stretch the last run from the grid already drove as this pass
        // would, up to its first failure, is read back: its marks are this
        // pass's checkpoints and its ticks the trace, at the steps it cost.
        let kept = known.keep_for(
            self,
            course,
            margin,
            stuck,
            budget.saturating_sub(report.steps),
            Reader::Learn,
        );
        let mut climb = launch::Climb::default();
        let mut run = if let Some(run) = kept {
            for (k, lived) in known.ticks.iter().enumerate() {
                report.steps += 1;
                let trace = Trace::of(lived, k as u32 + 1);
                climb.see(&trace);
                push_trace(&mut recent, trace);
            }
            run
        } else {
            let mut run = Self::start_run(craft);
            run.stuck_limit = stuck;
            known.begin(run);
            run
        };
        let mut tries: BTreeMap<u32, u32> = BTreeMap::new();
        // Past this much progress, wall contact is forgiven: a site the search
        // gave up on is driven through rather than retried forever.
        let mut forgive_until = i64::MIN;

        while run.progress < goal && report.steps < budget {
            // Read inside the tick, after the driver has located itself, exactly
            // as `verify` does - and kept, so the trace knows what was asked.
            let (tick, lived) = course.lived(&mut run, craft, tuning, yaw, |run| {
                self.follow(run, course.dt, margin)
            });
            report.steps += 1;
            let trace = Trace::of(&lived, run.tick);
            climb.see(&trace);
            push_trace(&mut recent, trace);
            known.push(lived, &run);
            let Some(failure) = tick.failure else {
                continue;
            };
            let climbing = climb.on(run.progress < n as i64);
            if failure == Failure::Wall
                && (run.progress <= forgive_until || launch::on_the_launch(run.progress, climbing))
            {
                continue;
            }
            let site = run.driver.index / SITE;
            let count = tries.entry(site).or_insert(0);
            *count += 1;
            let exhausted = *count > MAX_TRIES;
            let cause = Cause::of(
                failure,
                run.state.time_airborne,
                &recent,
                course.line,
                &self.hold,
            );
            if exhausted && failure == Failure::Wall {
                note_unresolved(report, run.driver.index, failure);
                forgive_until = run.progress + i64::from(SITE) * 2;
                continue;
            }
            if exhausted || cause == Cause::Underpowered {
                if run.progress >= n as i64 || exhausted {
                    note_unresolved(report, run.driver.index, failure);
                }
                report.respawns += 1;
                *count = 0;
                let to = (run.driver.index as usize + RESPAWN_SKIP) % n;
                run = Run {
                    state: (course.respawn)(to),
                    driver: Driver {
                        index: to as u32,
                        ..Driver::default()
                    },
                    progress: run.progress + RESPAWN_SKIP as i64,
                    tick: run.tick,
                    slow: 0,
                    best: run.progress + RESPAWN_SKIP as i64,
                    best_tick: run.tick,
                    stuck_limit: run.stuck_limit,
                    last_position: None,
                    beneath: 0,
                    wide: false,
                };
                recent.clear();
                climb.rescued();
                known.respawn(run);
                continue;
            }

            let old = self.target.clone();
            report.lowerings += match cause {
                Cause::ShortOfTheLip(takeoff) => self.hold_run_up(&recent[..takeoff]),
                Cause::LandedLong(takeoff) => self.slow_held_run_up(&recent[..takeoff]),
                Cause::LeftTheRoad(takeoff) => self.lower(
                    &recent[..takeoff],
                    tries.get(&site).copied().unwrap_or(1),
                    lowering,
                ),
                _ => self.lower(&recent, tries.get(&site).copied().unwrap_or(1), lowering),
            };
            self.derive_targets();

            // Rewind to before the earliest sample whose target moved, so the
            // craft meets the new braking zone from its start.
            let back = earliest_change(&old, &self.target, run.driver.index as usize);
            let resume = run.progress - back as i64 - 8;
            run = known.rewind(resume);
            // The trace rewinds too, so the next failure still sees the run-up
            // that led to it, not only the ticks spent already too fast since
            // the checkpoint.
            recent.retain(|trace| trace.tick <= run.tick);
            climb.rewind(run.tick);
        }
    }

    /// Marks the run-up to a takeoff as a stretch nothing brakes through, and
    /// lifts its ceilings. `run_up` ends at the last grounded tick before it.
    /// A sample already held whose ceiling a long landing brought down
    /// ([`Self::slow_held_run_up`]) is raised one step instead.
    fn hold_run_up(&mut self, run_up: &[Trace]) -> u32 {
        let from = run_up.len().saturating_sub(LOOKBACK_TICKS * 2);
        let held: BTreeSet<usize> = run_up[from..]
            .iter()
            .map(|trace| trace.index as usize)
            .collect();
        let mut moved = 0;
        for i in held {
            if !self.hold[i] {
                self.hold[i] = true;
                self.ceiling[i] = f32::INFINITY;
                moved += 1;
            } else if self.ceiling[i].is_finite() {
                self.ceiling[i] = landing::raised(self.ceiling[i]);
                moved += 1;
            }
        }
        moved
    }
}

/// One tick of a learning run, as a failure looks back on it.
#[derive(Debug, Clone, Copy)]
struct Trace {
    tick: u32,
    index: u32,
    speed: f32,
    airborne: bool,
    /// On the ground beneath the line, having left its corridor
    /// ([`Run::beneath`]).
    beneath: bool,
    /// Whether the plan had the craft at full throttle with no brake.
    full: bool,
}

impl Trace {
    /// Tick `tick` of a run, as `lived` kept it.
    fn of(lived: &driven::Lived, tick: u32) -> Self {
        let (thrust, brake) = lived.asked;
        Self {
            tick,
            index: lived.index,
            speed: lived.pace,
            airborne: lived.air > 0.0,
            beneath: lived.beneath,
            full: thrust >= 1.0 && brake <= 0.0,
        }
    }
}

/// Adds a tick to a learning pass's trace, which keeps the last three to six
/// lookbacks, and however long the craft has been off its road since (in the
/// air, or on another road under the line), the last lookback it spent on it:
/// a failure after a long fall (the race's rescue comes four seconds in)
/// still finds the road the craft left, which is what its lowering lowers.
fn push_trace(recent: &mut Vec<Trace>, trace: Trace) {
    recent.push(trace);
    if recent.len() > LOOKBACK_TICKS * 6 {
        let newest = recent.len() - LOOKBACK_TICKS * 3;
        let on_the_road = recent
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, trace)| !trace.airborne && !trace.beneath)
            .nth(LOOKBACK_TICKS - 1)
            .map_or(0, |(at, _)| at);
        recent.drain(..newest.min(on_the_road));
    }
}

/// What a verification has counted so far.
struct Verified {
    failures: u32,
    contacts: u32,
    /// The tick the flying lap began on.
    lap_mark: Option<u32>,
    pace: Vec<f32>,
    tight: Vec<bool>,
    respawned_on_flying_lap: bool,
    /// The run's climb from the grid, as a learning pass keeps it, so a wall
    /// on the launch is told apart the same way ([`launch::on_the_launch`]).
    climb: launch::Climb,
}

impl Verified {
    /// Counts tick `tick` of the run, driven or read back. Returns whether the
    /// verification puts the craft back on the line after it.
    fn count<R: Raycaster + ?Sized>(
        &mut self,
        lived: &driven::Lived,
        tick: u32,
        course: &Course<'_, R>,
        craft: &Craft,
        report: &mut Report,
    ) -> bool {
        let n = self.pace.len() as i64;
        let index = lived.index as usize;
        report.steps += 1;
        self.contacts += u32::from(lived.contact);
        if lived.progress >= n {
            self.pace[index] = lived.pace;
        }
        if !lived.contact
            && lived.air <= 0.0
            && clearance::too_close(
                &lived.body,
                &craft.handling,
                course.env.self_collider,
                course.raycaster,
            )
        {
            self.tight[index] = true;
        }
        if self.lap_mark.is_none() && lived.progress >= n {
            self.lap_mark = Some(tick);
        }
        self.climb.see(&Trace::of(lived, tick));
        let Some(failure) = lived.failure else {
            return false;
        };
        if failure == Failure::Wall {
            if !launch::on_the_launch(lived.progress, self.climb.on(lived.progress < n)) {
                self.failures += 1;
            }
            return false;
        }
        self.climb.rescued();
        report.verify_respawns += 1;
        if lived.progress >= n {
            self.failures += 1;
            self.respawned_on_flying_lap = true;
        } else {
            report.verify_standing_rescues.push(lived.index);
        }
        true
    }
}

/// What a failure is put down to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cause {
    /// Too fast for what came next: lower the ceilings.
    TooFast,
    /// Airborne in the lookback after the plan braked on the run-up, which
    /// ended at this index into the trace: hold the run-up.
    ShortOfTheLip(usize),
    /// Stopped or off the circuit at full throttle all along: no plan helps.
    Underpowered,
    /// Left a road the line stays on and ended on another one under it; it
    /// left at this index into the trace. Lower the ceilings before it: the
    /// speed that failed is the one the craft left the road at.
    LeftTheRoad(usize),
    /// Hit a wall soon after landing from a flight over a gap whose run-up,
    /// ending at this index into the trace, is held: the hold carried it too
    /// far. Bring the held run-up's ceilings down. See [`landing`].
    LandedLong(usize),
}

impl Cause {
    fn of(failure: Failure, airborne: f32, recent: &[Trace], line: &Line, hold: &[bool]) -> Self {
        let from = recent.len().saturating_sub(LOOKBACK_TICKS);
        let window = &recent[from..];
        if failure == Failure::Beneath {
            return Self::of_a_lower_road(recent, line);
        }
        if failure == Failure::Wall && airborne < FELL_SECONDS {
            if let Some(takeoff) = landing::long_landing(recent, line, hold) {
                return Self::LandedLong(takeoff);
            }
            // A wall on the road or after a short hop is answered with less
            // speed: most are a corner taken too fast. Holding the run-up for
            // every airborne wall cost ten clean verifications across the 96
            // plans.
            return Self::TooFast;
        }
        if window.iter().any(|t| t.airborne) {
            // The takeoff is the end of the last grounded stretch before the
            // flight the craft is in, however long that flight has been.
            let last_air = recent.iter().rposition(|t| t.airborne).unwrap_or(0);
            let first_air = recent[..last_air]
                .iter()
                .rposition(|t| !t.airborne)
                .map_or(0, |grounded| grounded + 1);
            let run_up = &recent[first_air.saturating_sub(LOOKBACK_TICKS * 2)..first_air];
            // Only where the line itself crosses a gap: a craft that flew
            // off a road the line stays on ran wide, and holding that run-up
            // lifted the ceilings the failure before had lowered
            // (`29_Track` PHANTOM, the corner exit at 2180-2250).
            if run_up.iter().any(|t| !t.full)
                && over_a_gap(run_up.iter().chain(&recent[first_air..=last_air]), line)
            {
                return Self::ShortOfTheLip(first_air);
            }
        }
        // Stopped with the throttle open all along is beyond a speed plan; an
        // excursion or a wreck is not (rescuing full-throttle excursions cost
        // four clean verifications).
        if failure == Failure::Stalled && window.iter().all(|t| t.full) {
            return Self::Underpowered;
        }
        Self::TooFast
    }
}

impl Cause {
    /// What put a craft on a road under its line ([`Failure::Beneath`]), by
    /// the last flight before it got there.
    ///
    /// Where the line itself crosses a gap in that flight, the craft fell
    /// short of a jump: the run-up is held if the plan braked on it, and at
    /// full throttle no plan helps. Anywhere else it left a road the line
    /// stays on, a corner taken too fast, by flying off it or by driving down.
    fn of_a_lower_road(recent: &[Trace], line: &Line) -> Self {
        let beneath_from = recent
            .iter()
            .rposition(|t| !t.beneath)
            .map_or(0, |above| above + 1);
        let Some(last_air) = recent[..beneath_from].iter().rposition(|t| t.airborne) else {
            return Self::LeftTheRoad(beneath_from);
        };
        let first_air = recent[..last_air]
            .iter()
            .rposition(|t| !t.airborne)
            .map_or(0, |grounded| grounded + 1);
        let run_up = &recent[first_air.saturating_sub(LOOKBACK_TICKS * 2)..first_air];
        if !over_a_gap(run_up.iter().chain(&recent[first_air..=last_air]), line) {
            return Self::LeftTheRoad(first_air);
        }
        if run_up.iter().any(|t| !t.full) {
            Self::ShortOfTheLip(first_air)
        } else {
            Self::Underpowered
        }
    }
}

/// Whether the line leaves the road anywhere on `flown`: a takeoff run-up or
/// a sample with nothing under it.
fn over_a_gap<'a>(mut flown: impl Iterator<Item = &'a Trace>, line: &Line) -> bool {
    flown.any(|t| line.is_takeoff(t.index as usize) || line.is_unsupported(t.index as usize))
}

fn note_unresolved(report: &mut Report, index: u32, failure: Failure) {
    if !report.unresolved.iter().any(|&(at, _)| at == index) {
        report.unresolved.push((index, failure));
    }
}

/// How many samples back from `at` the targets differ, the furthest one.
fn earliest_change(old: &[f32], new: &[f32], at: usize) -> usize {
    let n = old.len();
    let mut furthest = 0;
    for back in 0..n {
        let i = (at + n - back % n) % n;
        if old[i] != new[i] {
            furthest = back;
        }
    }
    furthest.min(n / 2)
}
