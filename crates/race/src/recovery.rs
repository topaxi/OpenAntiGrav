//! The tunables that decide when a craft is lost and what happens next: the
//! respawn cooldown, the two rescue envelopes, and the stall.
//!
//! Split out of `race.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py`; a move, with no behaviour change. They sit
//! together because they are one mechanism read from three angles - `off the
//! track`, `not moving`, and `put it back` - and `oag_game`'s
//! `race/respawn.rs` and `race/field.rs` are what consume all eight.
//!
//! Moved out of `oag-game` into this crate on 2026-09-09: eight `f32`/`u32`
//! constants with no renderer, audio or input contact at all, so they belong
//! with the race rules rather than above the composition root.
//!
//! Each carries its own evidence, as it did in `race.rs`. What is authored and
//! what is this project's is stated per constant; nothing here was renamed or
//! renumbered by the move.

/// Ticks a `Reset` contact is ignored for after a respawn.
///
/// Half a second at 60 Hz. The recovery pose puts the ship on the racing line at
/// hover height, so it should be clear of any trigger immediately - this exists
/// because "should" is an assumption about shipped data, not a property of the
/// code, and the failure it guards is a race that freezes in a respawn loop with
/// no symptom.
pub const RESPAWN_COOLDOWN_TICKS: u32 = 30;

/// Consecutive respawns after which respawning stops and says so.
///
/// A ship that needs five recoveries without ever getting clear is not being
/// recovered, and a visible complaint beats an invisible freeze.
pub const RESPAWN_GIVE_UP: u32 = 5;

/// How far an opponent may drift from the sample its own driver believes it is
/// on before it counts as lost, in multiples of the track's widest half-width.
///
/// # Invented, and the reason it is not the reset volumes
///
/// A `Reset` contact is authored geometry and it is what recovers a craft that
/// falls through the floor. It does **not** recover a craft that leaves the
/// circuit sideways into open space: measured on the disc's twelve circuits, a
/// lone opponent that came off receded from the track at racing speed for the
/// rest of the race - eight thousand units in fifty seconds - and touched no
/// reset volume at any point, because there is none out there to touch. Seven
/// of the twelve never completed a lap for that reason alone.
///
/// So this is a second, invented trigger, and it is deliberately keyed on the
/// *driver's* index rather than on a global search of the sample table: it
/// costs one distance instead of four thousand per craft per tick, and it
/// measures the thing that actually went wrong, which is that the craft and the
/// driver's idea of where it is have come apart. See
/// [ADR-0006](../../docs/architecture/adr/0006-no-copyrighted-content.md) - it
/// is ours, not the original's, and nothing in the RE tree describes what the
/// original does here.
///
/// Eight half-widths is wide enough that a leap, a barrel roll off a crest or a
/// shove into a wall does not trip it, and the failure it catches overshoots it
/// by two orders of magnitude within seconds.
pub const RESCUE_HALF_WIDTHS: f32 = 8.0;

/// How far **below** its own line an opponent may drive, on the ground, before
/// it counts as lost - on a different road under the circuit.
///
/// **Ours, chosen, not measured against the original**, and nothing in the RE
/// tree says what the original does with such a craft. The racing line sits a
/// hover height above its own road, so a craft whose hover probes are touching
/// a surface well beneath the line is on another one: on `05_Track` forward, a
/// craft that falls short of the first jump (line samples 162-210) lands in a
/// pit 30-80 units under the upper road and drives it to a dead end at samples
/// 586-614, where it creeps along the end wall at 1-3 units/s with the
/// throttle full. It is 33-50 units from its line point there, far inside
/// [`RESCUE_HALF_WIDTHS`], too fast for [`STALL_SPEED`], and no authored `Reset`
/// volume reaches the pit floor. Shares [`RESCUE_TICKS`] with the distance
/// trigger. Measured before it was chosen: see `docs/gameplay/ai.md`, "de
/// Konstruct Black: the first jump is a magstrip".
pub const BENEATH_LINE: f32 = 15.0;

/// How long an opponent has to stay that far away before it is put back.
///
/// A second and a half at 60 Hz. **The dwell matters more than the distance**:
/// airborne over a gap is briefly indistinguishable from gone, and the two are
/// told apart by whether the craft comes back.
pub const RESCUE_TICKS: u32 = 90;

