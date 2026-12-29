//! A cue as a timeline: which waveform starts when, and at what pan angle.
//!
//! [`Bank::cue_sounds`](super::Bank::cue_sounds) and
//! [`Bank::cue_tree_sounds`](super::Bank::cue_tree_sounds) give a flat set of
//! waveforms. That suits `.COLLISIONS`' fifteen takes of one event, not a cue
//! whose grains are a **sequence**: Pulse's `zone_5` reaches three words
//! (`ZONE`, the number, `CLEAR`), and playing one at random is what a player
//! hears as "clear" or "zone" alone.
//!
//! # What the command list does
//!
//! Read from `Scream_StartSound` (`0x0898f864`), `Scream_StepCommandList`
//! (`0x0898efd8`) and the per-tick stepper `0x0898db80` in Pulse's `BOOT.BIN`,
//! see `docs/formats/psp-audio.md`:
//!
//! - A command is `{ u8 opcode, u24 operand, u32 delay }`. The **second word is
//!   the delay before the command's own execution**, counted from the previous
//!   command's (from the cue's start for the first). After a command the
//!   stepper loads `handler + 0x48` with the *next* command's second word; the
//!   per-tick stepper decrements it per master tick and runs commands while it
//!   is below one, so a delay of zero runs in the same tick.
//! - `0x01`/`0x09` key a waveform on. The descriptor's `+0x04` is the voice's
//!   pan angle in degrees ([`Grain::angle`]).
//! - `0x05` starts a **child cue in parallel**: the child runs from its own
//!   tick zero and the parent's next delay counts from this command. Both
//!   handlers return zero, so no extra wait is added.
//! - `0x19` is an **alternate group**: operand byte 0 is the alternate count
//!   `N`, byte 1 the stride `S` (commands per alternate). The handler adds
//!   `pick * S` to the program counter, arms the repeat mechanism for `S`
//!   commands, then skips `(N - pick - 1) * S`. One block runs and **whatever
//!   follows the group runs after it**: a choice in the middle of a timeline.
//!   The pick is the caller's draw ([`Bank::cue_timeline_with`]);
//!   [`Timeline::groups`] lists the groups met.
//! - `0x2b` **ends the list**: the handler sets the program counter to the last
//!   command, so the stepper's increment runs off the end.
//! - `0x1b` is a **random pitch bend** and returns zero. It applies to every
//!   later key-on (and later children) through each descriptor's bend range
//!   ([`Sound::bend_down`](super::Sound::bend_down)); the draw is the caller's.
//!   Recorded in [`Timeline::bends`] and [`Grain::bend`].
//! - `0x14` is a no-op and `0x1e`/`0x1f`/`0x20`/`0x21` write a register byte;
//!   all return zero. With no guard (`0x22`) or parameter sentinel to read a
//!   register they change nothing reported here. Recorded in
//!   [`Timeline::passed`].
//! - `0x24` is a **goto** and `0x23` its **marker**, walked only when asked
//!   ([`WalkModel::goto_markers`]). The goto scans its cue's commands from the
//!   first for a marker whose operand byte 1 equals its own and runs on from
//!   there; the marker is a no-op returning zero. No marker is an error that
//!   ends the cue, and a ninth goto within one tick is refused. Read on both
//!   binaries (`Scream_DoGrainGoto` on HD, `Scream_OpGoto` on Pulse's).
//! - Wipeout 2048's handlers (the Vita build, [`WalkModel::vita`]) differ in
//!   one place and add one: its marker id is the operand's **low** byte
//!   (`FUN_8134fc58`), and `0x2e` is a **random marker goto** over the ids
//!   `byte0..=byte1` of its parameter record (mode `0`: uniform, no history),
//!   walked as an alternate group. Its `0x1b` re-pitches the voices its handler
//!   already keyed, as HD's does, and reaches no child; its `0x04` starts a
//!   modulator ([`Timeline::modulators`]). Its `0x29` (key off) is read but not
//!   modelled, so it stays in [`Timeline::unread`].
//! - HD's race cues ([`WalkModel::cue_variables`]) read their operand bytes one
//!   place over and guard on four cue variables the caller supplies: `0x22`
//!   skips the next command on a variable, `0x1e`/`0x20` write one, `0x25` is a
//!   random goto over marker ids `a..=b` (walked as an alternate group) and
//!   `0x18` ends the cue; see `docs/ghidra/functions/ps3-hdfury-eu/cue-variables.md`.
//! - `0x1a` is a **random wait** that delays the commands after it. With
//!   [`WalkModel::tail_waits`] one that no key-on or child follows is passed
//!   (it delays nothing audible); with [`WalkModel::zero_waits`] one whose
//!   operand is zero is passed (`rand16 % 1` adds nothing); any other is
//!   unread.
//! - Every other opcode is reported in [`Timeline::unread`], not skipped
//!   silently: `0x1a` adds a random wait, `0x08` replaces the voice's playback
//!   state, `0x04` starts an LFO outside 2048's walk. A timeline that met any is not the whole cue.
//!
//! # The tick
//!
//! One master tick is [`TICKS_PER_SECOND`] on the PSP build: `Audio_OutputThread`
//! runs it three times per two 256-frame mixer grains at 44,100 Hz, and a live
//! count agreed (257.7, 259.7 and 258.3 ticks per emulated second over three
//! 6 s windows). **The tick belongs to a build, not a byte order**: HD's PS3
//! build runs 240 Hz, PS2 and Vita are not measured. The caller decides the
//! build from the title's data (`oag_title::SequenceTick`).

