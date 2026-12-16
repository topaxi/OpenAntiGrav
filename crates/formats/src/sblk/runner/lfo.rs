//! A handler's modulators, HD's list opcode `0x04`
//! (`docs/ghidra/functions/ps3-hdfury-eu/cue-variables.md`, "Modulators (`0x04`)").
//!
//! A `0x04` starts one of four low-frequency modulators, each driving one field
//! of the handler (volume, pan or bend) that every voice of the cue reads. They
//! run on every second sound tick for as long as the handler lives, which is
//! past the end of the list that started them.

use oag_bytes::ByteOrder;

/// Bytes of a modulator record in a bank's parameter block.
pub(in crate::sblk) const RECORD_LEN: usize = 16;
/// Modulator slots a handler holds.
const SLOTS: usize = 4;
/// Sound ticks between two applications (`g_ScreamLfoPeriod`).
pub(in crate::sblk) const PERIOD: u32 = 2;
/// One period of the phase accumulator, `0x800` wave units of `0x10000` each.
pub(in crate::sblk) const PHASE_WRAP: u32 = 0x0800_0000;

/// What a modulator drives. Targets `3`, `5` and `6` are read and not run: no
/// held cue authors one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Target {
    /// Unlinks the slot.
    Off,
    Volume,
    Pan,
    Bend,
}

/// The wave. Shapes `0`, `2`, `3` and `4` are read and not run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    Cosine,
    /// A new random value every half period.
    Random,
}

/// A `0x04` command's record.
#[derive(Debug, Clone, Copy)]
pub(super) struct Record {
    slot: usize,
    target: Target,
    shape: Shape,
    depth: u16,
    flags: u8,
    phase: u16,
    step: u32,
}

impl Record {
    /// `bytes` as a record, or `None` where it names a slot, target or shape
    /// this does not run.
    pub(super) fn parse(bytes: &[u8], order: ByteOrder) -> Option<Self> {
        let bytes = bytes.get(..RECORD_LEN)?;
        let slot = usize::from(bytes[0]);
        let target = match bytes[1] {
            0 => Target::Off,
            1 => Target::Volume,
            2 => Target::Pan,
            4 => Target::Bend,
            _ => return None,
        };
        let shape = match bytes[3] {
            1 => Shape::Cosine,
            5 => Shape::Random,
            // An unlinking record's shape is never read.
            _ if target == Target::Off => Shape::Cosine,
            _ => return None,
        };
        (slot < SLOTS).then(|| Self {
            slot,
            target,
            shape,
            depth: order.u16(bytes, 6),
            // The handler keeps the low byte of the flags halfword.
            flags: (order.u16(bytes, 8) & 0xff) as u8,
            phase: order.u16(bytes, 10),
            step: order.u32(bytes, 12),
        })
    }

    /// Whether the record drives the pan.
    pub(super) fn pans(&self) -> bool {
        self.target == Target::Pan
    }
}

/// A slot part-way through its wave.
#[derive(Debug, Clone, Copy)]
struct Slot {
    record: Record,
    /// The depth turned into the target's units (`Scream_LfoCalcRange`).
    range: i32,
    phase: u32,
    hold: Hold,
}

/// [`Shape::Random`]'s held value and which half of the period drew it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::sblk) struct Hold {
    held: i32,
    drawn_low: bool,
}

/// A handler's modulators and the offsets they have written.
#[derive(Debug, Clone, Default)]
pub(super) struct Modulators {
    slots: [Option<Slot>; SLOTS],
    /// Linked slots in the order they were linked, which is the order they are
    /// applied: the later one wins a shared target.
    linked: Vec<usize>,
    volume: i32,
    pan: i32,
    bend: i32,
}

impl Modulators {
    /// Whether any slot is still running.
    pub(super) fn active(&self) -> bool {
        !self.linked.is_empty()
    }

    /// The offset added to the handler's volume, never above zero.
    pub(super) fn volume(&self) -> i32 {
        self.volume
    }

    /// The degrees added to every voice's pan angle.
    pub(super) fn pan(&self) -> i32 {
        self.pan
    }

    /// The offset added to the handler's bend.
    pub(super) fn bend(&self) -> i32 {
        self.bend
    }

