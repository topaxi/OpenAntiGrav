//! Reading a material's **vertex** microcode, for the one question its
//! fragment sibling cannot answer: where a surface's texture coordinate comes
//! from.
//!
//! [`super::fragment`] traces what a program does with the texels it samples.
//! This traces the varying it samples *at*, and there is exactly one thing
//! this project needed from it: **Wipeout HD's circuit shaders do not all
//! agree on which way up a texture coordinate is.**
//!
//! `talons_junction/track_wall`'s lit race-pass variant opens
//!
//! ```text
//! 4  ADD o[TC6].y, -v[3].yyyy, c[206].yyyy
//! 5  MOV o[TC6].x, v[3].xxxx
//! ```
//!
//! with `v[3]` the block's own declared `Uv1` and `c[206].y` the 1.0 that
//! instruction 9 uses as the `-1` of a `t * 2 - 1` tangent unpack. So the
//! coordinate the fragment program samples with is `1 - Uv1.y`, not `Uv1.y`.
//! `track_surface` does no such thing in any of its 64 vertex blocks, and its
//! coordinates were always right.
//!
//! Reading the flip rather than applying it everywhere matters because it is
//! **not** a global convention: 18 of `track_wall`'s 94 blocks flip and none
//! of `track_surface`'s do, so a renderer that flips unconditionally trades
//! one set of wrong surfaces for another.
//!
//! # The encoding
//!
//! NV40's, the same source `scripts/ps3-microcode.py` documents: four
//! big-endian dwords per instruction, the vector opcode at `d1 >> 22`, the
//! scalar at `d1 >> 27`, one input-register index per instruction at
//! `d1 >> 8`, and three 17-bit source fields split across `d1`, `d2` and `d3`.
//! A source's low two bits are its register file - 1 temporary, 2 input, 3
//! constant - and bit 16 is its negate.

use super::Block;
use oag_bytes::be::{u16_at, u32_at};

/// A vector opcode's source slots, as nouveau's own emitter fills them.
///
/// `ADD` is `src0 + src2` and `MAD` all three; the one-operand ops read `src0`
/// alone and everything else reads the first two. Reading a slot an opcode
/// does not use is how a stale field turns into a false positive, which is why
/// this table exists rather than a scan of all three.
fn source_slots(vec_op: u8) -> &'static [usize] {
    match vec_op {
        // MOV, ARL, FRC, FLR, SSG, ARR
        0x01 | 0x0d | 0x0e | 0x0f | 0x16 | 0x17 => &[0],
        // ADD
        0x03 => &[0, 2],
        // MAD
        0x04 => &[0, 1, 2],
        _ => &[0, 1],
    }
}

/// The highest vector opcode NV40 defines (`TXL`).
const MAX_VEC_OP: u8 = 0x19;
/// The highest scalar opcode NV40 defines (`POPA`).
const MAX_SCA_OP: u8 = 0x14;
/// Source register file: a vertex input register, `v[n]`.
const SOURCE_INPUT: u32 = 2;
/// Source register file: a temporary, `R[n]`.
const SOURCE_TEMPORARY: u32 = 1;
/// Source register file: a constant, `c[n]`.
const SOURCE_CONSTANT: u32 = 3;
/// The vector opcode `ADD`.
const VEC_ADD: u8 = 0x03;
/// The vector opcode `MOV`.
const VEC_MOV: u8 = 0x01;
/// The negate bit of a 17-bit source field.
const SOURCE_NEGATE: u32 = 1 << 16;
/// `o[TC0]`, the first destination this reading cares about; `o[POS]` is 0 and
/// the five interpolators between are colours, fog and point size.
const FIRST_TEXCOORD_DEST: u32 = 7;

