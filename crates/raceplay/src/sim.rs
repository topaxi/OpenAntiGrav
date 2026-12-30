//! [`RaceSim`]: the half of a race that decides what happens.
//!
//! What [`RaceView`](super::RaceView) left behind, and the point of leaving it:
//! the world, the collision broadphase, the track's spline and racing line, the
//! opponents' drivers, the pad broadphases, the recovery dwells and the weapon
//! table. **No field here is an `oag_render` type**, and the boundary is now the
//! type rather than a convention, so a renderer handle cannot be added to the
//! simulation by accident the way it could when all ninety-seven sat in one
//! struct.
//!
//! # What it is not yet
//!
//! This is not a crate. The cue queues are not what stands in the way: `cues`,
//! `mod_sounds`, `announcements` and `class_announcements` are `oag_gameplay::cue` types
//! and plain integers. What does:
//!
//! - **State a tick writes outside this struct.** The race's
//!   [`Outcome`](crate::outcome::Outcome) (the seat, the person names, the slot teams, the
//!   results board and its revision, the run statistics and `wreck_ended_tick`) sits beside
//!   `RaceSim` in [`SimRace`](super::SimRace), not in it, and the tick writes some of it.
//!   ADR-0087 decision 9 rests on two of them, the results capture and the wreck's end tick,
//!   living outside `RaceSim`.
//! - **The tick calls the view in the middle.** [`Race::tick`](super::Race::tick) and the
//!   methods it reaches interleave simulation statements with calls into the view: each a
//!   [`RaceView`](crate::RaceView) or [`Stage`](crate::stage::Stage) method that takes the
//!   simulation it reads as an argument, at the statement it always ran at, behind
//!   `#[cfg(feature = "view")]` and mostly behind `Race::draws`. Two run the other way: the
//!   HUD message boards and the seat's shield edge decide whether a cue is raised, and
//!   return it for the tick to queue (`crate::stage::hooks`). Most methods that read and
//!   write this half alone are `impl RaceSim` methods, reached as `race.core.sim.x()`; those
//!   that also read the [`Outcome`](crate::outcome::Outcome) (the seat's slot, who hears a
//!   cue, the results board) are `impl SimRace` methods, reached as `race.core.x()`.
//! - **The extension runtime.** With the `extensions` feature, `extensions` holds the
//!   module instances over `oag_modhost`, which `just check-deps` forbids to a gameplay
//!   crate.
//! - **The load.** `Race::start` builds this struct out of a [`crate::SimSetup`], which
//!   names no disc, renderer or extension-host type, but the setup comes from `load_sim`,
//!   which reads `oag-trackfile` (forbidden to a gameplay crate) and opens the disc through
//!   `oag-source` and `oag-assets`, which a simulation crate should not need.
//!
//! Every other field is an `oag_gameplay`, `oag_physics`, `oag_ai`, `oag_race`,
//! `oag_tables`, `oag_vex` or `oag_title` type, a primitive, or a type from one of this
//! crate's simulation modules, and would travel with them.
//!
//! # The hash
//!
//! [`RaceSim::state_hash`] lives here rather than on `Race` for the reason the
//! split exists: a hash over the simulation should not be *able* to reach the
//! camera. See [`hash`](super::hash).

use super::*;