use super::child::{CHILD_INDEX_AT, CHILD_RECORD_LEN, MAX_CHILD_DEPTH};
use super::modulator::Record as ModulatorRecord;
use super::{Bank, COMMAND_LEN, Cue, Sound};

/// Master ticks per second of the PSP's SCREAM, `44100 * 3 / 512`.
pub const TICKS_PER_SECOND: f64 = 44_100.0 * 3.0 / 512.0;

/// The opcode that starts a child cue in parallel.
const PLAY_CHILD: u8 = 0x05;
/// The opcode that chooses one block of commands out of several.
const ALTERNATE: u8 = 0x19;
/// 2048's alternate group (`FUN_8134f1b4`, logs "Random Play Ex"): the operand is an offset into
/// the parameter block of a record `[count, stride, mode, history]`, then as [`ALTERNATE`].
const RANDOM_PLAY: u8 = 0x30;
/// The opcode that sets a random pitch bend.
const RANDOM_BEND: u8 = 0x1b;
/// The opcode that starts a modulator, walked only under [`WalkModel::vita`].
const MODULATOR: u8 = 0x04;
/// The opcode that ends the command list.
const END: u8 = 0x2b;
/// The opcode that jumps to a marker of the same cue.
const GOTO: u8 = 0x24;
/// The opcode a goto lands on; a no-op.
const MARKER: u8 = 0x23;
/// Gotos one tick may run before `Scream_DoGrainGoto` refuses (its depth guard).
const MAX_GOTOS_PER_TICK: u32 = 8;
/// The opcode that waits a random time before the next command.
const RANDOM_WAIT: u8 = 0x1a;
/// Wipeout 2048's random marker goto (`FUN_8134fe5c`, "Goto Random Marker Ex").
const RANDOM_GOTO: u8 = 0x2e;
/// The opcode that skips the next command unless a variable holds
/// (`Scream_OpGuard`), walked only under [`WalkModel::globals`].
const GUARD: u8 = 0x22;
/// The opcode that sets a cue variable (`Scream_DoGrainSetVar`).
const SET_VARIABLE: u8 = 0x1e;
/// The opcode that adds one to a cue variable (`Scream_DoGrainIncVar`).
const INCREMENT_VARIABLE: u8 = 0x20;
/// HD's random marker goto (`Scream_DoGrainGotoRandom`).
const HD_RANDOM_GOTO: u8 = 0x25;
/// HD's stop (`Scream_DoGrainStop`): the cue ends.
const HD_STOP: u8 = 0x18;
/// The opcode that hands the voice to a child cue (`Scream_OpPlayChild`'s
/// sibling that replaces the playback state), walked as a child only under
/// [`WalkModel::globals`]; see [`WalkModel::globals`].
const REPLACE_WITH_CHILD: u8 = 0x08;
/// How many runtime globals the guard can name: the 32-byte table at
/// `0x08ac3247 + 1 ..= + 32` of Pulse's `BOOT.BIN`, written by
/// `Sound_PlayNamedInSlot`'s two last arguments.
pub const GLOBAL_SLOTS: usize = 32;
/// Opcodes that return zero and change nothing this walk reports.
const PASS_THROUGH: [u8; 5] = [0x14, 0x1e, 0x1f, 0x20, 0x21];

/// Offset of a child record's angle word, added to the child's voice angle.
const CHILD_ANGLE_AT: usize = 0x04;

/// The most alternate combinations [`Bank::cue_timelines`] will enumerate.
pub const MAX_COMBINATIONS: usize = 64;

/// Steps one walk may take, so a hostile command table terminates.
const MAX_STEPS: usize = 4096;