/// How far the *player* may get from the nearest spline sample before they count
/// as off the track, in multiples of the circuit's widest half-width.
///
/// # Not [`RESCUE_HALF_WIDTHS`], and the numbers differ because the measurements do
///
/// That constant measures an opponent against the sample its own driver *believes*
/// it is on, which inflates from along-track drift as well as from leaving, so it
/// has to be loose. Nobody steers the player's craft, so this measures the true
/// distance to the nearest sample - a much tighter quantity, and a much smaller
/// multiple.
///
/// **Measured before it was chosen**, one autopiloted craft alone on ten of the
/// disc's circuits at ace, 6,000 ticks each, recording the peak distance of every
/// excursion the craft *came back* from:
///
/// | circuit | widest half-width | peak returned from |
/// | --- | --- | --- |
/// | 07 | 49.1 | 33.7 (**0.69x**) |
/// | 01 | 33.2 | 24.7 (0.74x) |
/// | 16 | 57.0 | 26.0 (0.46x) |
/// | 06 | 70.3 | 24.3 (0.35x) |
/// | 14 | 73.3 | 22.8 (0.31x) |
/// | 04 | 61.6 | 20.9 (0.34x) |
/// | 03, 09, 13 | 79.0, 51.8, 70.0 | never left at all |
///
/// **No healthy craft reached three quarters of one half-width**, jumps included:
/// a circuit's racing line runs *through* its authored jump, so a craft in the air
/// over one is near the spline rather than far from it - 13, the circuit with the
/// jump, peaks at 13.7 units. Two half-widths is therefore between 2.7x and 5.8x
/// the worst healthy excursion, on every circuit measured.
///
/// The failure this exists for is in the same measurement: on `05_Track` the craft
/// passed 20 units at tick 591 and never came back, reaching **7,983 units** with
/// nothing to recover it. It took 91 ticks to go from one half-width out to four,
/// so a craft crossing this threshold is already committed to leaving rather than
/// passing through it.
///
/// **And the authored `Reset` volumes cannot be the answer**, which was assumed
/// rather than checked until this landed: `06_Track`, `14_Track` and `16_Track` -
/// including the default circuit, and including the one the failure was reported
/// on - author **no `Reset` geometry at all**, in either direction. See
/// `crates/raceplay/tests/off_track_rescue_ground_truth.rs`.
///
/// It also sits just inside the one number in this crate that already means "too
/// far off the spline to be trusted": `visibility::OFF_TRACK_HALF_WIDTHS`, three
/// half-widths, past which the culling stops believing the craft's own section id.
/// A craft this recovers was already somewhere the partition was not drawn around.
///
/// Ours, not the original's, exactly as [`RESCUE_HALF_WIDTHS`] is.
pub const PLAYER_RESCUE_HALF_WIDTHS: f32 = 2.0;

/// How slowly a craft has to be moving to count as stopped, in units per second.
///
/// # Invented, like [`RESCUE_HALF_WIDTHS`], and measured before it was chosen
///
/// [`RESCUE_HALF_WIDTHS`] catches a craft that has *left* the circuit. It cannot
/// catch one that is still on it and going nowhere: a craft beached against the
/// scenery is a few units from the line its driver is steering along, which is
/// exactly where a craft that is driving well also is.
///
/// **One unit per second separates the two cleanly, and the separation is not a
/// margin - it is total.** Measured over the disc's twelve circuits at all four
/// difficulties, a lone opponent driving with the throttle down, counting the
/// longest unbroken run below each of several speeds:
///
/// | cell | longest run under 1 | longest run under 5 |
/// | --- | --- | --- |
/// | novice `05_Track` | **1,215** | 3,634 |
/// | novice `07_Track` | **266** | 698 |
/// | skilled `07_Track` | **0** | 267 |
/// | every other cell | **0** | 3-11 |
///
/// The two beachings are the only cells that spend *any* consecutive time below
/// one unit per second. The five-unit column is what makes the choice: it would
/// also catch skilled `07_Track`, which is a craft crawling through a slow
/// section and recovering by itself in four and a half seconds, and rescuing that
/// one would cost a clean lap on a circuit that currently manages one. The
/// three-to-eleven-tick runs in the last row are the standing start.
///
/// The other half of the gate is that the craft is **asking** to move -
/// `ShipState::thrust` above zero - which is what tells a beached craft from one
/// held on the grid before the lights or coasting after it has finished. Measured
/// on the same runs: the throttle reads a full 100 on every tick of both real
/// beachings, so the gate holds continuously through the thing it has to catch.
pub const STALL_SPEED: f32 = 1.0;