/// The half of a race that decides what happens next.
///
/// Reached as `race.core.sim` ([`SimRace::sim`](super::SimRace::sim)). Holds no renderer,
/// audio or windowing type - see the module doc comment for what stands between this and a
/// crate of its own.
///
/// # Why it is `Clone`
///
/// A reconciliation restores a whole simulation, not a selection from one.
/// [`Race::snapshot_sim`] and [`Race::restore_sim`] are that pair, and
/// `race/tests/reconcile.rs` is what they were added for.
///
/// **Whole-struct `Clone` rather than a hand-written snapshot type,
/// deliberately.** [`Self::state_hash`] is not an oracle for whether a
/// snapshot is complete: [`Self::rolls_armed`], [`Self::rolls_spent`],
/// [`Self::wall_contact_ticks`], [`Self::branching_steps`], [`Self::wall_damage`],
/// [`Self::contact_cue_cooldown`] and the three per-tick output accumulators
/// are all outside it, each for its own recorded reason. A snapshot type that
/// forgot one of them would pass a hash-equality test anyway, and the field it
/// dropped would surface as a diverging race thousands of ticks later. `Clone`
/// cannot forget a field, so the completeness is structural rather than
/// asserted.
///
/// **The constant half is shared, not copied.** The collision soup, the spline,
/// the racing line and its order, the routes, the pads, the weapon tables, the
/// speed and hull plans and the pilots are each behind an [`Arc`], so a clone
/// costs a reference count for them and carries a copy of the mutable half only
/// (`docs/architecture/adr/0087-a-replay-and-photo-mode-share-one-timeline.md`,
/// decision 2). `Clone` still cannot forget a field, and an `Arc`'s `Debug` is
/// its value's, so the text a restore is compared by still reads all of it.
///
/// **Constant means constant after the first tick.** The plans, and the routes'
/// plans, are written by [`SimRace::ensure_speed_plans`], and a test or a setter
/// may write any of the others, always through [`Arc::make_mut`] or a new
/// [`Arc`]: a snapshot holding the old value keeps it. A snapshot from before
/// the first tick therefore restores to a race with no plans, which learns them
/// again, exactly as a whole copy would.
///
/// **A shared field holds plain data.** No `Cell`, `Mutex` or lazy cell that is not
/// derived from the field's own value may enter one: it would be one piece of state
/// across the race and every snapshot, and the text cannot show that. The only cell
/// in the half is the collision world's broadphase, built once from the colliders.
#[derive(Debug, Clone)]
pub struct RaceSim {
    /// The simulation state.
    pub world: World,
    /// The finished player's thrust table and skill; `None` off the four
    /// Pulse classes. See [`super::finished_thrust`].
    pub(super) finished_thrust: Option<super::finished_thrust::FinishedThrust>,
    /// The original opponent's tables, for [`super::RaceSim::use_original_ai`].
    pub(super) original_tables: Option<Arc<super::original_tables::OriginalTables>>,
    /// The campaign's original opponent, when [`super::RaceSim::use_original_ai`]
    /// switched it on; `None` flies this project's driver. Outside
    /// [`World`], so no state hash and no other mode moves.
    pub(super) original_ai: Option<Box<super::original_ai::OriginalAi>>,
    /// The race seed, for the original field's own generator.
    pub(super) race_seed: u64,
    /// How many people the grid was laid out for ([`SimSetup::people`](super::SimSetup::people)).
    #[cfg_attr(not(feature = "view"), allow(dead_code))]
    pub(super) people: u8,
    /// Each craft's rank from the back of the grid (`spawn::grid_ranks`), which the original
    /// field's grid positions follow.
    pub(super) grid_ranks: [usize; oag_gameplay::MAX_SHIPS],
    /// Whether a short field starts on the front places (`spawn::front_anchored`).
    pub(super) front_anchored: bool,
    /// The tallies the results screens report ([`RunStats`](crate::results::RunStats)). Here
    /// and not in the view's outcome, so a restored keyframe or rewind brings back the counts of
    /// that tick; outside [`World`], so no state hash covers them.
    pub(crate) run_stats: crate::results::RunStats,
    /// The seat [`Self::run_stats`] counts, [`super::Race::set_seat`]'s. `None`: the primary.
    pub(crate) recorder: Option<usize>,
    pub(super) collision: CollisionWorld,
    /// What moves on the circuit, and when what is triggered started.
    pub(super) movers: crate::movers::Movers,
    pub(super) spline: Arc<Spline>,
    /// Built from [`Self::spline`], and beside it because [`Self::circuit_hash`] reads the
    /// spline's text: what is only derived may not move that hash.
    pub(super) roads: Arc<crate::spline::roads::Roads>,
    /// The authored racing line, as the opponents' drivers want it.
    ///
    /// Built once from [`Self::spline`] and **index-parallel to [`Self::ai_order`]**,
    /// so a driver's place on the line is also its place in that table and no
    /// craft pays for two searches. Track data rather than world state, which is
    /// why it is here and the drivers themselves are on the ships. See
    /// [`racing_line`] and `docs/gameplay/ai.md`.
    pub(super) racing_line: Arc<oag_ai::Line>,
    /// Which spline sample each racing-line index is, in lap order.
    ///
    /// The identity permutation on nine of the disc's twelve circuits. See
    /// [`ai_order`], and [`RaceSim::ai_sample`] for the lookup itself.
    pub(super) ai_order: Arc<[u32]>,
    /// One AI line per way round a fork, beside the ring's - see
    /// [`super::routes`]. Empty on a circuit with no fork.
    pub(super) routes: Arc<[super::routes::RouteLine]>,
    /// The speed plan the opponents' drivers follow, built at the start from
    /// this line, this collision and the field's handling, or `None` when the
    /// race has no opponents or the plan did not verify clean. See
    /// [`RaceSim::field_speed_plan`] and `oag_ai::plan`.
    pub(super) speed_plan: Option<Arc<oag_ai::SpeedPlan>>,
    /// Whether [`SimRace::ensure_speed_plans`] has learned them: on the first
    /// tick, not in `Race::start`, so a race whose opponents all fly the original
    /// driver can skip them.
    pub(super) plans_built: bool,
    /// The handling the speed plans were learned on, see [`RaceSim::field_speed_plan`].
    pub(super) plan_reference: Option<Handling>,
    /// Each other hull on the grid's own ring and route plans, one entry per
    /// distinct handling. See [`Race::adapt_hull_plans`].
    pub(super) hull_plans: Arc<[super::speed_plan::HullPlans]>,
    /// Which of [`Self::hull_plans`] each slot follows on the ring, `None` for
    /// [`Self::speed_plan`] itself.
    pub(super) ship_plan: [Option<u8>; oag_gameplay::MAX_SHIPS],
    /// The banded plans of each slot with a pad meter, in place of [`Self::ship_plan`].
    pub(super) meter_plan: [Option<super::speed_plan::MeterPlans>; oag_gameplay::MAX_SHIPS],
    /// What learning the plans cost, for a diagnostic; see [`super::speed_plan::PlanSteps`].
    pub(super) plan_steps: Arc<super::speed_plan::PlanSteps>,
    /// What the opponents' drivers are flown with. One set for the whole field:
    /// per-craft variation is the skill work, and this is the basic driver.
    pub(super) ai_tuning: oag_ai::Tuning,
    /// What [`Self::ai_tuning`] was degraded from: the default with the mods' `[ai-aim]`
    /// on it ([`crate::SimSetup::ai_measured`]). A campaign cell's skill scale and an
    /// autopilot's level degrade from it too.
    pub(super) ai_measured: oag_ai::Tuning,
    /// Which pilot each grid slot is flying.
    ///
    /// Not world state: it is read-only for the whole race and drawn from the
    /// race seed, so it reproduces without being carried. Slot 0 is the
    /// player's, and is read only while [`RaceSim::flown_for_the_player`] is -
    /// by [`RaceSim::set_ai_pilot`] (`--autopilot-pilot`) or the Autopilot
    /// pickup - otherwise inert.
    pub(super) ai_pilots: Arc<[oag_ai::Pilot; oag_gameplay::MAX_SHIPS]>,
    /// The trigger each opponent's weapon decisions use instead of its pilot's, where it has
    /// one ([`crate::eliminator_trigger`]). Fixed for the race.
    pub(super) trigger_floor: [Option<oag_ai::Span>; oag_gameplay::MAX_SHIPS],
    /// [`RaceSim::autopilot_controls`]'s own tuning, for `--autopilot-skill`.
    ///
    /// `None` outside that flag - every ordinary race, and every existing
    /// `RaceSim::set_autopilot(true)` call - which is what lets
    /// [`RaceSim::autopilot_controls`] fall back to [`Self::ai_tuning`], the
    /// field's own. See [`RaceSim::set_autopilot_tuning`] for why this is a
    /// second field rather than a call to [`RaceSim::set_ai_tuning`].
    pub(super) autopilot_tuning: Option<oag_ai::Tuning>,
    /// Each person's own original driver, the autopilot
    /// ([`RaceSim::drive_original_autopilot`]), made the first time it flies.
    /// Outside [`Self::state_hash`] as [`Self::original_ai`] is.
    pub(super) autopilots: [Option<Box<oag_ai::original::Autopilot>>; oag_gameplay::MAX_PLAYERS],
    /// The rail write each person's autopilot asked for this tick, applied
    /// right before that craft's step as an opponent's is.
    pub(super) autopilot_rail:
        [Option<oag_ai::original::RailCorrection>; oag_gameplay::MAX_PLAYERS],
    /// The autopilot flies this project's driver rather than the original's:
    /// set by the developer flags that tune ours (`--autopilot-skill`,
    /// `--autopilot-pilot`), which would otherwise do nothing.
    pub(super) autopilot_ours: bool,
    /// An opponent on this project's driver flies the original's player
    /// driver while it holds an Autopilot, instead of absorbing it
    /// ([`RaceSim::set_opponent_autopilot`]). Starts as [`SimSetup::opponent_autopilot`],
    /// the title's per-class rule.
    pub(super) opponent_autopilot: bool,
    /// The lap counter's ring, or `None` on a track whose chain does not close.
    pub(super) course: Option<Arc<Course>>,
    /// Zone mode's three numbers, off the disc. `None` outside Zone mode, and on
    /// a source whose `handlingstats.xml` carries no `<Global><Zone/>`.
    pub(super) zone: Option<oag_tables::handling::Zone>,
    /// [`SimSetup::hit_shake`]; view only, outside [`Self::state_hash`].
    #[cfg_attr(not(feature = "view"), allow(dead_code))]
    pub(super) hit_shake: crate::hit_shake::HitShakeRules,
    /// The destroy camera's station each person-flown craft last drove past, an index into the
    /// view's stations ([`crate::destroy_camera`]). View state, outside [`Self::state_hash`];
    /// here so that a snapshot (a rewind, a seek, a network correction) carries it.
    #[cfg_attr(not(feature = "view"), allow(dead_code))]
    pub(super) camera_latch: [crate::camera_latch::LatchedStation; oag_gameplay::MAX_SHIPS],
    pub(super) dt: f32,
    /// Ticks left before a `Reset` contact can respawn each craft again.
    ///
    /// See [`RESPAWN_COOLDOWN_TICKS`].
    ///
    /// **Per slot, and all four of these are, which is not tidiness.** One
    /// shared set of counters would let an opponent stuck in a corner exhaust
    /// [`RESPAWN_GIVE_UP`] and switch off the *player's* recovery, and a
    /// cooldown armed by one craft would strand another that fell off in the
    /// same half second. Indexed by ship slot, like [`RaceView::exhaust`].
    pub(super) respawn_cooldown: [u32; oag_gameplay::MAX_SHIPS],
    /// How many respawns each craft has had back to back, for
    /// [`RESPAWN_GIVE_UP`].
    pub(super) respawns_in_a_row: [u32; oag_gameplay::MAX_SHIPS],
    /// Set once respawning has given up on a craft, so the complaint is printed
    /// once.
    pub(super) respawn_disabled: [bool; oag_gameplay::MAX_SHIPS],
    /// How many times each craft has been respawned this race, for tests and
    /// for the load report.
    pub(super) respawns: [u32; oag_gameplay::MAX_SHIPS],
    /// How many times each craft has been moved along the circuit (`Race::move_to`): a
    /// cut for the cameras and the between-ticks blend, as a respawn is. Bookkeeping
    /// outside `state_hash`, like [`Self::respawns`].
    pub(super) jumps: [u32; oag_gameplay::MAX_SHIPS],
    /// Which trigger fired the most recent respawn of each craft, `None` before
    /// the first. Bookkeeping outside `state_hash`, read by survey tests through
    /// [`RaceSim::last_respawn_cause_of`].
    pub(super) last_respawn_cause: [Option<respawn::RespawnCause>; oag_gameplay::MAX_SHIPS],
    /// The collision cage asked for each craft's reset this tick
    /// (`oag_physics::cage::CageResponse::reset`). Set by the craft's step and
    /// consumed by its rescue the same tick, so it never outlives one.
    pub(super) cage_reset: [bool; oag_gameplay::MAX_SHIPS],
    /// Each craft's grounded positions and latched speed, which the original's
    /// reset state reads to put a craft back ([`crate::breadcrumbs`]). Seeded
    /// with the grid pose at [`Race::start`] and laid after every step.
    pub(super) breadcrumbs: [crate::breadcrumbs::Breadcrumbs; oag_gameplay::MAX_SHIPS],
    /// How often each craft has just fallen at one place ([`crate::repeat_falls`]).
    pub(super) repeat_falls: [crate::repeat_falls::RepeatFalls; oag_gameplay::MAX_SHIPS],
    /// Whether this race runs with weapons - [`SimSetup::weapons_on`], resolved.
    /// Read through [`Self::damage_rules`] so contact and weapon damage agree
    /// with the pads the load kept.
    pub(super) weapons_on: bool,
    /// Each person-flown slot's lock: the lock-on law run off the world alone,
    /// with no camera. Hashed for a slot holding a Missile or a LeachBeam. See
    /// [`crate::lock`].
    pub(super) locks: [oag_race::sight::Sight; oag_gameplay::MAX_SHIPS],
    /// The chase rig the locks' virtual camera is built from: the team's far
    /// external rig, at rest. Set at load, never changes. See [`crate::lock`].
    pub(super) lock_rig: oag_race::chase_rig::ChaseParams,
    /// Whether a laid Mine or Bomb leaves from the rear anchor,
    /// [`REAR_ANCHOR_BACK`](super::weapons::REAR_ANCHOR_BACK) behind the body, rather
    /// than at the body: `options::SimSetup::laid_from_rear`. Simulation, not
    /// look: it moves where the mine is dropped. Not hashed, being a constant
    /// of the load.
    pub(super) laid_from_rear: bool,
    /// Each Mine outlasts those live when it was laid: `options::SimSetup::laid_mines_outlive_the_last`.
    /// Not hashed, for the reason above.
    pub(super) laid_mines_outlive_the_last: bool,
    /// Whether a line crossing hands out a Turbo: `options::SimSetup::free_lap_turbo`. A
    /// constant of the load, so not hashed.
    pub(super) free_lap_turbo: bool,
    /// The kill count that ends an Eliminator event - see
    /// [`SimSetup::eliminator_kill_target`].
    pub(super) eliminator_kill_target: u32,
    /// The Eliminator's clock in seconds: [`SimSetup::eliminator_time_limit`].
    pub(super) eliminator_time_limit: Option<u32>,
    /// Whether a destroyed craft comes back as the Eliminator brings it back, whatever the
    /// mode: [`Self::set_respawn_destroyed`]. A constant of the load, not hashed.
    pub(super) respawn_destroyed: bool,
    /// Ticks after which an opponent holding a forward weapon fires it whatever its aim
    /// gates say, under [`crate::FireLaw::Ours`]: [`Self::set_held_weapon_fires_after`].
    /// A constant of the load, not hashed: the clock it reads is the hashed
    /// `WeaponAi::held_ticks`.
    pub(super) held_weapon_fires_after: Option<u32>,
    /// Whether this project's driver lines up a held Rocket, Plasma bolt or Cannon:
    /// [`Self::set_aim_steering`]. On by default; a constant of the load, not hashed.
    pub(super) aim_steering: bool,
    /// The slot whose weapon last got through to each craft, `None` while
    /// nobody's has. Eliminator-only bookkeeping - see `crate::eliminator`.
    pub(super) last_damager: [Option<u8>; oag_gameplay::MAX_SHIPS],
    /// The tick, plus one, on which a weapon hit last got through to each craft,
    /// or `0` for never. It is what tells [`Self::last_damager`]'s credit apart
    /// from a death by wall: see `crate::eliminator`. Hashed.
    pub(super) last_weapon_hit: [u64; oag_gameplay::MAX_SHIPS],
    /// Seconds left before an Eliminated craft returns to the race, once it
    /// has reached that state - **the Eliminator only**, since a craft
    /// destroyed in any other mode stays down; see `crate::eliminator`. Hashed: a
    /// craft one tick out on its respawn is one tick out on everything after.
    pub(super) respawn_delay: [f32; oag_gameplay::MAX_SHIPS],
    /// Seconds until `cont_elim` is raised for each wrecked opponent, `0.0`
    /// while the craft is not down and `-1.0` once raised for this wreck.
    /// Bookkeeping for a cue, which is an output: outside the state hash. See
    /// `RaceSim::tick_wreck_voice`.
    pub(super) wreck_voice: [f32; oag_gameplay::MAX_SHIPS],
    /// Which of a craft's destroyed cues are open, for [`Self::raise_destroyed_cues`]. An
    /// output's bookkeeping, outside the state hash.
    pub(super) destroyed_heard: [crate::destroyed_cues::Heard; oag_gameplay::MAX_SHIPS],
    /// How many barrel rolls each craft has armed this race, and what they
    /// cost it.
    ///
    /// **Bookkeeping, not simulation state**, which is why it is here rather
    /// than on `Ship`: nothing reads it back into the race and it is outside
    /// `Race::state_hash` deliberately. It exists because the deviation our AI
    /// carries - opponents that barrel-roll, which the original's never do -
    /// has to be *measurable* on the disc's own circuits, and the thing that
    /// would say it had gone wrong is a tier rolling itself down to single-digit
    /// shield. See `crates/raceplay/tests/ai_roll_ground_truth.rs`.
    pub(super) rolls_armed: [u32; oag_gameplay::MAX_SHIPS],
    /// The shield those rolls cost, in pool units.
    pub(super) rolls_spent: [f32; oag_gameplay::MAX_SHIPS],
    /// The simulation modules, their blobs and fault ticks; hashed, and nothing at
    /// all when the race has none. See [`crate::extensions`].
    pub(super) extensions: crate::extensions::Extensions,
    /// How many ticks each craft has spent **in contact with a wall**: every
    /// opponent and every person's craft
    /// (`RaceSim::count_wall_contact`, from `Race::step_player` as well).
    ///
    /// Kept here, and outside [`Race::state_hash`], for exactly the reason
    /// [`Self::rolls_armed`] is: bookkeeping, not state the race reads back. It
    /// exists because "an Ace should lap without wall contact" is the standard
    /// the AI is measured against and nothing in the harness could see wall
    /// contact at all - see `crates/raceplay/tests/ai_clean_lap_board.rs`.
    ///
    /// **A contact counted here is a contact with a non-hoverable surface by
    /// construction**, which is what makes this a wall count rather than a
    /// count of everything the hull touches. `oag_physics::wall::responds`
    /// excludes `Floor` and `MagFloor` - the hover spring owns those - so a
    /// `WallResponse` contact can only be `Surface::Wall` or `Surface::Reset`.
    /// That is a surface-*tag* test, and it is strictly stronger than the
    /// `|n.up|` near zero geometric proxy a by-hand reading had to use.
    ///
    /// Counts `WallResponse::contacts`, **not**
    /// `oag_physics::ShipState::wall_contact_prev`. The latter is `impact`, an
    /// *inbound* test (`normal_speed < 0.0`), and a craft grinding along a wall
    /// stops being inbound long before it stops being in contact.
    /// [`Self::wall_inbound_ticks`] is that inbound subset, kept beside this so
    /// the two can be compared rather than confused.
    pub(super) wall_contact_ticks: [u32; oag_gameplay::MAX_SHIPS],
    /// The inbound subset of [`Self::wall_contact_ticks`]: ticks on which
    /// `WallResponse::impact` was set - a crash rather than a scrape.
    pub(super) wall_inbound_ticks: [u32; oag_gameplay::MAX_SHIPS],
    /// How many times each craft's driver was steered between the ring and the
    /// routes ([`Self::steer_branching`] and [`Self::steer_opponent`]):
    /// bookkeeping outside [`Self::state_hash`], for the test that a tick steers
    /// a craft once.
    pub(super) branching_steps: [u32; oag_gameplay::MAX_SHIPS],
    /// How many times each craft's driver was re-committed to another side of a
    /// fork ([`Self::recommit`]): bookkeeping outside [`Self::state_hash`], for the
    /// re-commit's tests and sweeps.
    pub(super) recommits: [u32; oag_gameplay::MAX_SHIPS],
    /// Each craft's latest contact, wall or craft: see [`crate::ContactReport`].
    pub(super) last_contact: [Option<crate::ContactReport>; oag_gameplay::MAX_SHIPS],
    /// What those contacts **charged** each opponent, in shield-pool units.
    ///
    /// **Derived from the quantity physics charges, not differenced off the
    /// pool.** `oag_physics::damage::contact_damage(impulse_sum, rules)` is the
    /// whole of the wall's damage term, so summing it per tick gives the wall's
    /// share with barrel-roll charge, shield pads and weapons structurally
    /// excluded - the same argument [`Self::rolls_spent`] makes for its own
    /// figure, and the reason a shield delta could never separate them.
    ///
    /// `WallResponse::impulse_sum`'s own doc warns it is derived state a caller
    /// is told not to build on. That warning is about using it as *physics
    /// input*; this is the diagnostic use it is summed for, and
    /// `oag_physics::damage::wall` charges off the identical value.
    ///
    /// It is what the wall charged, which is not always what the pool lost: a
    /// craft at zero shield is charged the same and loses nothing, and
    /// `damage::subtract` clamps. Read it beside the end-of-run pool, never as
    /// a substitute for it.
    ///
    /// **[`Self::wall_racing_ticks`]'s gate stops a *wreck* accruing, not a
    /// live craft at zero shield**, and the two are different states: a craft
    /// that has emptied its pool but not yet been destroyed is still `Racing`,
    /// still driven, and still charged here for every wall it finds. That is
    /// why a row can read well over the pool - 162.56 against 95.00 on
    /// `01_Track` at PHANTOM - and why any total taken across rows should cap
    /// each row at its own `Dimensions::shield` first. Uncapped, the
    /// clean-Ace board's own totals overstate a tuning improvement by five
    /// percentage points.
    pub(super) wall_damage: [f32; oag_gameplay::MAX_SHIPS],
    /// What craft-to-craft bumps took from each pool, in shield-pool units:
    /// [`Self::wall_damage`]'s twin for the pair leg
    /// (`oag_physics::damage::apply_pair`), so a board can tell a rival wrecked
    /// by the field from one wrecked by the walls. Outside `state_hash` for the
    /// same reason. Counts only what landed: a shielded or wrecked hull adds
    /// nothing.
    pub(super) pair_damage: [f32; oag_gameplay::MAX_SHIPS],
    /// What the projectile step took from each pool, in shield-pool units:
    /// [`Self::pair_damage`]'s twin for weapon hits, so a board can split a
    /// craft's shield loss into walls, craft contact and weapons. Outside
    /// `state_hash` for the same reason.
    pub(super) weapon_damage: [f32; oag_gameplay::MAX_SHIPS],
    /// Ticks each craft spent touching another craft (in at least one
    /// resolved pair), the counter `docs/gameplay/ai.md` compares against the
    /// original's contact ring. Outside `state_hash`, like [`Self::pair_damage`].
    pub(super) pair_contact_ticks: [u32; oag_gameplay::MAX_SHIPS],
    /// How many ticks each opponent was **still racing** - the denominator the
    /// three counters above are measured over.
    ///
    /// A row that was wrecked at tick 4,000 has its walls counted over 4,000
    /// ticks and a row that finished has them counted over 18,000, and reading
    /// the two against each other without this is how a wreck resting on a wall
    /// reads as the worst driver on the board.
    pub(super) wall_racing_ticks: [u32; oag_gameplay::MAX_SHIPS],
    /// How many consecutive ticks each opponent has spent on the ground beneath
    /// its driver's line. See [`RESCUE_TICKS`] and [`BENEATH_LINE`]. Slot 0's
    /// entry is never written.
    pub(super) beneath_ticks: [u32; oag_gameplay::MAX_SHIPS],
    /// Whether each opponent left its line's corridor to get where it is: set
    /// on the ground outside the corridor, kept through a flight that started
    /// there, read only while it is beneath its line. A craft under its line
    /// inside the corridor all along is on the road the corridor is over, not
    /// on one under the circuit. Slot 0's entry is never written.
    pub(super) beneath_wide: [bool; oag_gameplay::MAX_SHIPS],
    /// How many consecutive ticks each opponent has spent stopped while asking to
    /// move. See [`STALL_TICKS`].
    ///
    /// A **second** dwell rather than a widening of [`Self::beneath_ticks`], because
    /// the two measure different failures and share only their response: one
    /// craft is under the circuit, the other is on it and going nowhere.
    /// Slot 0's entry is never written, for the reason [`Self::beneath_ticks`] gives.
    pub(super) stalled_ticks: [u32; oag_gameplay::MAX_SHIPS],
    /// How long the scenery has been holding each opponent ([`crate::pinned`]).
    pub(super) pinned: [crate::pinned::Pinned; oag_gameplay::MAX_SHIPS],
    /// How many consecutive ticks each craft has spent more than
    /// [`DISTANCE_RESET_UNITS`] from its located spline sample: the original's
    /// `craft+0x788` (`0x08841cec`). Every slot, person or AI.
    pub(super) distant_ticks: [u32; oag_gameplay::MAX_SHIPS],
    /// [`RESCUE_HALF_WIDTHS`] in track units, resolved once against this
    /// circuit's widest half-width rather than folded over the sample table
    /// every tick.
    pub(super) rescue_distance: f32,
    /// [`PLAYER_RESCUE_HALF_WIDTHS`] in track units, resolved once the same way
    /// [`Self::rescue_distance`] is.
    ///
    /// Zero on a track whose samples author no width at all, which switches the
    /// player's rescue off rather than making every position "off the track":
    /// the threshold is a scale read from the circuit, and a circuit that states
    /// no scale has not stated one.
    pub(super) player_rescue_distance: f32,
    /// For each slot a person flies, the last spline sample its craft was within
    /// [`Self::player_rescue_distance`] of, and therefore where [`Race::respawn`]
    /// puts it back. Indexed by slot; an AI slot's entry is seeded at the start and
    /// never written, since an opponent's recovery reads its own driver.
    ///
    /// **Latched rather than reconstructed at the respawn.** By the time the
    /// dwell expires the craft is hundreds of units below the circuit, where the
    /// nearest sample can belong to a different part of it - recovering there
    /// would silently teleport the player across the lap counter.
    /// `docs/gameplay/ai.md` records the same trap on the opponents' side under
    /// "the rescue index, reconstructed backwards".
    ///
    /// Seeded at [`Race::start`] from where the craft is placed, not at zero, for
    /// the reason `Self::set_autopilot` gives about `Driver::index`: on a circuit
    /// whose grid sits at sample 2,791, zero is a different piece of track.
    pub(super) last_on_track: [u32; oag_gameplay::MAX_PLAYERS],
    /// This title's own zone-to-speed-class ladder, straight out of
    /// [`SimSetup::zone_stages`] - what [`RaceView::class_announcer`] fires against.
    pub(super) zone_stages: Option<&'static oag_title::ZoneStages>,
    /// [`SimSetup::zone_waves`].
    pub(super) zone_waves: Option<crate::zone_waves::ZoneWaves>,
    /// Whether the race voices its start - see [`SimSetup::countdown_voice`].
    pub(super) countdown_voice: bool,
    /// Whether the start also raises the start beat - see [`SimSetup::countdown_beat`].
    pub(super) countdown_beat: bool,
    /// The grid hover the craft carries - see [`SimSetup::launch_hover`].
    pub(super) launch_hover: Option<&'static oag_title::launch_hover::LaunchHover>,
    /// The hover probe set every craft flies - see [`SimSetup::hover_rig`].
    pub(super) hover_rig: oag_physics::hover::Rig,
    /// Whether every craft's steering ramp stops at its target - see [`SimSetup::craft_laws`].
    pub(super) steer_ramp_clamped: bool,
    /// Whether every craft adds the in-air `weight_distribution` torque - see [`SimSetup::craft_laws`].
    pub(super) air_pitch_bias: bool,
    /// [`oag_physics::ShipState::pitch_gate`] for every craft, from the title.
    pub(super) pitch_gate: bool,
    /// [`oag_physics::ShipState::sideshift_grid_gate`] for every craft, from the title.
    pub(super) sideshift_grid_gate: bool,
    /// [`oag_physics::ShipState::turbo_running_laws`] for every craft, from the title.
    pub(super) turbo_running_laws: bool,
    /// Whether an Eliminator race kills a wrong-way craft's engine, from the title - see
    /// [`oag_physics::ShipState::wrong_way_kill`].
    pub(super) eliminator_wrong_way_kill: bool,
    /// The frame every craft's inertia diagonal is applied in - see [`SimSetup::craft_laws`].
    pub(super) inertia_frame: oag_physics::InertiaFrame,
    /// Every craft's force-law constants, the title's - see [`SimSetup::craft_laws`].
    pub(super) physics_laws: oag_physics::laws::Laws,
    /// The slots every craft is put back on until the green light, on a title that does it.
    pub(super) grid_hold: super::launch_hover::GridHold,
    /// The damage-off recovery, the title's ([`SimSetup::craft_laws`]).
    pub(super) damage_recovery: oag_physics::Recovery,
    /// Whether an ungifted Cannon's absorb pays the share of its magazine left - see
    /// [`SimSetup::cannon_absorb_by_magazine`].
    pub(super) cannon_absorb_by_magazine: bool,
    /// What the Autopilot does to the player's engine - see [`SimSetup::autopilot_engine`].
    pub(super) autopilot_engine: oag_title::autopilot_engine::AutopilotEngine,
    /// How a destroyed craft's sequence runs - see [`SimSetup::destroyed`].
    pub(super) destroyed: oag_title::destroyed::DestroyedCraft,
    /// What colours a weapon pad's light bars - see [`SimSetup::weapon_pad_glow`].
    #[cfg_attr(not(feature = "view"), allow(dead_code))]
    pub(super) weapon_pad_glow: &'static oag_title::weapon_pad::WeaponPadGlow,
    /// When a locked LeachBeam moves energy - see [`SimSetup::leach_drain`].
    pub(super) leach_drain: oag_title::weapons::LeachDrain,
    /// How a weapon blast's push reaches a craft - see [`SimSetup::blast_push`].
    pub(super) blast_push: oag_title::weapons::BlastPush,
    /// Whom a tripped Bomb pushes - see [`SimSetup::bomb_reach`].
    pub(super) bomb_reach: oag_title::weapons::BombReach,
    /// How many LeachBeams may be live at once - see [`SimSetup::leach_beams`].
    pub(super) leach_beams: u8,
    /// What an Autopilot and a LeachBeam do to their firer's Shield - see
    /// [`SimSetup::weapon_shields`].
    pub(super) weapon_shields: oag_title::weapons::WeaponShields,
    /// How a Quake's wave reaches a craft - see [`SimSetup::quake_hit`].
    pub(super) quake_hit: oag_title::weapons::QuakeHit,
    /// Whether an absorb cancels a running Autopilot - see [`SimSetup::autopilot_absorb_cancels`].
    pub(super) autopilot_absorb_cancels: bool,
    /// Whether a pad grants a craft whose Autopilot runs - see [`SimSetup::autopilot_pad_grants`].
    pub(super) autopilot_pad_grants: bool,
    /// Whether the weapons are born carrying the located track's up - see
    /// [`SimSetup::launch_normal_is_track_up`].
    pub(super) launch_normal_is_track_up: bool,
    /// Whether the projectiles' floor arms are Pulse's decompiled laws - see
    /// [`SimSetup::floor_arms_steer_to_ride_point`].
    pub(super) floor_arms_steer_to_ride_point: bool,
    /// Whether the Rocket and Plasma ride their launch normal - see
    /// [`SimSetup::floor_arms_ride_launch_normal`].
    pub(super) floor_arms_ride_launch_normal: bool,
    /// Whether a Plasma bolt leaves at the craft's display scale - see
    /// [`SimSetup::plasma_release_at_display_scale`].
    pub(super) plasma_release_at_display_scale: bool,
    /// [`SimSetup::rocket_launch_at_display_scale`].
    pub(super) rocket_launch_at_display_scale: bool,
    /// [`SimSetup::cannon_release_zeroes_clock`].
    pub(super) cannon_release_zeroes_clock: bool,
    /// What a craft's box does to a projectile's probes - see
    /// [`SimSetup::own_craft_box_hides_track`].
    pub(super) own_craft_box_hides_track: oag_title::weapons::OwnCraftBox,
    /// [`SimSetup::laid_poses`].
    #[cfg_attr(
        not(feature = "fx"),
        expect(dead_code, reason = "only what draws reads it")
    )]
    pub(super) laid_poses: LaidPoses,
    /// [`SimSetup::surface_probe_lengths`].
    pub(super) surface_probe_lengths: oag_title::weapons::ProbeLengths,
    /// [`SimSetup::rocket_open_air`].
    pub(super) rocket_open_air: oag_title::weapons::RocketOpenAir,
    /// [`SimSetup::plasma_fall`].
    pub(super) plasma_fall: oag_title::weapons::PlasmaFall,
    /// [`SimSetup::missile_endings`].
    pub(super) missile_endings: oag_title::weapons::MissileEndings,
    /// Which ways a craft is put back are on, and their numbers - see
    /// [`SimSetup::reset_triggers`].
    pub(super) reset_triggers: oag_race::recovery::ResetTriggers,
    /// How a craft's contact is heard - see [`SimSetup::contact_cues`].
    pub(super) contact_cues: oag_title::contact_cue::ContactCues,
    /// The opponents' decision terms, resolved for this race's difficulty - see
    /// [`SimSetup::opponent_fire`].
    pub(super) fire_terms: oag_ai::weapon_ai::Law,
    /// What an Eliminator is won on - see [`SimSetup::score_law`].
    pub(super) score_law: Option<oag_race::ScoreLaw>,
    /// How a score Eliminator's opponents spend weapons - see [`crate::score_pace`].
    pub(super) score_pace: Option<crate::score_pace::ScorePace>,
    /// The Eliminator flip - see [`SimSetup::flip_law`].
    pub(super) flip_law: Option<oag_physics::flip::FlipLaw>,
    /// The per-class grounded-gravity scale - see [`SimSetup::class_gravity_scale`].
    pub(super) class_gravity_scale: f32,
    /// Which gravity term that scale multiplies, the title's craft law.
    pub(super) class_gravity_term: oag_physics::passive::ClassGravityTerm,
    /// The launch boost's parameters - see [`SimSetup::start_boost`].
    pub(super) start_boost: Option<oag_physics::launch::StartBoost>,
    /// The launch boost the AI field flies: [`Self::start_boost`], or `None` where the title's
    /// engine boosts the player's craft alone.
    pub(super) field_start_boost: Option<oag_physics::launch::StartBoost>,
    /// Pilot Assist's laws for this class - see [`SimSetup::pilot_assist`].
    pub(super) pilot_assist: oag_physics::pilot_assist::Laws,
    /// The AI kill floor this race is on, `None` without the rule ([`crate::ai_kill_floor`]).
    pub(super) ai_kill_floor: Option<crate::ai_kill_floor::KillFloor>,
    /// The level each person-flown slot flies with; the settings decide, and a network room
    /// sets one per seat (`RaceSim::set_pilot_assist_seat`).
    pub(super) pilot_assist_levels: [oag_physics::pilot_assist::Level; oag_gameplay::MAX_PLAYERS],
    /// Whether craft may barrel roll; `false` only in a network room that switched rolls off
    /// (`RaceSim::set_barrel_rolls`).
    pub(super) barrel_rolls: bool,
    /// The track's speed-pad trigger volumes - see [`SimSetup::speedup_pads`].
    pub(super) speedup_pads: Arc<[oag_vex::pads::PadVolume]>,
    /// Distance from the ship to each pad, one entry per pad, in track units.
    ///
    /// The original's `pad+0x1d0`, reimplemented as a broadphase rather than as
    /// the latch `docs/formats/track.md` used to guess it was: `Pad_SweptTest`
    /// (`0x0888686c`) subtracts how far the craft moved from each entry every
    /// tick and only runs the real containment test on entries that reach zero,
    /// then stores the freshly measured distance back. A ship 900 units from a pad
    /// moving 2 units a tick is skipped for 450 ticks for the cost of one
    /// subtraction.
    ///
    /// **One row per racer**, as the original keeps: a broadphase cache is a
    /// statement about where *a* craft is, and eight craft sharing one row would
    /// skip pads for each other.
    pub(super) pad_distance: [Vec<f32>; MAX_SHIPS],
    /// Which pad the ship was inside last tick, the original's `craft+0x1d0`.
    ///
    /// `None` outside every pad. Only a *change* of value counts as entering a new
    /// pad, which is what gates the Zone score - standing still on one pad does
    /// not pay repeatedly. One per racer.
    pub(super) pad_current: [Option<usize>; MAX_SHIPS],
    /// The track's weapon-pad trigger volumes - see [`SimSetup::weapon_pads`].
    ///
    /// **Empty unless the mode arms them.** A weapons-off race in the original
    /// does not skip the trigger, it zeroes the list's own count
    /// (`World_CollectNodeLists`), and emptying this reproduces that at the same
    /// layer rather than adding a mode test to every tick.
    pub(super) weapon_pads: Arc<[oag_vex::pads::PadVolume]>,
    /// Distance from the ship to each weapon pad. The speed pads'
    /// [`Self::pad_distance`], one class over, and the same broadphase.
    pub(super) weapon_pad_distance: [Vec<f32>; MAX_SHIPS],
    /// Which weapon pad the ship was inside last tick.
    ///
    /// The edge this changes on is what grants a pickup, exactly as
    /// [`Self::pad_current`]'s edge is what pays the Zone score. Two pads
    /// overlapping on one tick is one entry. One per racer.
    pub(super) weapon_pad_current: [Option<usize>; MAX_SHIPS],
    /// The refusal flash running on each craft's HUD. Presentation only: nothing in the
    /// simulation reads it, so it is not hashed.
    pub(super) pad_refusals: [crate::pad_refusal::PadRefusal; MAX_SHIPS],
    /// Seconds each weapon pad has left before it can be triggered again.
    ///
    /// The original's `pad+0x1a0`, stamped by `WeaponPads_TestCraft` with
    /// `<WeaponPad refresh_time>` and counted back down by
    /// `WeaponPad_UpdateRefreshTimer` (`0x0892c034`) - see
    /// [`oag_tables::handling::WeaponPad`]. Per pad rather than per craft,
    /// which is what makes it a property of the track rather than of the racer.
    ///
    /// **Deliberately outside the determinism hash**, unlike
    /// `ShipState::turbo_timer`. It is genuine simulation state and a replay of
    /// a single race would need it; it is not hashed because the hash covers
    /// `ShipState` and the tick, and widening that is a change to the gate
    /// rather than a change to this feature. Recorded here so the gap is a known
    /// one - see `docs/gameplay/pickups.md`.
    pub(super) weapon_pad_refresh_left: Vec<f32>,
    /// How long a stamped weapon pad stays inert - see
    /// [`SimSetup::weapon_pad_refresh`].
    pub(super) weapon_pad_refresh: f32,
    /// Each weapon pad's nearest sample on [`Self::racing_line`] and its
    /// offset across it - see `field::pad_seek::line_positions`.
    pub(super) weapon_pad_line: Arc<[Option<(u32, f32)>]>,
    /// The same for [`Self::speedup_pads`].
    pub(super) speed_pad_line: Arc<[Option<(u32, f32)>]>,
    /// Which opponents steer for a weapon pad - see [`super::PadSeeking`].
    pub(super) pad_seeking: super::PadSeeking,
    /// The fire law [`Self::set_fire_law`] forced, `None` while it follows the driver
    /// ([`Self::fire_law`]).
    pub(super) fire_law: Option<super::FireLaw>,
    /// The odds the original's fire law reads - see [`SimSetup::weapon_ai`].
    pub(super) weapon_ai: Option<Arc<oag_tables::weapons::ai::WeaponAiStats>>,
    /// Detonator's layout files and the lap's survey, `None` off Detonator - see
    /// [`SimSetup::detonator`] and [`crate::detonator`].
    pub(super) detonator: Option<crate::detonator::Detonator>,
    /// Zone Battle's tuning, `None` off the mode - see [`SimSetup::zone_battle`]. A constant of
    /// the load, not hashed; the state it drives is `World::zone_battle`.
    pub(super) zone_battle_setup: Option<crate::zone_battle::Setup>,
    /// Each craft's engine thrust this tick, Zone Battle's passive gate
    /// (`oag_race::zone_battle::THRUST_GATE`). Per-tick output, cleared as it is read.
    pub(super) engine_thrust: [f32; oag_gameplay::MAX_SHIPS],
    /// The tick of each craft's last Zone Battle boost and absorb
    /// ([`oag_race::zone_battle::ai::Spend`]), for the HUD's effects. Never read by the simulation.
    pub(super) zone_spends: [[Option<u64>; 2]; oag_gameplay::MAX_SHIPS],
    /// What Detonator's last tick did (mines and bombs set off, volleys, rounds on walls), for
    /// the effects and sounds. Output, never read back by the simulation.
    pub(super) detonator_events: Vec<oag_weapons::detonator::Event>,
    /// This tick's Eliminator awards to a person's craft, what its floating `+N` is raised
    /// from: per-tick output, cleared at the start of every tick.
    pub(super) score_awards: Vec<crate::eliminator::ScoreAward>,
    /// This race's weapon table - see [`SimSetup::weapons`].
    pub(super) weapons: Option<Arc<oag_tables::weapons::WeaponStats>>,
    /// Restricts what a `Weapon Pad` hands out - see
    /// [`SimSetup::allowed_weapons`]. Empty is no restriction.
    pub(super) allowed_weapons: Arc<[oag_tables::weapons::Weapon]>,
    /// The title's pickup roster - see [`SimSetup::pickup_roster`].
    pub(super) pickup_roster: Option<oag_title::pickup_roster::PickupRoster>,
    /// See [`SimSetup::weapon_pad_sets`].
    pub(super) weapon_pad_sets: Option<oag_title::weapon_pad::WeaponPadSets>,
    /// The speed class, which indexes the pickup odds - see [`SimSetup::class`].
    ///
    /// The disc's own spelling, so a title whose ladder is not Pulse's - Pure,
    /// with `VECTOR` - selects its own row.
    pub(super) class: Arc<str>,
    /// Which control scheme maps the snapshot. `[controls] scheme`.
    ///
    /// On `Race` and not on the input layer because the schemes differ in which
    /// *gesture* a sideshift takes, and the gesture is read by the simulation
    /// out of `ShipControls` - so this is what decides which of
    /// `ship_controls`' two field groups gets filled. See
    /// `docs/ghidra/functions/psp-pulse-usa/input-bindings.md`.
    pub(super) scheme: ControlScheme,
    /// Where the ship was at the end of last tick, for the swept test.
    ///
    /// `None` on the first tick, which is the original's own "no previous
    /// position" case in `Pads_TestCraft` and takes the single-point path. One
    /// per racer.
    pub(super) pad_previous_position: [Option<Vec3>; MAX_SHIPS],
    /// The player's in-race XP, when the event pays any. Fed from edges this state already
    /// reports and never read back into it, so, like the cue queue, absent from the state hash.
    pub(super) xp: Option<Box<crate::xp_tally::XpTally>>,
    /// Whether the primary slot is being driven by its own [`oag_ai::Driver`] instead of
    /// by the input snapshot. See [`RaceSim::set_autopilot`].
    pub(super) autopilot: bool,
    /// One-shot sound cues this tick asked for, awaiting a drain.
    ///
    /// **A per-tick output, never state** - the shape ADR-0018 requires, and
    /// deliberately absent from [`Self::state_hash`]: a race that made no sound
    /// and one that made every sound must hash alike. See [`RaceSim::drain_cues`].
    pub(super) cues: Vec<oag_gameplay::cue::CueEvent>,
    /// The mods' own sounds this tick asked for, awaiting a drain: an output like
    /// [`Self::cues`], never hashed.
    pub(super) mod_sounds: Vec<oag_gameplay::cue::ModSoundEvent>,
    /// Zone milestone numbers reached this tick, awaiting a drain.
    ///
    /// Kept apart from [`Self::cues`] rather than folded into [`Cue`](oag_gameplay::cue::Cue):
    /// the milestone ladder is per-title data
    /// ([`oag_title::ZoneAnnouncer`]), not one of the engine's own fixed,
    /// statically-named cues, so there is no `Cue` variant for it to be. Same
    /// per-tick-output shape as `cues` and the same exclusion from
    /// [`Self::state_hash`].
    pub(super) announcements: Vec<u16>,
    /// Speed-class stages reached this tick, awaiting a drain. Same shape as
    /// [`Self::announcements`]; kept apart because the two ladders are
    /// separate title axes that happen to raise on related but distinct
    /// edges - see [`RaceSim::push_class_announcement`].
    pub(super) class_announcements: Vec<u32>,
    /// Seconds before a wall contact may raise a sound cue again.
    ///
    /// Its own timer rather than [`RaceView::sparks_cooldown`], because a shielded
    /// contact raises `ABSORB` and ignites no sparks - so that timer would
    /// never re-arm. Render-side state, and out of the hash for the same
    /// reason. See [`Race::tick`], where the two are set side by side.
    pub(super) contact_cue_cooldown: [f32; oag_gameplay::MAX_SHIPS],
    /// Which hull locators may fire and the picks of a weapon hit, with the cues they raise.
    #[cfg(feature = "fx")]
    pub(super) contact_gates: crate::contact_gates::ContactGates,
    /// Each craft's contact bookkeeping under `ContactCues::Impulse`. Simulation bookkeeping
    /// like [`Self::contact_cue_cooldown`], and outside the hash for the same reason.
    pub(super) contact_impulse: [crate::cues::ContactImpulse; oag_gameplay::MAX_SHIPS],
    /// This tick's wall contact per craft, for the pad: the contact's size and
    /// its side, `None` with no contact. A per-tick output beside
    /// [`Self::cues`], out of the hash; see [`RaceSim::wall_contact_of`].
    pub(super) wall_contact: [Option<WallContactReading>; oag_gameplay::MAX_SHIPS],
    /// Whether each craft was on a magstrip this tick, for the pad. Per-tick
    /// output like [`Self::wall_contact`]; see [`RaceSim::on_magstrip`].
    pub(super) on_magstrip: [bool; oag_gameplay::MAX_SHIPS],
}