/// Which opcodes beyond the always-modelled set a walk follows.
///
/// The default is the walk every caller had before HD's tick was measured, so a
/// title opts in rather than having its cue census move.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WalkModel {
    /// Follow `0x24` to its `0x23` marker within the cue, instead of reporting
    /// both as unread.
    pub goto_markers: bool,
    /// Read a `0x19` alternate group's operand the way HD's handler does: the
    /// count is operand byte 0 (`word >> 16`) rather than the low byte, so
    /// `19 07 02 00` is seven alternates of two commands. Pulse and Pure keep
    /// the count in the low byte (`docs/formats/psp-audio.md`, "Which of a
    /// cue's waveforms sounds"). Off by default so a title opts in per cue
    /// family it has measured.
    pub hd_alternates: bool,
    /// The runtime globals a `0x22` guard may read, `globals[slot - 1]` for slot
    /// `1..=`[`GLOBAL_SLOTS`]; `None` leaves the guard unread, as every caller
    /// had it.
    ///
    /// A guard operand is `[variable, mode, immediate]`, all signed. A
    /// **negative** variable `v` reads global slot `-v` (`0x08ac3247 - v`); a
    /// non-negative one reads the handler's own parameter byte, zero here
    /// (`Sound_PlayNamedInSlot` supplies none). Mode 0 skips the next command
    /// when `immediate <= variable`, mode 1 when `variable != immediate`, mode
    /// 2 when `variable <= immediate`, any other mode never; a skip is `pc += 1`
    /// on top of the stepper's own, so the skipped command's delay is not added
    /// (`docs/ghidra/functions/psp-pulse-usa/sound.md`, `Scream_OpGuard`).
    ///
    /// Setting this also walks opcode `0x08` as a child (the same record as
    /// `0x05`), which `FRONT_END_VO.bnk`'s `TRTX_NAME` selects its circuit
    /// cue with. A guard naming a slot outside the table is reported unread.
    pub globals: Option<[i8; GLOBAL_SLOTS]>,
    /// The four parameter bytes a non-negative guard variable reads under [`Self::globals`]
    /// (2048's `Scream_OpGuard` on the handler's own parameters; the caller of a contact cue
    /// supplies `[severity, surface, perspective, 0]`). Zero unless set.
    pub parameters: [i8; 4],
    /// Read the commands as Wipeout 2048's (Vita) handlers do; see the module
    /// documentation. `0x2e` is only walked in its mode `0`.
    ///
    /// Off by default: Pulse, Pure and HD keep the walk they were measured with.
    pub vita: bool,
    /// Pass a `0x1a` random wait that nothing audible follows. Off by default so
    /// no other cue's census moves; the countdown's `HBEAT` ends on one.
    pub tail_waits: bool,
    /// Run the list of a cue its game holds a handle to as Pulse's PSP handlers do: a
    /// [`Runner`](super::runner::Runner) then draws a `0x1b` and plays what lies after the
    /// first `0x2b` on the stop (`docs/ghidra/functions/psp-pulse-usa/air-brake-sound.md`,
    /// "What stops it"). Off by default so no other held cue's sound moves; a walk ignores it.
    pub held_tail: bool,
    /// Pass a `0x1a` whose operand is zero. The handler adds
    /// `rand16 % (operand + 1)` ticks to the next command's delay, so a zero
    /// operand adds exactly nothing and the wait is deterministic (HD's
    /// `speech_zone.bnk` `MR_*` lines are a delay word and a `0x1a` 0, then
    /// their key-ons). A larger operand stays unread. Off by default so no
    /// other cue's census moves.
    pub zero_waits: bool,
    /// Read the commands as HD's race-cue handlers do, with the four **cue
    /// variables** the caller supplies (`docs/ghidra/functions/ps3-hdfury-eu/cue-variables.md`).
    ///
    /// The operand bytes sit one place over from Pulse's: `0x19` is count `a`
    /// and stride `b`, `0x1b` a percent `a`, `0x22` variable `a`, mode `b` and
    /// threshold `c`, `0x25` markers `a..=b`, with `a` the operand's high byte
    /// (`word >> 16`). A guard reads `variables[a]`, `0x1e` writes one and
    /// `0x20` adds one (clamped at 127), a child starts with a copy of its
    /// parent's four, and a negative or out-of-range variable (HD's global
    /// table, unread) leaves the command unread. `0x25` is walked as an
    /// alternate group over its markers, `0x18` ends the cue, and a `0x1b` after
    /// a key-on re-pitches the voices this handler already keyed, as the handler's
    /// bend does. `0x08` is not walked as a child unless [`Self::globals`] is
    /// set. `None` keeps every other reading.
    pub cue_variables: Option<[i8; 4]>,
}

/// One handler a walk opened: the cue's own, or one a `0x05` started beside it.
///
/// `0x08` opens none: it replaces what the same handler plays. Each handler is one copy of its
/// cue against [`Cue::instance_limit`], and ends with the handler that started it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Handler {
    /// The cue the handler was opened for, an index into the bank's cue table.
    pub cue: u16,
    /// The handler that started this one, an index into [`Timeline::handlers`].
    pub parent: Option<usize>,
    /// As [`Grain::scale`].
    pub scale: f32,
}

