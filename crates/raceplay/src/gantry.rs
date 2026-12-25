//! The start gantry: loading `321Go_StartFinish.vex`, standing it on the
//! circuit's own mount, and running its authored timeline off the race clock.
//!
//! `docs/rendering/start-gantry.md` has what the asset *does*: one 12.35-second
//! timeline of `Anim Transform` one-shots and a `TEXOFFSET` walk that plays
//! `3`, `2`, `1`, `GO` and then hands the board over to a `FINAL LAP` and a
//! chequered state. What it did not have, for seven passes, was where the thing
//! stands - `TrackStartup.xml`'s slot 8 names the model and carries no
//! transform, and neither does the billboard system that loads it.
//!
//! [`oag_mesh::gantry`] is the half that answers that, off the circuit's own
//! geometry. This is the half that draws it.
//!
//! # The clock starts 92 ticks in, so `GO` lands on the release
//!
//! **Measured against the original** (Time Trial, Talon's Junction,
//! `pulse-psp-usa.chd` in PPSSPP; one screenshot per tick through the countdown,
//! the tick numbered by a breakpoint in `Ship_UpdateCraft`, on four runs that
//! agree). The gantry does not start its timeline when the race starts:
//!
//! - The board is a blank dark-red panel until **tick 132**, when the `3`
//!   first reads white; `2` follows at tick 178 and `1` at tick 222 - spacing 46
//!   and 44 ticks, the asset's own 45.
//! - The board turns **green and shows `GO` on tick 273**, one tick after the
//!   thrust gate opens at [`oag_race::COUNTDOWN_TICKS`] = 272, and the HUD's
//!   clocks start on that same release ([`oag_race::race_clock_ticks`]).
//!
//! **The 92 comes from the green step**, the one sharp edge: the asset's `u`
//! step at frame 181 lands on tick 273, so frame 0 is tick 92 -
//! [`CLOCK_START_TICK`], which is `272 - 180`. The digit windows are softer and
//! bracket it: their midpoints (ticks 152, 197, 242) against the asset's lit
//! windows put frame 0 at about 85, and against the texel-row windows at about
//! 96, so the digits may be up to ~7 ticks off in either direction; only the
//! `GO` handover is pinned to a tick. **Measured on Pulse only** - see
//! [`clock`] for what every other title gets: Pulse's rule on its own `GO` edge.
//!
//! This **retires** the earlier reading of this module and of
//! `docs/rendering/start-gantry.md`, which drove the gantry off `world.tick / 60`
//! from tick 0 on the argument that the timeline and the countdown "share a
//! zero", and so drew `GO` about 1.5 s before the craft could move (a
//! noticeable delay after `GO`). They do not share a zero:
//! `g_ingame->0x40`, the clock that argument leaned on, is not reset by a
//! restart (it read 41.9 s and 77.0 s at the start of two captures) and is not
//! what this timeline rides. Nothing else on the track moves - the scenery's own
//! animation is still `world.tick / 60`, and is not touched.
//!
//! # After the release: the race manager's windows
//!
//! The asset's timeline keeps going after the countdown: the `Board` dressing
//! teleports in at frame 350, the `FINAL LAP` board at 560 and the chequered
//! one at 740. **What picks between them is read from `BOOT.BIN`**
//! (`docs/ghidra/functions/psp-pulse-usa/gantry-clock.md`, confidence 85):
//! `RaceManager_Update` (`0x08829778`) holds the gantry's time in a window
//! chosen by the player's crossing count, resetting it to the window's start
//! whenever it reads outside - `[3.2, 5.5)` before the first crossing (`GO`
//! strobing, [`clock::PULSE_PRE_LAP_WINDOW`]), then `[6.0, 9.0)`, `[9.5,
//! 12.0)` on the lap before the last and `[12.4, 13.3)` on the last
//! ([`board::PULSE_LAP_WINDOWS`]). HD's race manager runs the same law with
//! its own numbers. This replaces the chosen `GO` loop over frames 216..349,
//! and the stop at [`CLOCK_LIMIT`], which now holds only on a clock with no
//! windows (every title that inherits Pulse's rule unread).
//!
//! **Measured against the original** (PPSSPP, Talon's Junction,
//! craft stationary, about 21 s of race clock): the board shows a strobing `GO`
//! throughout. It never replays `3 2 1`, the panel never leaves the aperture,
//! and the `Board` dressing never arrives - the pre-lap window, which ends at
//! frame 330, twenty frames before the `Board` teleport.