impl RaceSim {
    /// Seconds each weapon pad has left before it can hand out another
    /// pickup - `0.0` (or less) means armed and ready. Empty on a track with
    /// no weapon pads, or when the mode disarms them (`RaceSim::weapon_pads`'s
    /// own doc comment has why an empty list is the disarmed state rather
    /// than a per-tick check).
    ///
    /// One entry per weapon pad, in the track file's own node order - the
    /// same order `oag_mesh::mesh::Model::node_vertex_ranges` walks the
    /// weapon pad model in, which is what lets a caller pair position `i`
    /// here with that list's `i`-th vertex range.
    #[must_use]
    pub fn weapon_pad_refresh_left(&self) -> &[f32] {
        &self.weapon_pad_refresh_left
    }
}

/// One craft's wall contact this tick, as the pad reads it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallContactReading {
    /// The contact's size: the impulse the wall response applied
    /// (`WallResponse::impulse_sum`).
    pub size: f32,
    /// Negative when the wall is on the craft's left.
    pub side: f32,
}

/// A snapshot crosses threads (the speed-plan worker, a timeline's opening pass) and
/// the learners share `&RaceSim`, so a shared field's type must stay `Send + Sync`.
const _: () = {
    const fn crosses_threads<T: Send + Sync>() {}
    crosses_threads::<RaceSim>();
};