/// One waveform started at one moment.
#[derive(Debug, Clone, PartialEq)]
pub struct Grain {
    pub tick: u32,
    /// The waveform, as [`Bank::sounds`](super::Bank::sounds) yields it.
    pub sound: Sound,
    /// The volume the handler carries: the cue's `+0x00` for the root, the child
    /// record's for a child.
    pub cue_volume: i8,
    /// [`Cue::group`] of the cue whose record keyed this grain: a child's own, not its parent's.
    pub cue_group: u8,
    /// The handler's volume scale: `1.0` for the root, else the parent's scale
    /// times `cue_volume / 127` (`Scream_OpPlayChild`'s `(+0x3a * +0xc) / 0x7f`).
    pub scale: f32,
    /// Pan angle in degrees: the descriptor's `+0x04` plus the child records'
    /// angle words on the way down.
    pub angle: i32,
    /// Which `0x1b` execution (an index into [`Timeline::bends`]) detunes this
    /// grain, when one was in force.
    pub bend: Option<usize>,
    /// The handler that keyed it, an index into [`Timeline::handlers`].
    pub handler: usize,
}

/// An alternate group (`0x19`) the walk met.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlternateGroup {
    /// Alternates in the group, operand byte 0.
    pub count: u8,
    /// Commands per alternate, operand byte 1.
    pub stride: u8,
}

/// One `0x04` a walk met under [`WalkModel::vita`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModulatorStart {
    pub tick: u32,
    /// The handler whose voices it moves, an index into [`Timeline::handlers`].
    pub handler: usize,
    pub record: ModulatorRecord,
}

/// Everything a cue starts, in the order it starts it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Timeline {
    /// The key-ons, sorted by tick, ties in walk order.
    pub grains: Vec<Grain>,
    /// The handlers the walk opened, the cue's own first.
    pub handlers: Vec<Handler>,
    /// Opcodes met that this walk does not model, in walk order.
    pub unread: Vec<u8>,
    /// Child grains whose record did not resolve to a cue in this bank.
    pub unresolved: usize,
    /// The alternate groups met, in walk order. The walk took the alternate
    /// the caller's `picks` named for each (the first when it named none).
    pub groups: Vec<AlternateGroup>,
    /// Each `0x1b` executed, as its percentage operand. One random draw per
    /// entry is shared by every [`Grain`] that names it.
    pub bends: Vec<i8>,
    /// The modulators started, in walk order.
    pub modulators: Vec<ModulatorStart>,
    /// Pass-through opcodes met, in walk order.
    pub passed: Vec<u8>,
}

impl Timeline {
    /// Whether every command met was modelled and every child resolved: the
    /// only case where the timeline is the whole cue. A cue with
    /// [`Self::groups`] is complete *for the alternates picked*.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.unread.is_empty() && self.unresolved == 0
    }
}

/// `Scream_OpGuard`: whether the command after the guard `word` is skipped, or
/// `None` for a variable naming a global outside the table.
fn guard_skips(word: u32, globals: &[i8; GLOBAL_SLOTS], parameters: &[i8; 4]) -> Option<bool> {
    let variable = (word & 0xff) as u8 as i8;
    let mode = ((word >> 8) & 0xff) as u8 as i8;
    let immediate = ((word >> 16) & 0xff) as u8 as i8;
    let value = if variable < 0 {
        let slot = usize::from(variable.unsigned_abs());
        *globals.get(slot.checked_sub(1)?)?
    } else {
        parameters
            .get(usize::from(variable.unsigned_abs()))
            .copied()
            .unwrap_or(0)
    };
    Some(match mode {
        0 => immediate <= value,
        1 => value != immediate,
        2 => value <= immediate,
        _ => false,
    })
}

/// HD's `Scream_DoGrainGuard`: whether the command after the guard `word` is
/// skipped, or `None` for a variable outside the handler's four.
/// The operand is `[variable, mode, threshold]`, bytes `word >> 16`, `word >> 8`
/// and `word`; the three modes compare as [`guard_skips`] does.
pub(super) fn variable_guard_skips(word: u32, variables: &[i8; 4]) -> Option<bool> {
    let variable = usize::try_from((word >> 16) as u8 as i8).ok()?;
    let value = *variables.get(variable)?;
    let mode = ((word >> 8) & 0xff) as u8 as i8;
    let threshold = (word & 0xff) as u8 as i8;
    Some(match mode {
        0 => threshold <= value,
        1 => value != threshold,
        2 => value <= threshold,
        _ => false,
    })
}

/// SplitMix64, the draw behind [`Bank::cue_timelines_sampled`].
pub(super) fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// Where a walk is: shared state that threads through children.
struct Walk<'a> {
    model: WalkModel,
    sounds: &'a [Sound],
    picks: &'a [u8],
    path: Vec<u16>,
    steps: usize,
    out: Timeline,
}

/// One handler's own frame.
#[derive(Clone, Copy)]
pub(super) struct Frame {
    pub(super) start: u32,
    pub(super) angle: i32,
    pub(super) cue_volume: i8,
    pub(super) cue_group: u8,
    pub(super) scale: f32,
    pub(super) bend: Option<usize>,
    /// The handler's four cue variables ([`WalkModel::cue_variables`]).
    pub(super) locals: [i8; 4],
    /// This handler's place in [`Timeline::handlers`].
    pub(super) handler: usize,
}

