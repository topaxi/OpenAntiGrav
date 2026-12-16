//! Wipeout 2048's handler modulators, list opcode `0x04`
//! (`docs/ghidra/functions/vita-2048-eu-v104/handler-modulators.md`).
//!
//! The record and the slots are HD's ([`super::runner`]); what a wave does with its target is
//! not. A volume modulator scales the level **linearly** and is lowest where HD's is highest, a
//! pan modulator sweeps a whole circle over the wave's positive half and rests over the negative
//! one, a cosine starts a quarter period in, and the start itself writes nothing: the first
//! offset lands on the next application.
//!
//! [`Modulators`] is self-contained: what starts later and the random shape's draws travel with
//! it, so whoever steps it needs no list and no generator.

use oag_bytes::ByteOrder;

use super::runner::lfo::{Hold, PERIOD, PHASE_WRAP, RECORD_LEN, cosine};
use super::timeline::splitmix64;

/// Modulator slots a handler holds.
const SLOTS: usize = 4;
/// What a cosine's start phase is moved on by: a quarter period.
const COSINE_LEAD: u32 = PHASE_WRAP / 4;
/// The wave's largest value.
const WAVE_MAX: f32 = 32_767.0;
/// Pitch units per semitone.
pub const PITCH_UNITS_PER_SEMITONE: i32 = 128;
/// The pitch offset's largest magnitude, five octaves.
const PITCH_LIMIT: i32 = 0x1e00;

/// What a modulator drives. Targets 4 (bend), 5 and 6 (another slot's step and depth) are read
/// and not run: no cue this port plays authors one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Target {
    /// Unlinks the slot; what it last wrote stays.
    Off,
    Volume,
    Pan,
    Pitch,
}

/// The wave. Shapes 0, 2, 3 and 4 are read and not run, as the targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    Cosine,
    Random,
}

/// A `0x04` command's record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Record {
    slot: usize,
    target: Target,
    shape: Shape,
    depth: u16,
    flags: u8,
    phase: u16,
    step: u32,
}

impl Record {
    /// `bytes` as a record, or `None` where it names a target or shape this does not run.
    #[must_use]
    pub fn parse(bytes: &[u8], order: ByteOrder) -> Option<Self> {
        let bytes = bytes.get(..RECORD_LEN)?;
        let target = match bytes[1] {
            0 => Target::Off,
            1 => Target::Volume,
            2 => Target::Pan,
            3 => Target::Pitch,
            _ => return None,
        };
        let shape = match bytes[3] {
            1 => Shape::Cosine,
            5 => Shape::Random,
            _ if target == Target::Off => Shape::Cosine,
            _ => return None,
        };
        Some(Self {
            slot: usize::from(bytes[0]) % SLOTS,
            target,
            shape,
            depth: order.u16(bytes, 6),
            flags: (order.u16(bytes, 8) & 0xff) as u8,
            phase: order.u16(bytes, 10),
            step: order.u32(bytes, 12),
        })
    }

    /// Whether the record drives the pan.
    #[must_use]
    pub fn pans(&self) -> bool {
        self.target == Target::Pan
    }

    /// Whether running the record draws random numbers.
    #[must_use]
    pub fn draws(&self) -> bool {
        self.target != Target::Off && (self.shape == Shape::Random || self.flags & 2 != 0)
    }
}

/// What a handler's modulators do to every voice it has keyed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Offsets {
    /// A factor on the voice's level.
    pub gain: f32,
    /// Degrees added to the voice's angle, `0..360`.
    pub degrees: i32,
    /// Pitch added to the voice's note, in [`PITCH_UNITS_PER_SEMITONE`]ths of a semitone.
    pub pitch: i32,
}

impl Default for Offsets {
    fn default() -> Self {
        Self {
            gain: 1.0,
            degrees: 0,
            pitch: 0,
        }
    }
}

/// A slot part-way through its wave.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Slot {
    record: Record,
    phase: u32,
    hold: Hold,
}

/// A handler's modulators, those its list has started and those it will.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Modulators {
    slots: [Option<Slot>; SLOTS],
    /// Linked slots in the order they were linked, which is the order they are applied: the
    /// later one wins a shared target.
    linked: Vec<usize>,
    /// Starts still to come and the master tick each falls on, in order.
    pending: Vec<(u32, Record)>,
    /// Master ticks run since the handler opened.
    tick: u32,
    now: Offsets,
    random: u64,
}

impl Modulators {
    /// The modulators of a handler whose list starts `starts`, each on its master tick, in
    /// order. Those on tick 0 start here.
    #[must_use]
    pub fn new(starts: impl IntoIterator<Item = (u32, Record)>, seed: u64) -> Self {
        let mut this = Self {
            pending: starts.into_iter().collect(),
            random: seed,
            ..Self::default()
        };
        this.start_due();
        this
    }