impl RaceSim {
    /// The title's destroyed-sequence timers, for every craft's physics step.
    pub(super) fn destroy_sequence(&self) -> oag_physics::damage::DestroySequence {
        crate::launch_hover::destroy_sequence(
            &self.destroyed,
            self.world.mode() == Mode::Zone,
            self.dt,
        )
    }

    /// The speed class the race runs at, `None` in Zone, which has none.
    #[must_use]
    pub fn speed_class(&self) -> Option<SpeedClass> {
        (self.world.mode() != Mode::Zone)
            .then(|| SpeedClass::named(&self.class))
            .flatten()
    }

    /// The Zone end this race plays, `None` outside Zone and on a title that wrecks the craft.
    pub(crate) fn zone_end(&self) -> Option<oag_title::destroyed::ZoneEnd> {
        (self.world.mode() == Mode::Zone)
            .then_some(self.destroyed.zone_end)
            .flatten()
    }

    /// Whether `slot`'s Detonator craft has blown up on a title that plays its end out before the
    /// results.
    pub(crate) fn detonator_ending(&self, slot: usize) -> bool {
        self.detonator_end().is_some()
            && self.world.ships[slot].physics.craft_state != oag_physics::CraftState::Racing
    }

    /// The end this race plays on a destroyed craft, `None` outside Detonator and on a title
    /// that ends at once ([`oag_title::destroyed::DestroyedCraft::detonator_end`]).
    pub(crate) fn detonator_end(&self) -> Option<oag_title::destroyed::DetonatorEnd> {
        (self.world.mode() == Mode::Detonator)
            .then_some(self.destroyed.detonator_end)
            .flatten()
    }