mod board;
mod clock;
#[cfg(feature = "view")]
mod placed;

pub use board::{
    BoardTracker, BoardWindow, HD_BETWEEN_LAPS_WINDOW, HD_CHEQUERED_WINDOW,
    HD_FINAL_LAP_AHEAD_WINDOW, HD_LAP_WINDOWS, LapWindows, PULSE_LAP_WINDOWS, PanelCull,
    WindowEntry, panel_cull,
};
pub use clock::{
    Clock, GoEdge, HD_PRE_LAP_WINDOW, PULSE_PRE_LAP_WINDOW, ReleaseWindow, SEARCH_FRAMES, go_edge,
};

#[cfg(feature = "view")]
pub use placed::place_card;
#[cfg(feature = "view")]
pub use placed::{CardTimeline, ClockRule, Placed, load_with_blob, place};
#[cfg(feature = "view")]
pub(crate) use placed::{Gantry, unlit};

use super::Race;
use anyhow::Context as _;

/// The gantry model's file, as the circuit of `track` asks for it in slot 8 of its
/// `trackstartup.xml`, or `None` where it asks for none. A manifest or a model that does not
/// read is an error.
pub fn card_model(
    archives: &mut oag_assets::Archives,
    track: &str,
) -> anyhow::Result<Option<Vec<u8>>> {
    let Some(cut) = track.rfind(['/', '\\']) else {
        return Ok(None);
    };
    let name = format!("{}/trackstartup.xml", &track[..cut]);
    let blob = archives
        .read_name(&name)
        .with_context(|| format!("{name} does not read"))?;
    let manifest = oag_tables::trackstartup::TrackStartup::parse(&String::from_utf8_lossy(&blob));
    let Some(model) = manifest.billboard(8).and_then(|slot| slot.location()) else {
        return Ok(None);
    };
    Ok(Some(read_named(archives, model)?.1))
}

/// The entry `name` asks for, under whichever of the spellings a manifest writes it has, and
/// the spelling that answered.
pub(crate) fn read_named(
    archives: &mut oag_assets::Archives,
    name: &str,
) -> anyhow::Result<(String, Vec<u8>)> {
    let trimmed = name.trim_start_matches(['/', '\\']);
    let mut error = None;
    for candidate in [name, &trimmed.replace('/', "\\"), trimmed] {
        match archives.read_name(candidate) {
            Ok(blob) => return Ok((candidate.to_string(), blob)),
            Err(e) => error = error.or(Some(e)),
        }
    }
    Err(error.map_or_else(|| anyhow::anyhow!("{name} is in no archive"), Into::into))
}

/// Where the gantry's authored timeline is held, in seconds.
///
/// **The frame is authored; stopping there is this project's decision**, and
/// it applies only to a clock with no race-manager windows ([`Clock::laps`]):
/// every title that inherits Pulse's rule without its own race code read.
/// `docs/rendering/start-gantry.md`'s timeline table has frame 560/561
/// (9.333 s) as `Final_Lap`'s first key, so this is the last frame before the
/// first state such a title has no trigger for. Holding rather than looping is
/// what makes the gantry sit in its post-countdown idle - `Board`, `Text` and
/// `Arrow` in place, the digit panel already teleported out of the aperture -
/// for the rest of the race, which is the state the asset itself holds from
/// 7.25 s to 9.333 s.
pub const CLOCK_LIMIT: f32 = 559.0 / 60.0;