/// How long a craft has to stay stopped before it is put back.
///
/// Two seconds at 60 Hz, and the room either side of it is wide: no healthy craft
/// in the measurement above spends a *single* consecutive tick below
/// [`STALL_SPEED`], and the shorter of the two real beachings lasts 266. So this
/// is not a fitted threshold - it is two seconds because two seconds is long
/// enough that a player watching would already call the craft stuck, and there is
/// no evidence pulling it either way.
pub const STALL_TICKS: u32 = 120;

/// How far a craft that is asking to move has to get, in world units, to count as going
/// somewhere: about two hull lengths, which the slowest racing craft covers in half a second.
///
/// [`STALL_SPEED`] misses a craft pinned against the scenery that shuffles at two units
/// per second or is nudged by a neighbour: each twitch starts its two seconds again.
/// **Ours, chosen, not measured.**
pub const PINNED_RADIUS: f32 = 15.0;

/// How long a craft the scenery is touching may ask to move without getting [`PINNED_RADIUS`] away before it is put
/// back: four seconds. Over every circuit's Novice fields, stays of 1.5 to 4 seconds thin out
/// steeply, craft that free themselves, and from four seconds on they do not, craft that
/// never do (`docs/gameplay/ai.md`, "A craft pinned in one place"). **Ours, chosen from
/// that census.**
pub const PINNED_TICKS: u32 = 240;

/// Seconds a craft may go without any hover probe touching before it is reset.
///
/// **The original's, read and measured (2026-09-29).** `FUN_088418e0`, the
/// per-craft race update, calls `Ship_SetState(craft, 3)` - the same reset state
/// a `Reset` contact enters - when `*(craft+0x94)+0x284 > 4.0` and the craft is
/// not wrecked (`craft+0x860 & 0x1000` clear), at `0x08841d30`. Nothing gates
/// it on the player/AI flag, so it applies to every craft. `+0x284` is the
/// airborne clock `Ship_UpdateCraft` keeps (`0x08849e08` zeroes it on a tick any
/// probe touched, `0x08849e28` adds `dt` otherwise), which this project already
/// carries as `oag_physics::ShipState::time_airborne`.
///
/// Measured in PPSSPP on `01_Track` (Basilico Black, reached with the dev-unlock
/// byte): a craft coasted off the lip at samples 31-42 at 20 u/s landed
/// upside down on the floor below, its probes pointing at the sky; the clock ran
/// from the tick it left the deck, read 3.99 on the tick before, and the craft
/// was relocated upright on the tick it passed 4.0. See
/// `docs/gameplay/leaving-the-track.md`. Confidence **90**.
pub const AIRBORNE_RESET_SECONDS: f32 = 4.0;

/// The most shield a person's craft pays for entering the reset state:
/// `min(5, shield - 1)` (`Ship_SetState` arm 3, `0x08844100`). Confidence **84**
/// (`docs/ghidra/functions/psp-pulse-usa/shield.md`).
pub const RESET_SHIELD_CHARGE: f32 = 5.0;

/// How far from its located spline record a craft may be before the distance
/// dwell starts counting, in units.
///
/// **The original's, read (decompile).** `FUN_088418e0` accumulates `dt` into
/// `craft+0x788` while `|body.pos - craft+0xaf0|^2 > 40000` and zeroes it
/// otherwise; `craft+0xaf0` is the `SplinePt` record `AiTrack_LocatePosition`
/// keeps for the craft. Skipped for a wrecked craft (`craft+0x860 & 0x1000`) and
/// applied to every craft, person or AI. Confidence **80**
/// (`docs/ghidra/functions/psp-pulse-usa/shield.md`, "State 3 is the reset").
/// Titles that have not read their own inherit it.
pub const DISTANCE_RESET_UNITS: f32 = 200.0;

/// How many ticks the craft has to stay beyond [`DISTANCE_RESET_UNITS`] before
/// the reset state is entered: the original's `craft+0x788 > 0.5` at
/// `0x08841cec`, half a second at 60 Hz.
///
/// An integer count rather than a sum of `dt`: `> 0.5` over thirty `1/60` steps
/// is a coin flip in `f32`, so the tick count is the exact form of "half a second
/// of ticks" (the thirtieth tick fires, the twenty-ninth does not).
pub const DISTANCE_RESET_TICKS: u32 = 30;

/// One way a craft is put back, and the two gates every way shares.
///
/// The values are a race's own: a title's table supplies the enables
/// (`oag_title::recovery::ResetEnables`), and a mod may hold or arm a row for a race.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Trigger {
    /// Whether the trigger can fire at all. The dwell counters behind it keep counting
    /// when it is off, so arming it later does not bank or lose time.
    pub enabled: bool,
    /// Whether it is held back while [`ResetTriggers::cooldown_ticks`] runs after a
    /// respawn.
    pub cooldown_gated: bool,
    /// Whether it is held back once respawning has given up on the craft
    /// ([`RESPAWN_GIVE_UP`]).
    pub give_up_gated: bool,
}