    /// Whether `slot`'s end has run its course: a Zone end to state 6 (`zone-destroy.md`, row
    /// Z9), a Detonator end to the results' time after the blast, any other at once.
    pub(super) fn end_played_out(&self, slot: usize) -> bool {
        let physics = &self.world.ships[slot].physics;
        if self.zone_end().is_some() {
            return oag_physics::damage::in_state_6(physics, false);
        }
        self.detonator_end().is_none_or(|end| {
            let sequence = self.destroy_sequence();
            // State 5 counts down from `dwell_secs`, entered `explosion_secs` after the blast.
            physics.state_timer
                <= sequence.dwell_secs - (end.results_secs - sequence.explosion_secs)
        })
    }

    /// Whether `slot`'s wreck has been taken out of the physics world: its title's state 6
    /// removes the body (`PhysicsWorld_RemoveBody`,
    /// `docs/ghidra/functions/ps3-hdfury-eu/ship-destroy.md`, row 12), so it is no longer
    /// integrated. Pulse's wreck keeps landing and rolling, and the Eliminator's goes on to
    /// state 8 instead of 6.
    pub(super) fn wreck_left_world(&self, slot: usize) -> bool {
        self.destroyed.leaves_world
            && !self.eliminator_route()
            && oag_physics::damage::in_state_6(&self.world.ships[slot].physics, false)
    }