    /// `Scream_DoGrainModulator` and `Scream_LfoStart`: writes the slot, links
    /// it and applies it once. `cue_volume` is the cue record's own byte, which
    /// the volume range scales by.
    pub(super) fn start(&mut self, record: Record, cue_volume: i8, rand: &mut dyn FnMut() -> u32) {
        if record.target == Target::Off {
            self.linked.retain(|&slot| slot != record.slot);
            self.slots[record.slot] = None;
            return;
        }
        let phase = if record.flags & 2 != 0 {
            (rand() & 0x7ff) << 16
        } else {
            u32::from(record.phase) << 16
        };
        let depth = i32::from(record.depth);
        let range = match record.target {
            Target::Volume => (i32::from(cue_volume) * depth) >> 10,
            Target::Pan => (depth * 180) >> 10,
            _ => (depth * 0x7fff) >> 10,
        };
        let hold = if record.shape == Shape::Random {
            Hold::start(rand)
        } else {
            Hold::default()
        };
        self.slots[record.slot] = Some(Slot {
            record,
            range,
            phase,
            hold,
        });
        if !self.linked.contains(&record.slot) {
            self.linked.push(record.slot);
        }
        self.apply(record.slot, rand);
    }

    /// `Scream_LfoTick` on sound tick `tick`.
    pub(super) fn tick(&mut self, tick: u32, rand: &mut dyn FnMut() -> u32) {
        if !tick.is_multiple_of(PERIOD) {
            return;
        }
        for at in 0..self.linked.len() {
            self.apply(self.linked[at], rand);
        }
    }

    /// `Scream_LfoApply`: the wave at the old phase, the phase moved on, and
    /// the target's offset written.
    fn apply(&mut self, index: usize, rand: &mut dyn FnMut() -> u32) {
        let Some(slot) = self.slots[index].as_mut() else {
            return;
        };
        let unit = slot.phase >> 16;
        slot.phase = slot
            .phase
            .wrapping_add(slot.record.step.wrapping_mul(PERIOD));
        if slot.phase >= PHASE_WRAP {
            slot.phase -= PHASE_WRAP;
        }
        let mut wave = match slot.record.shape {
            Shape::Cosine => cosine(unit),
            Shape::Random => slot.hold.at(unit, rand),
        };
        if slot.record.flags & 1 != 0 {
            wave = -wave;
        }
        let range = slot.range;
        // Each is stored as a halfword.
        match slot.record.target {
            Target::Volume => self.volume = i32::from((((wave - 0x7fff) * range) >> 16) as i16),
            Target::Pan => self.pan = i32::from(((wave * range) >> 15) as i16),
            Target::Bend => self.bend = i32::from(((wave * range) >> 15) as i16),
            Target::Off => {}
        }
    }
}

/// `trunc(32767 * cos(i * pi / 1024))`, the original's quarter-wave table.
fn quarter(i: u32) -> i32 {
    (32767.0 * libm::cosf(i as f32 * core::f32::consts::PI / 1024.0)) as i32
}

/// `Scream_LfoShapeCosine` at `unit` of `0..0x800`.
pub(in crate::sblk) fn cosine(unit: u32) -> i32 {
    match unit {
        0..=0x200 => quarter(unit),
        0x201..=0x400 => -quarter(0x400 - unit),
        0x401..=0x600 => -quarter(unit - 0x400),
        _ => quarter(0x800 - unit.min(0x800)),
    }
}

/// The draw `Scream_LfoShapeRandom` makes in the lower half: zero or negative.
fn low_draw(rand: &mut dyn FnMut() -> u32) -> i32 {
    let value = (rand() & 0x7fff) as i32;
    let sign = (rand() & 1) as i32;
    value * -sign
}

impl Hold {
    /// The value a start draws, as the lower half does.
    pub(in crate::sblk) fn start(rand: &mut dyn FnMut() -> u32) -> Self {
        Self {
            held: low_draw(rand),
            drawn_low: true,
        }
    }

    /// `Scream_LfoShapeRandom`: one draw each time the phase changes half.
    pub(in crate::sblk) fn at(&mut self, unit: u32, rand: &mut dyn FnMut() -> u32) -> i32 {
        if unit > 0x3ff {
            if self.drawn_low {
                self.drawn_low = false;
                self.held = (((rand() & 0xffff) << 1) & 0xfffe) as i32 - 0x7ffe;
            }
        } else if !self.drawn_low {
            self.drawn_low = true;
            self.held = low_draw(rand);
        }
        self.held
    }
}

#[cfg(test)]
mod tests;