/// The tick the gantry's authored timeline starts on: frame 0 of `3`, `2`, `1`,
/// `GO`.
///
/// **Measured, ~3 ticks of uncertainty**: see the module doc for the capture.
/// Written as `COUNTDOWN_TICKS - 180` because 180 is the authored frame just
/// before the `u` step that hands the board from the digits to `GO`, and the
/// measured green step falls one tick after the release; the measurement is the
/// 92, the subtraction is only how it is spelled.
pub const CLOCK_START_TICK: u64 = oag_race::COUNTDOWN_TICKS - 180;

/// `seconds` on a gantry clock held over `span`: straight through until its
/// end, then round the span forever: what [`Clock::inherited`] holds a
/// title's `GO` on.
#[must_use]
pub fn held_within(seconds: f32, (from, to): (f32, f32)) -> f32 {
    if seconds < to {
        seconds
    } else {
        from + (seconds - from) % (to - from)
    }
}

/// The gantry's own clock in seconds at race tick `tick`: zero until
/// `start_tick`, then the asset's timeline at 60 frames a second.
///
/// **`start_tick` is [`CLOCK_START_TICK`] on Pulse - measured - and, on every
/// other title, the tick [`Clock::inherited`] derives from that title's own
/// `GO` edge: Pulse's rule - measured on HD, unmeasured
/// elsewhere.** Pulse's and HD's countdowns were captured; HD's and 2048's gantry files are different timelines (2048's own
/// `GO` slides in at frame 200, not 181), so the literal 92 is not copied, the
/// rule is. A title whose edge cannot be found keeps `0` - chosen, not
/// measured. [`Gantry::write`] clamps it at [`CLOCK_LIMIT`].
#[must_use]
pub fn clock_seconds(start_tick: u64, tick: u64) -> f32 {
    tick.saturating_sub(start_tick) as f32 / 60.0
}

/// `clock`'s time at this tick of `race`: [`Clock::seconds`] before the player's
/// first line crossing, then the race-manager window the lap picks
/// ([`BoardWindow::of`]), entered on the crossing that picked it. A draw between
/// ticks reads it a share of the last tick's step back ([`drawn_clock`]).
pub fn race_clock(clock: &Clock, tracker: &std::cell::Cell<BoardTracker>, race: &Race) -> f32 {
    let tick = race.core.sim.world.tick;
    let standing = race.core.player_standing();
    let Some(laps) = clock.laps else {
        return drawn_clock(clock, None, race, tick);
    };
    let window = BoardWindow::of(standing, race.core.sim.world.laps_target(), &laps);
    let mut state = tracker.get();
    let entry = state.observe(tick, window, standing.lap_start_tick);
    tracker.set(state);
    drawn_clock(clock, entry, race, tick)
}

/// The clock at `tick`, drawn `alpha` of the way from the tick before it: the clock's
/// whole-tick value, unless a draw sits between two ticks and the clock ran straight on
/// across them. A reset of a window's loop, a window entered on the crossing, and a held
/// clock are no step of one tick, so they draw the tick's value (`1.0`, a capture and a
/// paused frame draw it too).
pub(crate) fn drawn_clock(
    clock: &Clock,
    entry: Option<WindowEntry>,
    race: &Race,
    tick: u64,
) -> f32 {
    let now = clock.seconds_in(tick, entry);
    // Only a build that draws has draws between two ticks.
    #[cfg(feature = "view")]
    let alpha = race.world_alpha();
    #[cfg(not(feature = "view"))]
    let alpha: Option<f32> = {
        let _ = race;
        None
    };
    let Some(alpha) = alpha else {
        return now;
    };
    let before = clock.seconds_in(tick - 1, entry);
    let step = now - before;
    if step > 0.0 && step <= 1.5 / 60.0 {
        now - step * (1.0 - alpha)
    } else {
        now
    }
}