    /// [`SimRace::may_use_pickup`]'s check, for the paths that hold a `RaceSim` alone (a
    /// module's commands): only a racing craft uses a pickup.
    pub(super) fn may_use_pickup(&self, slot: usize) -> bool {
        self.world.ships[slot].physics.craft_state == oag_physics::CraftState::Racing
    }

    /// Every slot's place, as [`oag_race::places`] orders the field: the one ordering the
    /// HUD, the results and a mod's observation read. Everyone is first on a track with
    /// no closed ring.
    pub(super) fn places(&self) -> [u8; oag_gameplay::MAX_SHIPS] {
        let Some(course) = &self.course else {
            return [1; oag_gameplay::MAX_SHIPS];
        };
        let standings: [oag_race::Standing; oag_gameplay::MAX_SHIPS] =
            std::array::from_fn(|slot| self.world.ships[slot].standing);
        oag_race::places(&standings, course)
    }

    /// What one snapshot holds of its own: the struct and the heap of its mutable half. An
    /// estimate, for a budget (`timeline`): the shared half is not in it, and it counts lengths,
    /// not what an allocator rounded them to.
    pub(crate) fn snapshot_bytes(&self) -> usize {
        fn held<T>(items: &[T]) -> usize {
            size_of_val(items)
        }
        fn boxed<T>(item: &Option<Box<T>>) -> usize {
            item.as_ref().map_or(0, |_| size_of::<T>())
        }
        size_of::<Self>()
            + self.pad_distance.iter().map(|v| held(v)).sum::<usize>()
            + self
                .weapon_pad_distance
                .iter()
                .map(|v| held(v))
                .sum::<usize>()
            + held(&self.weapon_pad_refresh_left)
            + held(&self.cues)
            + held(&self.announcements)
            + held(&self.class_announcements)
            + self.autopilots.iter().map(boxed).sum::<usize>()
            + boxed(&self.original_ai)
    }