/// One decoded instruction, reduced to the fields this reading uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Instruction {
    /// The vector opcode, `0` for an instruction that is scalar-only.
    pub vec_op: u8,
    /// Which vertex input register every source in this instruction that names
    /// one refers to - there is one such index per instruction, not per source.
    pub input: u8,
    /// The three 17-bit source fields, in slot order.
    pub sources: [u32; 3],
    /// The vector half's destination register, meaningful only when
    /// [`Self::dest_is_output`].
    pub dest: u32,
    /// Whether the vector half writes an output register rather than a
    /// temporary.
    pub dest_is_output: bool,
    /// The temporary the vector half writes, meaningful only when it is not
    /// [`Self::dest_is_output`] (`d0` bits 15-20, as `scripts/ps3-microcode.py`
    /// reads it).
    pub dest_temp: u32,
    /// The constant register every constant source of this instruction names
    /// (`d1` bits 12-19, `c[n]` with the parameter table's `+256` removed); one
    /// per instruction, like [`Self::input`].
    pub constant: u32,
    /// The vector half's write mask, `x` = 8, `y` = 4, `z` = 2, `w` = 1
    /// (`d3` bits 13-16).
    pub write_mask: u8,
}

impl Instruction {
    fn decode(words: [u32; 4]) -> Self {
        let [d0, d1, d2, d3] = words;
        Self {
            vec_op: ((d1 >> 22) & 0x1f) as u8,
            input: ((d1 >> 8) & 0x0f) as u8,
            sources: [
                ((d1 & 0xff) << 9) | ((d2 >> 23) & 0x1ff),
                (d2 >> 6) & 0x1_ffff,
                ((d2 & 0x3f) << 11) | ((d3 >> 21) & 0x7ff),
            ],
            dest: (d3 >> 2) & 0x1f,
            dest_is_output: d0 & (1 << 30) != 0,
            dest_temp: (d0 >> 15) & 0x3f,
            constant: (d1 >> 12) & 0xff,
            write_mask: ((d3 >> 13) & 0xf) as u8,
        }
    }

    /// The lane a source field reads where it broadcasts one (`.yyyy` is 1):
    /// the swizzle's first selector.
    fn source_lane(source: u32) -> usize {
        ((source >> 14) & 3) as usize
    }

    /// Whether the vector half writes exactly one lane of a texture
    /// coordinate, and reads vertex input `slot` where it reads an input.
    fn writes_one_texcoord_lane(&self, slot: u32) -> bool {
        self.dest_is_output
            && self.dest >= FIRST_TEXCOORD_DEST
            && u32::from(self.input) == slot
            && self.write_mask.count_ones() == 1
    }

    /// The written lane (`0` = `x`) of a one-lane write mask.
    fn write_lane(&self) -> usize {
        self.write_mask.leading_zeros() as usize - 4
    }

    /// The two source fields at `slots` as `(input, constant)`, the input
    /// source not negated; `None` unless they are one of each.
    fn input_and_constant(&self, slots: [usize; 2]) -> Option<(u32, u32)> {
        let [a, b] = slots.map(|n| self.sources[n]);
        let (input, constant) = match (a & 3, b & 3) {
            (SOURCE_INPUT, SOURCE_CONSTANT) => (a, b),
            (SOURCE_CONSTANT, SOURCE_INPUT) => (b, a),
            _ => return None,
        };
        (input & SOURCE_NEGATE == 0).then_some((input, constant))
    }

    /// `ADD o[TC n].lane, v[slot].from, +/-c[clock]`.
    fn clock_add(&self, clock: u32, slot: u32) -> Option<ClockRate> {
        if self.constant != clock || !self.writes_one_texcoord_lane(slot) {
            return None;
        }
        let (input, constant) = self.input_and_constant([0, 2])?;
        Some(ClockRate {
            texcoord: self.dest - FIRST_TEXCOORD_DEST,
            lane: self.write_lane(),
            from: Instruction::source_lane(input),
            rate: if constant & SOURCE_NEGATE == 0 {
                1.0
            } else {
                -1.0
            },
        })
    }

    /// Whether any source this opcode reads is vertex input `slot`, negated.
    fn negates_input(&self, slot: u32) -> bool {
        self.vec_op != 0
            && u32::from(self.input) == slot
            && source_slots(self.vec_op).iter().any(|&n| {
                let source = self.sources[n];
                source & 3 == SOURCE_INPUT && source & SOURCE_NEGATE != 0
            })
    }