impl Trigger {
    /// On, held back by both gates.
    pub const GATED: Self = Self {
        enabled: true,
        cooldown_gated: true,
        give_up_gated: true,
    };

    /// Whether the trigger may fire for a craft with `cooldown` ticks left and respawning
    /// `given_up` on it: the one place the gates are read.
    #[must_use]
    pub const fn armed(self, cooldown: u32, given_up: bool) -> bool {
        self.enabled
            && (!self.cooldown_gated || cooldown == 0)
            && (!self.give_up_gated || !given_up)
    }

    /// The same row with `enabled` set.
    #[must_use]
    pub const fn enabled(self, enabled: bool) -> Self {
        Self { enabled, ..self }
    }
}

/// Every way a craft is put back in one race: which triggers are on, which gates hold each,
/// and the numbers they fire on. Pulse's values are [`Self::PULSE`]; each number's evidence
/// is on the constant it is built from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResetTriggers {
    /// An authored `Reset` volume was touched.
    pub reset_zone: Trigger,
    /// No hover probe has touched anything for [`Self::airborne_seconds`]. The original
    /// does not hold it back for the cooldown, so neither does this row.
    pub airborne: Trigger,
    /// Beyond [`Self::distance_units`] of the located spline sample for
    /// [`Self::distance_ticks`].
    pub distance: Trigger,
    /// The collision cage sent the craft to its reset state. Neither gate applies.
    pub cage: Trigger,
    /// An opponent on a road [`Self::beneath_line`] under its line for
    /// [`Self::beneath_ticks`].
    pub beneath: Trigger,
    /// An opponent stopped while asking to move: under [`Self::stall_speed`] for
    /// [`Self::stall_ticks`], or within [`Self::pinned_radius`] of one place for
    /// [`Self::pinned_ticks`].
    pub stalled: Trigger,
    /// [`AIRBORNE_RESET_SECONDS`].
    pub airborne_seconds: f32,
    /// [`DISTANCE_RESET_UNITS`].
    pub distance_units: f32,
    /// [`DISTANCE_RESET_TICKS`].
    pub distance_ticks: u32,
    /// Seconds in the air before [`Self::distance`] may fire at all; `None` lets it fire on the
    /// ground too.
    pub distance_waits_for: Option<f32>,
    /// Seconds in the air after which [`Self::airborne`] also fires on a craft upside down over
    /// its road; `None` never.
    pub upside_down_after: Option<f32>,
    /// [`BENEATH_LINE`].
    pub beneath_line: f32,
    /// [`RESCUE_TICKS`].
    pub beneath_ticks: u32,
    /// [`STALL_SPEED`].
    pub stall_speed: f32,
    /// [`STALL_TICKS`].
    pub stall_ticks: u32,
    /// [`PINNED_RADIUS`].
    pub pinned_radius: f32,
    /// [`PINNED_TICKS`].
    pub pinned_ticks: u32,
    /// The most shield a person's craft pays for the reset state, [`RESET_SHIELD_CHARGE`].
    pub shield_charge: f32,
    /// Ticks the cooldown-gated triggers are held back after a respawn,
    /// [`RESPAWN_COOLDOWN_TICKS`].
    pub cooldown_ticks: u32,
}

impl ResetTriggers {
    /// Pulse's table, every trigger on.
    pub const PULSE: Self = Self {
        reset_zone: Trigger::GATED,
        airborne: Trigger {
            cooldown_gated: false,
            ..Trigger::GATED
        },
        distance: Trigger::GATED,
        cage: Trigger {
            enabled: true,
            cooldown_gated: false,
            give_up_gated: false,
        },
        beneath: Trigger::GATED,
        stalled: Trigger::GATED,
        airborne_seconds: AIRBORNE_RESET_SECONDS,
        distance_units: DISTANCE_RESET_UNITS,
        distance_ticks: DISTANCE_RESET_TICKS,
        distance_waits_for: None,
        upside_down_after: None,
        beneath_line: BENEATH_LINE,
        beneath_ticks: RESCUE_TICKS,
        stall_speed: STALL_SPEED,
        stall_ticks: STALL_TICKS,
        pinned_radius: PINNED_RADIUS,
        pinned_ticks: PINNED_TICKS,
        shield_charge: RESET_SHIELD_CHARGE,
        cooldown_ticks: RESPAWN_COOLDOWN_TICKS,
    };
}