    /// Whether every field of the constant half is the very allocation `other` holds. The
    /// `Debug` text cannot say this: a copy reads the same.
    #[cfg(test)]
    pub(super) fn shares_constant_half_with(&self, other: &Self) -> bool {
        fn both<T: ?Sized>(a: &Option<Arc<T>>, b: &Option<Arc<T>>) -> bool {
            match (a, b) {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            }
        }
        Arc::ptr_eq(self.collision.fixed(), other.collision.fixed())
            && self.movers.shares_constant_half_with(&other.movers)
            && Arc::ptr_eq(&self.spline, &other.spline)
            && Arc::ptr_eq(&self.racing_line, &other.racing_line)
            && Arc::ptr_eq(&self.ai_order, &other.ai_order)
            && Arc::ptr_eq(&self.routes, &other.routes)
            && Arc::ptr_eq(&self.hull_plans, &other.hull_plans)
            && self.meter_plan == other.meter_plan
            && Arc::ptr_eq(&self.plan_steps, &other.plan_steps)
            && Arc::ptr_eq(&self.ai_pilots, &other.ai_pilots)
            && Arc::ptr_eq(&self.speedup_pads, &other.speedup_pads)
            && Arc::ptr_eq(&self.weapon_pads, &other.weapon_pads)
            && Arc::ptr_eq(&self.weapon_pad_line, &other.weapon_pad_line)
            && Arc::ptr_eq(&self.speed_pad_line, &other.speed_pad_line)
            && Arc::ptr_eq(&self.allowed_weapons, &other.allowed_weapons)
            && Arc::ptr_eq(&self.class, &other.class)
            && both(&self.speed_plan, &other.speed_plan)
            && both(&self.course, &other.course)
            && both(&self.weapons, &other.weapons)
            && both(&self.weapon_ai, &other.weapon_ai)
            && both(&self.original_tables, &other.original_tables)
    }

    /// The mode's damage rules with this race's own weapons switch applied -
    /// what every damage and weapon-hit site asks instead of
    /// `oag_gameplay::damage_rules(mode)` alone, which knows only the mode.
    #[must_use]
    pub fn damage_rules(&self) -> oag_physics::DamageRules {
        oag_physics::DamageRules {
            weapons: self.weapons_on,
            fixed: self.zone_battle_fixed_damage(),
            recovery: self.damage_recovery,
            ..oag_gameplay::damage_rules(self.world.mode())
        }
    }
}