    /// The temporary a `MOV` into an output texture coordinate copies from.
    fn texcoord_copy_of_temporary(&self) -> Option<u32> {
        let source = self.sources[0];
        (self.vec_op == VEC_MOV
            && self.dest_is_output
            && self.dest >= FIRST_TEXCOORD_DEST
            && source & 3 == SOURCE_TEMPORARY)
            .then_some((source >> 2) & 0x1f)
    }

    /// Whether this instruction negates vertex input `slot` into an output
    /// texture coordinate.
    fn negates_into_a_texcoord(&self, slot: u32) -> bool {
        if self.vec_op == 0 || !self.dest_is_output || self.dest < FIRST_TEXCOORD_DEST {
            return false;
        }
        if u32::from(self.input) != slot {
            return false;
        }
        source_slots(self.vec_op).iter().any(|&n| {
            let source = self.sources[n];
            source & 3 == SOURCE_INPUT && source & SOURCE_NEGATE != 0
        })
    }
}

/// One vertex `SHO` block: what it is fed, and what it does with it.
#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    /// Every vertex attribute the block declares, as `(name hash, input
    /// register)`.
    pub attributes: Vec<(u32, u32)>,
    /// The instruction stream.
    pub instructions: Vec<Instruction>,
    /// The literal constants the block carries, as `(c[n], value)`: the
    /// "defaults section" the code start is probed past. At the program
    /// sub-header's `+0x14`, a `u32` count, that many `u32` register numbers
    /// (stored `+256`, like the parameter table's), then the values as
    /// `float4`s from the next 16-byte boundary (`scripts/ps3-microcode.py`'s
    /// `show_vp_literals`, read off eight `RadioHead`/`FEBackgroundAnim`
    /// blocks there and `nr_twinblend`'s `c[207] = (0, 1.875, 0, 0)` here).
    pub literals: Vec<(u32, [f32; 4])>,
}

/// What [`Program::literal_product`] reads: `o[TC n].lane = factor * v[k].from`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LiteralProduct {
    /// The output interpolator, `0` for `o[TC0]`.
    pub texcoord: u32,
    /// The lane of that interpolator written (`0` = `x`).
    pub lane: usize,
    /// The attribute lane multiplied (`1` = `.y`).
    pub from: usize,
    /// The block's own literal.
    pub factor: f32,
}

/// What [`Program::clock_rate`] reads: `o[TC n].lane = rate * time + v[k].from`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClockRate {
    /// The output interpolator, `0` for `o[TC0]`.
    pub texcoord: u32,
    /// The lane of that interpolator written (`0` = `x`).
    pub lane: usize,
    /// The attribute lane the product is added to (`2` = `.z`).
    pub from: usize,
    /// The literal the clock is multiplied by.
    pub rate: f32,
}