impl Bank<'_> {
    /// The timeline a cue plays, following its children, taking the first
    /// alternate in every group. Depth is bounded by [`MAX_CHILD_DEPTH`] and a
    /// cue already on the walk's path is not re-entered, so a hostile bank
    /// terminates.
    #[must_use]
    pub fn cue_timeline(&self, cue: &Cue) -> Timeline {
        self.cue_timeline_with(cue, &[])
    }

    /// [`Self::cue_timeline`] with `picks[k]` the alternate taken in the `k`th
    /// group met (reduced modulo the group's count; the first when absent).
    #[must_use]
    pub fn cue_timeline_with(&self, cue: &Cue, picks: &[u8]) -> Timeline {
        self.cue_timeline_modelled(cue, picks, WalkModel::default())
    }

    /// [`Self::cue_timeline_with`] under an explicit [`WalkModel`].
    #[must_use]
    pub fn cue_timeline_modelled(&self, cue: &Cue, picks: &[u8], model: WalkModel) -> Timeline {
        let sounds = self.sounds();
        let mut walk = Walk {
            model,
            sounds: &sounds,
            picks,
            path: vec![cue.index],
            steps: 0,
            out: Timeline {
                handlers: vec![Handler {
                    cue: cue.index,
                    parent: None,
                    scale: 1.0,
                }],
                ..Timeline::default()
            },
        };
        let frame = Frame {
            start: 0,
            angle: 0,
            cue_volume: cue.volume,
            cue_group: cue.group,
            scale: 1.0,
            bend: None,
            locals: model.cue_variables.unwrap_or_default(),
            handler: 0,
        };
        self.walk(cue, frame, &mut walk);
        let mut out = walk.out;
        // Stable, so two grains on one tick keep the order they were walked in.
        out.grains.sort_by_key(|grain| grain.tick);
        out
    }

    /// Every timeline the cue can play: one per combination of alternates.
    /// `None` when the combinations pass [`MAX_COMBINATIONS`], or when the
    /// groups met depend on the picks (a group inside an alternate).
    #[must_use]
    pub fn cue_timelines(&self, cue: &Cue) -> Option<Vec<Timeline>> {
        self.cue_timelines_modelled(cue, WalkModel::default())
    }

    /// [`Self::cue_timelines`] under an explicit [`WalkModel`].
    #[must_use]
    pub fn cue_timelines_modelled(&self, cue: &Cue, model: WalkModel) -> Option<Vec<Timeline>> {
        self.timelines_of(cue, model, None)
    }

    /// [`Self::cue_timelines_modelled`], and when the combinations pass
    /// [`MAX_COMBINATIONS`] (HD's explosions draw five to seventeen independent
    /// groups) [`MAX_COMBINATIONS`] of them drawn from `seed` instead of `None`.
    /// Each group's pick is uniform and independent, so a play that picks one of
    /// the drawn timelines at random is a sample of the original's draw, not the
    /// whole space.
    #[must_use]
    pub fn cue_timelines_sampled(
        &self,
        cue: &Cue,
        model: WalkModel,
        seed: u64,
    ) -> Option<Vec<Timeline>> {
        self.timelines_of(cue, model, Some(seed))
    }

    fn timelines_of(
        &self,
        cue: &Cue,
        model: WalkModel,
        seed: Option<u64>,
    ) -> Option<Vec<Timeline>> {
        let first = self.cue_timeline_modelled(cue, &[], model);
        let counts: Vec<u8> = first.groups.iter().map(|g| g.count.max(1)).collect();
        let total = counts
            .iter()
            .try_fold(1usize, |n, &c| n.checked_mul(usize::from(c)))
            .filter(|&n| n <= MAX_COMBINATIONS);
        let picks: Vec<Vec<u8>> = match (total, seed) {
            (Some(total), _) => (0..total)
                .map(|combination| {
                    let mut rest = combination;
                    counts
                        .iter()
                        .map(|&c| {
                            let pick = (rest % usize::from(c)) as u8;
                            rest /= usize::from(c);
                            pick
                        })
                        .collect()
                })
                .collect(),
            (None, Some(seed)) => {
                let mut state = seed;
                (0..MAX_COMBINATIONS)
                    .map(|_| {
                        counts
                            .iter()
                            .map(|&c| (splitmix64(&mut state) % u64::from(c)) as u8)
                            .collect()
                    })
                    .collect()
            }
            (None, None) => return None,
        };
        let mut out = Vec::with_capacity(picks.len());
        for picks in &picks {
            let timeline = self.cue_timeline_modelled(cue, picks, model);
            if timeline.groups != first.groups {
                return None;
            }
            out.push(timeline);
        }
        Some(out)
    }

    fn walk(&self, cue: &Cue, frame: Frame, walk: &mut Walk) {
        if !cue.plays() {
            return;
        }
        let mut frame = frame;
        let mut tick = frame.start;
        // The stepper's repeat mechanism: commands left in the chosen block
        // (`+0x52`) and the skip when it runs out (`+0x54`).
        let mut repeat: Option<(i32, i32)> = None;
        let mut started = false;
        let mut gotos_this_tick = 0_u32;
        let hd = walk.model.cue_variables.is_some();
        // The grains this handler keyed itself, for a `0x1b` that follows them.
        let mut own: Vec<usize> = Vec::new();
        let count = cue.commands as i32;
        let mut pc: i32 = 0;
        while (0..count).contains(&pc) {
            walk.steps += 1;
            if walk.steps > MAX_STEPS {
                walk.out.unread.push(0xff);
                return;
            }
            let command = cue.first_command + pc as usize;
            let at = command * COMMAND_LEN;
            let Some(grain) = self.commands.get(at..at + COMMAND_LEN) else {
                return;
            };
            let word = self.order.u32(grain, 0);
            let opcode = (word >> 24) as u8;
            // `handler + 0x48` is a signed halfword, and a delay that is not
            // positive runs in the same tick.
            let delay = self.order.u32(grain, 4) as u16 as i16;
            tick = tick.saturating_add(u32::try_from(delay).unwrap_or(0));
            if delay > 0 {
                gotos_this_tick = 0;
            }

            if self.keys_on(opcode) {
                if let Some(sound) = walk.sounds.iter().find(|s| s.command == command) {
                    own.push(walk.out.grains.len());
                    walk.out.grains.push(self.keyed(sound, tick, &frame));
                    started = true;
                } else {
                    walk.out.unread.push(opcode);
                }
            } else if opcode == PLAY_CHILD
                || (opcode == REPLACE_WITH_CHILD && walk.model.globals.is_some())
            {
                started = true;
                self.walk_child(word, tick, frame, walk);
            } else if let (GUARD, Some(globals), false) = (opcode, walk.model.globals, hd) {
                match guard_skips(word, &globals, &walk.model.parameters) {
                    Some(true) => pc += 1,
                    Some(false) => {}
                    None => walk.out.unread.push(opcode),
                }
                walk.out.passed.push(opcode);
            } else if hd && opcode == GUARD {
                match variable_guard_skips(word, &frame.locals) {
                    Some(true) => pc += 1,
                    Some(false) => {}
                    None => walk.out.unread.push(opcode),
                }
                walk.out.passed.push(opcode);
            } else if hd && (opcode == SET_VARIABLE || opcode == INCREMENT_VARIABLE) {
                let variable = usize::try_from((word >> 16) as u8 as i8)
                    .ok()
                    .filter(|&v| v < frame.locals.len());
                if let Some(v) = variable {
                    frame.locals[v] = if opcode == SET_VARIABLE {
                        (word >> 8) as u8 as i8
                    } else {
                        frame.locals[v].saturating_add(1)
                    };
                    walk.out.passed.push(opcode);
                } else {
                    walk.out.unread.push(opcode);
                }
            } else if hd && opcode == HD_STOP {
                return;
            } else if opcode == RANDOM_BEND {
                let percent = if hd {
                    (word >> 16) as u8 as i8
                } else {
                    (word & 0xff) as u8 as i8
                };
                if started && !hd && !walk.model.vita {
                    // Voices already keyed would be re-pitched by the handler;
                    // not modelled.
                    walk.out.unread.push(opcode);
                } else {
                    walk.out.bends.push(percent);
                    let draw = Some(walk.out.bends.len() - 1);
                    frame.bend = draw;
                    // The bend is the handler's: the voices it already keyed
                    // follow the new draw.
                    for &grain in &own {
                        walk.out.grains[grain].bend = draw;
                    }
                }
            } else if walk.model.vita && !hd && opcode == MODULATOR {
                let record = self
                    .record(word & 0x00ff_ffff, super::runner::lfo::RECORD_LEN)
                    .and_then(|bytes| ModulatorRecord::parse(bytes, self.order));
                match record {
                    Some(record) => {
                        walk.out.modulators.push(ModulatorStart {
                            tick,
                            handler: frame.handler,
                            record,
                        });
                        walk.out.passed.push(opcode);
                    }
                    None => walk.out.unread.push(opcode),
                }
            } else if PASS_THROUGH.contains(&opcode)
                || (walk.model.goto_markers && opcode == MARKER)
            {
                walk.out.passed.push(opcode);
            } else if walk.model.goto_markers && opcode == GOTO {
                gotos_this_tick += 1;
                let id = self.marker_id(word, walk.model.vita);
                let target = self.marker_of(cue, id, walk.model.vita);
                match target {
                    // The handler refuses a ninth goto in one tick.
                    Some(_) if gotos_this_tick > MAX_GOTOS_PER_TICK => {
                        walk.out.unread.push(opcode);
                        return;
                    }
                    Some(marker) => pc = marker - 1,
                    // No marker is an error return: the cue ends.
                    None => return,
                }
            } else if opcode == RANDOM_WAIT
                && ((walk.model.zero_waits && word & 0x00ff_ffff == 0)
                    || (walk.model.tail_waits && self.nothing_audible_after(cue, pc)))
            {
                walk.out.passed.push(opcode);
            } else if (walk.model.vita && opcode == RANDOM_GOTO) || (hd && opcode == HD_RANDOM_GOTO)
            {
                gotos_this_tick += 1;
                // 2048 names the markers in a parameter record, HD in the operand.
                let (first, last, mode) = if hd {
                    ((word >> 16) as u8 as i8, (word >> 8) as u8 as i8, 0)
                } else if let Some(r) = self.record(word & 0x00ff_ffff, 4) {
                    (r[0] as i8, r[1] as i8, r[2])
                } else {
                    walk.out.unread.push(opcode);
                    return;
                };
                let count = i32::from(last) - i32::from(first) + 1;
                if mode != 0 || count < 1 || gotos_this_tick > MAX_GOTOS_PER_TICK {
                    walk.out.unread.push(opcode);
                    return;
                }
                let group = walk.out.groups.len();
                let pick = i32::from(walk.picks.get(group).copied().unwrap_or(0)) % count;
                walk.out.groups.push(AlternateGroup {
                    count: count as u8,
                    stride: 0,
                });
                // No marker is an error return: the cue ends.
                let id = (i32::from(first) + pick) as u8;
                let Some(marker) = self.marker_of(cue, id, walk.model.vita) else {
                    return;
                };
                pc = marker - 1;
            } else if opcode == END {
                return;
            } else if opcode == ALTERNATE || (walk.model.vita && opcode == RANDOM_PLAY) {
                let (alternates, stride) = if opcode == RANDOM_PLAY {
                    let record = self.record(word & 0x00ff_ffff, 3);
                    match record {
                        // Modes 0 (uniform) and 1 (never repeats a recent pick) are both draws
                        // among the same alternates; another mode is an error return.
                        Some(r) if r[2] <= 1 => (i32::from(r[0] as i8), i32::from(r[1] as i8)),
                        _ => (0, 0),
                    }
                } else if walk.model.hd_alternates || hd {
                    (((word >> 16) & 0xff) as i32, ((word >> 8) & 0xff) as i32)
                } else {
                    ((word & 0xff) as i32, ((word >> 8) & 0xff) as i32)
                };
                if repeat.is_some() || alternates == 0 || stride == 0 {
                    walk.out.unread.push(opcode);
                    return;
                }
                let group = walk.out.groups.len();
                let pick = i32::from(walk.picks.get(group).copied().unwrap_or(0)) % alternates;
                walk.out.groups.push(AlternateGroup {
                    count: alternates as u8,
                    stride: stride as u8,
                });
                pc += pick * stride;
                repeat = Some((stride + 1, (alternates - pick - 1) * stride));
            } else {
                walk.out.unread.push(opcode);
            }

            if let Some((left, skip)) = repeat {
                if left - 1 == 0 {
                    repeat = None;
                    pc += skip;
                } else {
                    repeat = Some((left - 1, skip));
                }
            }
            pc += 1;
        }
    }

    /// The grain a key-on of `sound` starts at `tick` under `frame`: the
    /// descriptor's `+0x04` pan angle joins the frame's own.
    pub(super) fn keyed(&self, sound: &Sound, tick: u32, frame: &Frame) -> Grain {
        let descriptor_angle = self
            .block
            .get(sound.descriptor as usize + 4..)
            .and_then(|tail| tail.get(..2))
            .map_or(0, |b| i32::from(self.order.u16(b, 0) as i16));
        Grain {
            tick,
            sound: sound.clone(),
            cue_volume: frame.cue_volume,
            cue_group: frame.cue_group,
            scale: frame.scale,
            angle: frame.angle + descriptor_angle,
            bend: frame.bend,
            handler: frame.handler,
        }
    }

    /// The first marker (`0x23`) of `cue` whose operand byte 1 is `id`, as an
    /// index into the cue's own commands.
    fn marker_of(&self, cue: &Cue, id: u8, vita: bool) -> Option<i32> {
        (0..cue.commands).find_map(|k| {
            let at = (cue.first_command + k) * COMMAND_LEN;
            let word = self.order.u32(self.commands.get(at..at + COMMAND_LEN)?, 0);
            ((word >> 24) as u8 == MARKER && self.marker_id(word, vita) == id).then_some(k as i32)
        })
    }

    /// The marker id a goto or marker word carries: operand byte 1 on Pulse and
    /// HD, the operand's low byte on 2048.
    fn marker_id(&self, word: u32, vita: bool) -> u8 {
        if vita {
            (word & 0xff) as u8
        } else {
            ((word >> 16) & 0xff) as u8
        }
    }

    /// Whether no command of `cue` after index `pc` keys a voice on or starts a child.
    fn nothing_audible_after(&self, cue: &Cue, pc: i32) -> bool {
        (pc + 1..cue.commands as i32).all(|k| {
            let at = (cue.first_command + k as usize) * COMMAND_LEN;
            self.commands
                .get(at..at + COMMAND_LEN)
                .map(|g| (self.order.u32(g, 0) >> 24) as u8)
                .is_some_and(|op| !self.keys_on(op) && op != PLAY_CHILD && op != REPLACE_WITH_CHILD)
        })
    }

    /// The `len` bytes of the parameter record an operand names.
    fn record(&self, operand: u32, len: usize) -> Option<&[u8]> {
        let at = self.parameter_offset.checked_add(operand)? as usize;
        self.block.get(at..)?.get(..len)
    }

    fn walk_child(&self, word: u32, tick: u32, frame: Frame, walk: &mut Walk) {
        let Some(record_at) = self.parameter_offset.checked_add(word & 0x00ff_ffff) else {
            walk.out.unresolved += 1;
            return;
        };
        let Some(record) = self
            .block
            .get(record_at as usize..)
            .and_then(|tail| tail.get(..CHILD_RECORD_LEN))
        else {
            walk.out.unresolved += 1;
            return;
        };
        let index = self.order.u32(record, CHILD_INDEX_AT);
        let child = u16::try_from(index)
            .ok()
            .filter(|&i| i < self.cue_count)
            .and_then(|i| self.cue(i))
            .or_else(|| {
                self.cue_children_named(record)
                    .and_then(|name| self.cue_named(&name))
            })
            .or_else(|| self.cue_child_hashed(record));
        let Some(child) = child else {
            if walk.model.vita && self.names_no_child(record) {
                walk.out.passed.push(PLAY_CHILD);
                return;
            }
            walk.out.unresolved += 1;
            return;
        };
        if walk.path.len() > MAX_CHILD_DEPTH || walk.path.contains(&child.index) {
            walk.out.unresolved += 1;
            return;
        }
        let child_angle = self.order.u32(record, CHILD_ANGLE_AT) as i32;
        if child_angle < 0 {
            // The negative range is `Scream_OpPlayChild`'s parameter-register
            // sentinels, not modelled.
            walk.out.unread.push(PLAY_CHILD);
            return;
        }
        let record_volume = self.order.u32(record, 0).min(127) as i8;
        walk.path.push(child.index);
        let scale = frame.scale * f32::from(frame.cue_volume.unsigned_abs()) / 127.0;
        let handler = if (word >> 24) as u8 == PLAY_CHILD {
            walk.out.handlers.push(Handler {
                cue: child.index,
                parent: Some(frame.handler),
                scale,
            });
            walk.out.handlers.len() - 1
        } else {
            frame.handler
        };
        self.walk(
            &child,
            Frame {
                start: tick,
                angle: frame.angle + child_angle,
                cue_volume: record_volume,
                cue_group: child.group,
                scale,
                // 2048's child handler is handed its parent's outer bend, never the random one.
                bend: if walk.model.vita && handler != frame.handler {
                    None
                } else {
                    frame.bend
                },
                locals: frame.locals,
                handler,
            },
            walk,
        );
        walk.path.pop();
    }

    /// The cue a child record names by hash, on a hashed (version 5) bank, where the record
    /// carries the name's hash at `+0x10` and the spelled name after it.
    pub(super) fn cue_child_hashed(&self, record: &[u8]) -> Option<Cue> {
        if !self.is_hashed()
            || self.order.u32(record, CHILD_INDEX_AT) != super::child::CHILD_BY_NAME
        {
            return None;
        }
        let hash = self.order.u32(record, super::child::CHILD_NAME_AT);
        self.cue(self.cue_by_hash(hash)?)
    }

    /// Whether a hashed bank's child record is blank: no index, hash zero and an empty name
    /// (`QUAKEHIT`'s first command). The original's lookup finds nothing in any bank, and the
    /// command then does nothing.
    fn names_no_child(&self, record: &[u8]) -> bool {
        let name = super::child::CHILD_NAME_AT;
        self.is_hashed()
            && self.order.u32(record, CHILD_INDEX_AT) == super::child::CHILD_BY_NAME
            && self.order.u32(record, name) == 0
            && record.get(name + 4).is_none_or(|&b| b == 0)
    }

    /// The name a child record carries in place of an index, when it does.
    fn cue_children_named(&self, record: &[u8]) -> Option<String> {
        let field = &record[super::child::CHILD_NAME_AT..super::child::CHILD_NAME_AT + 16];
        let end = field.iter().position(|&b| b == 0).unwrap_or(field.len());
        (end > 0 && field[..end].iter().all(u8::is_ascii_graphic))
            .then(|| String::from_utf8_lossy(&field[..end]).into_owned())
    }
}

#[cfg(test)]
pub(crate) mod tests;