    /// The same modulators drawing from `seed`.
    #[must_use]
    pub fn seeded(mut self, seed: u64) -> Self {
        self.random = seed;
        self
    }

    /// What they do now.
    #[must_use]
    pub fn offsets(&self) -> Offsets {
        self.now
    }

    /// Whether any record started or still to start drives the pan.
    #[must_use]
    pub fn pans(&self) -> bool {
        self.records().any(Record::pans)
    }

    /// Whether any record started or still to start draws random numbers.
    #[must_use]
    pub fn draws(&self) -> bool {
        self.records().any(Record::draws)
    }

    fn records(&self) -> impl Iterator<Item = &Record> {
        let running = self.slots.iter().flatten().map(|slot| &slot.record);
        running.chain(self.pending.iter().map(|(_, record)| record))
    }

    /// Whether nothing has started and nothing will.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.linked.is_empty() && self.pending.is_empty() && self.now == Offsets::default()
    }

    /// `Scream_LfoStart`: configures the record's slot, links it, and moves its phase on by the
    /// one application whose result the original throws away.
    pub fn start(&mut self, record: Record) {
        if record.target == Target::Off {
            self.linked.retain(|&slot| slot != record.slot);
            self.slots[record.slot] = None;
            return;
        }
        let mut phase = if record.flags & 2 != 0 {
            (self.draw() & 0x7ff) << 16
        } else {
            u32::from(record.phase) << 16
        };
        let mut hold = Hold::default();
        match record.shape {
            Shape::Cosine => {
                phase = phase.wrapping_add(COSINE_LEAD);
                if phase >= PHASE_WRAP {
                    phase -= PHASE_WRAP;
                }
            }
            Shape::Random => hold = Hold::start(&mut || self.draw()),
        }
        self.slots[record.slot] = Some(Slot {
            record,
            phase,
            hold,
        });
        if !self.linked.contains(&record.slot) {
            self.linked.push(record.slot);
        }
        self.wave(record.slot);
    }

    /// One master tick: the starts that fall on it, then `Scream_LfoTick` on every
    /// [`PERIOD`]th.
    pub fn tick(&mut self) -> Offsets {
        self.tick = self.tick.wrapping_add(1);
        self.start_due();
        if self.tick.is_multiple_of(PERIOD) {
            for at in 0..self.linked.len() {
                self.apply(self.linked[at]);
            }
        }
        self.now
    }

    fn start_due(&mut self) {
        while let Some(&(tick, record)) = self.pending.first()
            && tick <= self.tick
        {
            self.pending.remove(0);
            self.start(record);
        }
    }

    fn draw(&mut self) -> u32 {
        (splitmix64(&mut self.random) >> 32) as u32
    }

    /// The slot's wave at its phase, which then moves on.
    fn wave(&mut self, index: usize) -> Option<(i32, Record)> {
        let mut slot = self.slots[index]?;
        let unit = slot.phase >> 16;
        slot.phase = slot
            .phase
            .wrapping_add(slot.record.step.wrapping_mul(PERIOD));
        if slot.phase >= PHASE_WRAP {
            slot.phase -= PHASE_WRAP;
        }
        let wave = match slot.record.shape {
            Shape::Cosine => cosine(unit),
            Shape::Random => slot.hold.at(unit, &mut || self.draw()),
        };
        self.slots[index] = Some(slot);
        let inverted = slot.record.flags & 1 != 0;
        Some((if inverted { -wave } else { wave }, slot.record))
    }

    /// `Scream_LfoApply` and the write `Scream_LfoTick` makes of it.
    fn apply(&mut self, index: usize) {
        let Some((wave, record)) = self.wave(index) else {
            return;
        };
        let depth = f32::from(record.depth) / 1024.0;
        match record.target {
            Target::Volume => {
                let down = (wave + 0x7fff) as f32 / 65_534.0 * depth;
                self.now.gain = (1.0 - down).clamp(0.0, 1.0);
            }
            // The original converts to an unsigned integer, which saturates a negative wave at
            // zero before it wraps the circle.
            Target::Pan => {
                let swept = (depth * 360.0 * (wave as f32 / WAVE_MAX)) as i32;
                self.now.degrees = swept.max(0) % 360;
            }
            Target::Pitch => {
                let offset = wave as f32 / WAVE_MAX * depth * PITCH_LIMIT as f32;
                self.now.pitch = (offset as i32).clamp(-PITCH_LIMIT, PITCH_LIMIT);
            }
            Target::Off => {}
        }
    }
}

#[cfg(test)]
mod tests;