impl Program {
    /// Reads the vertex block at `at`, or `None` if nothing there decodes.
    ///
    /// The code does not begin at a fixed offset inside the block: a defaults
    /// section of varying size sits between the instruction count and the
    /// stream, so the start is found by probing 16-byte alignments until the
    /// first several instructions all carry opcodes NV40 defines. That is the
    /// same search `scripts/ps3-microcode.py` performs and it is why this
    /// answers `None` rather than guessing.
    #[must_use]
    pub fn parse(data: &[u8], at: usize) -> Option<Self> {
        if data.get(at..at + 4)? != b"SHO\x08" {
            return None;
        }
        let field = |n: usize| u16_at(data, at + 8 + n * 2).map(usize::from);
        let attribute_count = field(1)?;
        let attributes_at = field(4)?;
        let program_at = field(7)?;

        let mut attributes = Vec::with_capacity(attribute_count);
        for i in 0..attribute_count {
            let entry = at + attributes_at + i * 8;
            attributes.push((u32_at(data, entry)?, u32_at(data, entry + 4)?));
        }

        let base = at + program_at;
        let count = usize::from(u16_at(data, base)?);
        let words = |offset: usize| -> Option<[u32; 4]> {
            Some([
                u32_at(data, offset)?,
                u32_at(data, offset + 4)?,
                u32_at(data, offset + 8)?,
                u32_at(data, offset + 12)?,
            ])
        };
        let plausible = |probe: usize| {
            (0..count.min(8)).all(|k| {
                words(base + probe + k * 16).is_some_and(|w| {
                    let vec_op = ((w[1] >> 22) & 0x1f) as u8;
                    let sca_op = ((w[1] >> 27) & 0x1f) as u8;
                    vec_op <= MAX_VEC_OP && sca_op <= MAX_SCA_OP && (vec_op != 0 || sca_op != 0)
                })
            })
        };
        let probe = (1..0x20)
            .map(|n| n * 0x10)
            .find(|&probe| plausible(probe))?;
        let instructions = (0..count)
            .map(|k| words(base + probe + k * 16).map(Instruction::decode))
            .collect::<Option<Vec<_>>>()?;
        let literal_count = u32_at(data, base + 0x14).map_or(0, |n| n as usize);
        let literals = if (1..=32).contains(&literal_count) {
            let values_at = (base + 0x18 + 4 * literal_count + 15) & !15;
            (0..literal_count)
                .map(|i| {
                    let register = u32_at(data, base + 0x18 + 4 * i)?.checked_sub(256)?;
                    let lane =
                        |l: usize| u32_at(data, values_at + 16 * i + 4 * l).map(f32::from_bits);
                    Some((register, [lane(0)?, lane(1)?, lane(2)?, lane(3)?]))
                })
                .collect::<Option<Vec<_>>>()
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        Some(Self {
            attributes,
            instructions,
            literals,
        })
    }

    /// Reads the block a [`super::Variant`] names.
    #[must_use]
    pub fn of(data: &[u8], block: Block) -> Option<Self> {
        Self::parse(data, block.offset)
    }

    /// Which vertex input register the attribute named `hash` arrives in.
    #[must_use]
    pub fn attribute_slot(&self, hash: u32) -> Option<u32> {
        self.attributes
            .iter()
            .find(|&&(name, _)| name == hash)
            .map(|&(_, slot)| slot)
    }

    /// The clock scroll this program writes from attribute `attribute`, in
    /// either of two shapes. `clock` is the `c[]` number the vertex block's
    /// parameter table gives the engine's `time` (its `vreg` less 256).
    ///
    /// - `MAD o[TC n].lane, R.l, c[clock], v[k].from` (either order of the
    ///   first two sources), where the temporary's lane was last written by a
    ///   `MOV` from one of the block's own [`Self::literals`], which is the
    ///   rate.
    /// - `ADD o[TC n].lane, v[k].from, c[clock]` (either order), the clock
    ///   added as it is: a rate of 1, or -1 where the clock is negated.
    ///
    /// `None` when no instruction has either shape, or the multiplier of the
    /// first is not a literal this block carries: a rate that is a material
    /// parameter, or computed, is not read here.
    #[must_use]
    pub fn clock_rate(&self, clock: u32, attribute: u32) -> Option<ClockRate> {
        const VEC_MAD: u8 = 0x04;
        let slot = self.attribute_slot(attribute)?;
        self.instructions.iter().enumerate().find_map(|(n, i)| {
            if i.vec_op == VEC_ADD {
                return i.clock_add(clock, slot);
            }
            if i.vec_op != VEC_MAD
                || !i.dest_is_output
                || i.dest < FIRST_TEXCOORD_DEST
                || i.constant != clock
                || u32::from(i.input) != slot
                || i.sources[2] & 3 != SOURCE_INPUT
                || i.sources.iter().any(|&s| s & SOURCE_NEGATE != 0)
                || i.write_mask.count_ones() != 1
            {
                return None;
            }
            let temp = match (i.sources[0] & 3, i.sources[1] & 3) {
                (SOURCE_TEMPORARY, SOURCE_CONSTANT) => i.sources[0],
                (SOURCE_CONSTANT, SOURCE_TEMPORARY) => i.sources[1],
                _ => return None,
            };
            let (register, lane) = ((temp >> 2) & 0x1f, Instruction::source_lane(temp));
            let bit = 8u8 >> lane;
            // The last write to that lane of the temporary before the MAD.
            let writer = self.instructions[..n].iter().rev().find(|w| {
                w.vec_op != 0
                    && !w.dest_is_output
                    && w.dest_temp == register
                    && w.write_mask & bit != 0
            })?;
            let source = writer.sources[0];
            if writer.vec_op != VEC_MOV
                || source & 3 != SOURCE_CONSTANT
                || source & SOURCE_NEGATE != 0
            {
                return None;
            }
            let (_, value) = self.literals.iter().find(|(c, _)| *c == writer.constant)?;
            Some(ClockRate {
                texcoord: i.dest - FIRST_TEXCOORD_DEST,
                lane: i.write_mask.leading_zeros() as usize - 4,
                from: Instruction::source_lane(i.sources[2]),
                rate: value[Instruction::source_lane(source)],
            })
        })
    }

    /// The rate of a coordinate this program scales and then scrolls:
    /// `v[attribute] * c[scale] + rate * c[clock]`, the rate a literal of this block
    /// moved into a temporary before the clock multiplies it.
    ///
    /// The three instructions, in any of the temporary layouts the blocks use:
    /// `MOV R.l, c[literal]`, `MUL P, R.l, c[clock]`, then `ADD _, P, Q` where `Q`
    /// was written by `MUL Q, v[attribute], c[scale]`. `clock` and `scale` are the
    /// `c[]` numbers the block's parameter table gives them (`vreg` less 256).
    /// `docs/formats/rcsmaterial.md`, "The crowd".
    #[must_use]
    pub fn scrolled_product(&self, clock: u32, scale: u32, attribute: u32) -> Option<f32> {
        const VEC_MUL: u8 = 0x02;
        let slot = self.attribute_slot(attribute)?;
        let temp = |source: u32| (source & 3 == SOURCE_TEMPORARY).then_some((source >> 2) & 0x1f);
        let writes = |i: &Instruction, register: u32| {
            i.vec_op != 0 && !i.dest_is_output && i.dest_temp == register
        };
        self.instructions.iter().enumerate().find_map(|(n, add)| {
            if add.vec_op != VEC_ADD {
                return None;
            }
            let [a, b] = [0, 2].map(|k| temp(add.sources[k]));
            let (a, b) = (a?, b?);
            [(a, b), (b, a)].into_iter().find_map(|(product, scaled)| {
                let before = &self.instructions[..n];
                before.iter().rev().find(|i| {
                    writes(i, scaled)
                        && i.vec_op == VEC_MUL
                        && u32::from(i.input) == slot
                        && i.constant == scale
                        && i.input_and_constant([0, 1]).is_some()
                })?;
                let (m, mul) = before.iter().enumerate().rev().find(|(_, i)| {
                    writes(i, product) && i.vec_op == VEC_MUL && i.constant == clock
                })?;
                let source = [0, 1]
                    .map(|k| mul.sources[k])
                    .into_iter()
                    .find(|&s| temp(s).is_some())?;
                let (register, lane) = (temp(source)?, Instruction::source_lane(source));
                let writer = before[..m]
                    .iter()
                    .rev()
                    .find(|w| writes(w, register) && w.write_mask & (8 >> lane) != 0)?;
                let literal = writer.sources[0];
                if writer.vec_op != VEC_MOV
                    || literal & 3 != SOURCE_CONSTANT
                    || literal & SOURCE_NEGATE != 0
                    || source & SOURCE_NEGATE != 0
                {
                    return None;
                }
                let (_, value) = self.literals.iter().find(|(c, _)| *c == writer.constant)?;
                Some(value[Instruction::source_lane(literal)])
            })
        })
    }

    /// `MUL o[TC n].lane, v[k].from, c[literal]` (either order) on attribute
    /// `attribute`: the interpolator lane one of the block's own
    /// [`Self::literals`] scales a coordinate into.
    #[must_use]
    pub fn literal_product(&self, attribute: u32) -> Option<LiteralProduct> {
        const VEC_MUL: u8 = 0x02;
        let slot = self.attribute_slot(attribute)?;
        self.instructions.iter().find_map(|i| {
            if i.vec_op != VEC_MUL || !i.writes_one_texcoord_lane(slot) {
                return None;
            }
            let (input, constant) = i.input_and_constant([0, 1])?;
            let (_, value) = self.literals.iter().find(|(c, _)| *c == i.constant)?;
            Some(LiteralProduct {
                texcoord: i.dest - FIRST_TEXCOORD_DEST,
                lane: i.write_lane(),
                from: Instruction::source_lane(input),
                factor: value[Instruction::source_lane(constant)],
            })
        })
    }

    /// The texture-coordinate interpolators (`0` for `o[TC0]`) this program
    /// writes attribute `hash` into, unchanged or not: every instruction that
    /// reads the attribute's input register and writes an output at or past
    /// `o[TC0]`. Empty for an attribute the block does not declare.
    #[must_use]
    pub fn texcoords_fed_by(&self, hash: u32) -> Vec<u32> {
        let Some(slot) = self.attribute_slot(hash) else {
            return Vec::new();
        };
        self.instructions
            .iter()
            .filter(|i| {
                u32::from(i.input) == slot
                    && i.vec_op != 0
                    && i.dest_is_output
                    && i.dest >= FIRST_TEXCOORD_DEST
                    && i.sources.iter().any(|&s| s & 3 == SOURCE_INPUT)
            })
            .map(|i| i.dest - FIRST_TEXCOORD_DEST)
            .collect()
    }

    /// Whether this program scales the bitangent by `2w - 1` rather than by the raw `w`
    /// of attribute `hash` (the `tangent`).
    ///
    /// The raw compile multiplies by the broadcast lane, `MUL o[TC0].xyz, B, v[t].wwww`; the
    /// signed compile reads the whole attribute through `MAD ..., 2, -1` and never broadcasts
    /// `.w` from the input. So: the block declares the attribute and no instruction reads that
    /// input register with a `.wwww` swizzle. `false` for an attribute the block does not
    /// declare, which leaves `w` raw.
    /// `docs/rendering/hd-track-tone.md`, "Tech de Ra's near-left wall".
    #[must_use]
    pub fn bitangent_is_signed(&self, hash: u32) -> bool {
        let Some(slot) = self.attribute_slot(hash) else {
            return false;
        };
        !self.instructions.iter().any(|i| {
            i.vec_op != 0
                && u32::from(i.input) == slot
                && source_slots(i.vec_op).iter().any(|&n| {
                    let source = i.sources[n];
                    source & 3 == SOURCE_INPUT && (source >> 8) & 0xff == 0xff
                })
        })
    }

    /// Whether this program writes the **negated** attribute `hash` into an
    /// output texture coordinate - the `v = 1 - v` flip the module documents.
    ///
    /// `false` for an attribute the block does not declare, which is the
    /// direction that leaves a coordinate alone.
    #[must_use]
    pub fn flips(&self, hash: u32) -> bool {
        let Some(slot) = self.attribute_slot(hash) else {
            return false;
        };
        if self
            .instructions
            .iter()
            .any(|i| i.negates_into_a_texcoord(slot))
        {
            return true;
        }
        // The other shape: the negation lands in a temporary and a later `MOV`
        // copies that temporary to an interpolator (`ADD R3.w, -v[3].yyyy,
        // c[208].zzzz` ... `MOV o[TC4], R3`, Amphiseum's
        // `track_surface_no_emissive`). A negation that never reaches an
        // output is not a flip, whatever it computes.
        self.instructions.iter().enumerate().any(|(n, i)| {
            !i.dest_is_output
                && i.negates_input(slot)
                && self.instructions[n + 1..]
                    .iter()
                    .any(|c| c.texcoord_copy_of_temporary() == Some(i.dest_temp))
        })
    }
}

#[cfg(test)]
mod tests;
