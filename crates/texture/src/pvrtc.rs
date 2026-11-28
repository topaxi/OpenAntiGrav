//! PVRTC-II 4 bpp, decoded to RGBA8888.
//!
//! Written from the public specification alone: the Khronos Data Format
//! Specification 1.4, chapter 24 "PVRTC Compressed Texture Image Formats",
//! which states it is derived from Imagination's PVRTC Texture Compression
//! User Guide. Section numbers below are that document's.
//!
//! - 24.2 (PVRTC1 4bpp) gives everything PVRTC2 inherits: the 64-bit
//!   little-endian word, the modulation bits (Table 187), the colour sample
//!   centred on texel `(4X + 2, 4Y + 2)`, the toroidal wrap (24.2.3), the
//!   bilinear upscale (Equation 10) and its conversion to 8 bits, the
//!   modulation weights (Table 190) and the blend (Equation 11).
//! - 24.4 lists what PVRTC2 changes: one opacity flag `Op` for both colours
//!   (Tables 193, 194), Colour B's translucent alpha padded with a 1, and the
//!   hard transition flag `H` (24.4.1), which with the modulation flag `M`
//!   picks one of four modes (Table 195): standard bilinear, punch-through
//!   alpha (a punched texel is transparent black), non-interpolated (24.4.2)
//!   and local palette (24.4.3, Table 196).
//!
//! **The word order is the container's, not PVRTC2's.** 24.4 stores PVRTC2
//! words in linear order; a `.gxt` stores them in the same Morton order as its
//! S3TC blocks ([`crate::gxt::Twiddle`], `y` in the low bit, the order 24.2.2
//! calls reflected Morton). [`decode_ii_4bpp`] untwiddles into the linear grid
//! the specification decodes.
//!
//! **The word grid is not padded.** A level is `ceil(width / 4)` by
//! `ceil(height / 4)` words; PVRTC2 has no two-word minimum (24.4: "any size
//! greater than zero"). A grid one word wide takes both wrapped samples from
//! that word, which 24.2.3 states is PVRTC2's behaviour.
//!
//! Two readings the text leaves to judgement (confidence per the project
//! rubric, `docs/reverse-engineering/confidence-rubric.md`):
//!
//! - **Which word's flag governs a texel** (85). `H` comes from the word whose
//!   colour sample is up and left of the texel, `W(XLow, YLow)`: 24.4.1 stores
//!   it in `W(XMod, YMod)` bit 47 for a region straddling four modulation
//!   blocks, and Figure 64 draws that region as the 4x4 square centred on the
//!   corner the four blocks share, which is exactly the set of texels with one
//!   `(XLow, YLow)`. `M` comes from the texel's own modulation word: 24.4.1
//!   pairs `H` with "the relevant modulation flag M for the texel subregion",
//!   the 2x2 piece of the region inside one modulation block. Non-interpolated
//!   mode takes its colours from that same word ("the word encapsulating each
//!   particular pixel").
//! - **Table 196's orientation** (80). The table's column headers are read as
//!   `(xr, yr)`. That reading satisfies the invariant the section states in
//!   prose (column `xr = 0` reads no word at `XLow + 1`, row `yr = 0` none at
//!   `YLow + 1`); the transposed reading breaks it. The worked example after
//!   the table ("a modulation value of 3 for pixel position 0,1 ... would
//!   correspond to `B(XLow + 1, YLow)`") contradicts both readings' cells and
//!   is taken as an erratum.

use std::num::Wrapping;

use crate::gxt::Twiddle;

/// Bytes in one PVRTC word: 64 bits, little-endian (24.1).
pub(crate) const WORD_LEN: usize = 8;

/// Decodes one level of `width` x `height` texels from `data`, whose words are
/// in the `.gxt` Morton order.
///
/// `None` when `data` holds fewer words than the level's grid. Trailing bytes
/// (a level floored at `crate::gxt::MIN_LEVEL_LEN`) are ignored.
pub(crate) fn decode_ii_4bpp(data: &[u8], width: u32, height: u32) -> Option<Vec<[u8; 4]>> {
    let across = width.div_ceil(4);
    let down = height.div_ceil(4);
    let order = Twiddle::new(across, down);
    let mut words = Vec::with_capacity(across as usize * down as usize);
    for y in 0..down as usize {
        for x in 0..across as usize {
            let at = order.index(x, y).checked_mul(WORD_LEN)?;
            let bytes = data.get(at..at + WORD_LEN)?;
            words.push(u64::from_le_bytes(bytes.try_into().ok()?));
        }
    }
    decode_linear(&words, width, height)
}

/// Decodes a level whose words are already in row-major order, `ceil(width /
/// 4)` per row: the layout 24.4 specifies.
///
/// A level with a zero side is outside the specification (24.4: "any size
/// greater than zero") and has no texels: it decodes to an empty vector.
pub(crate) fn decode_linear(words: &[u64], width: u32, height: u32) -> Option<Vec<[u8; 4]>> {
    let across = width.div_ceil(4) as usize;
    let down = height.div_ceil(4) as usize;
    if words.len() < across * down {
        return None;
    }
    if across == 0 || down == 0 {
        return Some(Vec::new());
    }
    let words: Vec<Word> = words[..across * down]
        .iter()
        .map(|&w| Word::new(w))
        .collect();
    let grid = Grid {
        words: &words,
        across,
        down,
    };
    let (width, height) = (width as usize, height as usize);
    let mut out = vec![[0u8; 4]; width * height];
    // Region `(XLow, YLow)` is the texels `4 XLow + 2 ..= 4 XLow + 5` in each
    // axis (24.2.3), so `XLow = -1` holds columns 0 and 1.
    let span = |low: isize, len: usize| {
        let start = (4 * low + 2).max(0) as usize;
        start.min(len)..((4 * low + 6) as usize).min(len)
    };
    for y_low in -1..down as isize {
        let rows = span(y_low, height);
        for x_low in -1..across as isize {
            let columns = span(x_low, width);
            grid.region(x_low, y_low, columns, rows.clone(), width, &mut out);
        }
    }
    Some(out)
}

/// Bit replication of a 4-bit channel to 5 bits: `C3C2C1C0 -> C3C2C1C0C3` (24.2.4).
const fn four_to_five(c: u32) -> u32 {
    (c << 1) | (c >> 3)
}

/// Bit replication of a 3-bit channel to 5 bits: `C2C1C0 -> C2C1C0C2C1` (24.2.4).
const fn three_to_five(c: u32) -> u32 {
    (c << 2) | (c >> 1)
}

/// A 5-bit channel to 8 bits by replication (24.4.3's second step).
const fn five_to_eight(c: u32) -> u8 {
    ((c << 3) | (c >> 2)) as u8
}

/// A 4-bit alpha to 8 bits by replication (24.4.3's second step).
const fn four_to_eight(a: u32) -> u8 {
    ((a << 4) | a) as u8
}

/// One colour in ARGB:4555, the precision Equation 10 interpolates at, held as
/// `[r5, g5, b5, a4]`.
type Color4555 = [u32; 4];

fn to_8888(c: Color4555) -> [u8; 4] {
    [
        five_to_eight(c[0]),
        five_to_eight(c[1]),
        five_to_eight(c[2]),
        four_to_eight(c[3]),
    ]
}

/// The four channels of one colour in the four 16-bit lanes of a `u64`, red
/// lowest, so one multiply or add works on all four. Every lane stays below
/// `2^16` wherever it is read, so no lane carries into another; the arithmetic
/// wraps because a difference of two colours may borrow, which the sum it joins
/// repays.
type Lanes = Wrapping<u64>;

fn lanes<T: Into<u64> + Copy>(c: [T; 4]) -> Lanes {
    Wrapping(c[0].into() | c[1].into() << 16 | c[2].into() << 32 | c[3].into() << 48)
}

/// The low byte of each lane, as `[r, g, b, a]`.
fn narrow(c: Lanes) -> [u8; 4] {
    let pairs = (c.0 | c.0 >> 8) & 0x0000_FFFF_0000_FFFF;
    ((pairs | pairs >> 16) as u32).to_le_bytes()
}

/// One decoded word (Tables 193, 194).
#[derive(Clone, Copy)]
struct Word {
    /// Bits 31..0: two modulation bits per texel, texel `(x, y)` of the block at
    /// bit `2 * (4y + x)` (Table 187).
    modulation: u32,
    /// Bit 32.
    m: bool,
    /// Bit 47.
    h: bool,
    /// Colour A and B in ARGB:4555.
    a: Lanes,
    b: Lanes,
    /// `a` and `b` in ARGB8888, as the non-interpolated and local palette modes
    /// take them (24.4.2, 24.4.3).
    a8: Lanes,
    b8: Lanes,
}

impl Word {
    fn new(word: u64) -> Self {
        let bits = |hi: u32, len: u32| ((word >> (hi + 1 - len)) as u32) & ((1 << len) - 1);
        let opaque = word >> 63 & 1 == 1;
        let (a, b) = if opaque {
            // Table 194, Op = 1: B is R5 G5 B5 in 62..48, A is R5 G5 B4 in 46..33.
            (
                [bits(46, 5), bits(41, 5), four_to_five(bits(36, 4)), 0xF],
                [bits(62, 5), bits(57, 5), bits(52, 5), 0xF],
            )
        } else {
            // Table 194, Op = 0: B is A3 R4 G4 B4 in 62..48, A is A3 R4 G4 B3 in
            // 46..33. A's alpha pads with 0 (24.2.4), B's with 1 (24.4).
            (
                [
                    four_to_five(bits(43, 4)),
                    four_to_five(bits(39, 4)),
                    three_to_five(bits(35, 3)),
                    bits(46, 3) << 1,
                ],
                [
                    four_to_five(bits(59, 4)),
                    four_to_five(bits(55, 4)),
                    four_to_five(bits(51, 4)),
                    (bits(62, 3) << 1) | 1,
                ],
            )
        };
        Self {
            modulation: word as u32,
            m: word >> 32 & 1 == 1,
            h: word >> 47 & 1 == 1,
            a: lanes(a),
            b: lanes(b),
            a8: lanes(to_8888(a)),
            b8: lanes(to_8888(b)),
        }
    }
}

/// Which colour of Table 196 a texel takes: `A` or `B` of the word at
/// `(XLow + dx, YLow + dy)`, or one of the two blends of `W(XLow, YLow)`'s
/// colours the `(0, 0)` cell keeps from standard bilinear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pick {
    A(u8, u8),
    B(u8, u8),
    /// `floor((5A + 3B) / 8)`.
    MostlyA,
    /// `floor((3A + 5B) / 8)`.
    MostlyB,
}

/// Table 196, as `PALETTE[yr][xr][modulation]`, `(xr, yr)` relative to the
/// texel at `(4 XLow + 2, 4 YLow + 2)`.
const PALETTE: [[[Pick; 4]; 4]; 4] = {
    use Pick::{A, B, MostlyA as MA, MostlyB as MB};
    let a00 = A(0, 0);
    let b00 = B(0, 0);
    let a10 = A(1, 0);
    let b10 = B(1, 0);
    let a01 = A(0, 1);
    let b01 = B(0, 1);
    let a11 = A(1, 1);
    let b11 = B(1, 1);
    [
        [
            [a00, MA, MB, b00],
            [a00, b00, a10, b10],
            [a00, b00, a10, b10],
            [a00, b00, a10, b10],
        ],
        [
            [a00, b00, a01, b01],
            [a00, b00, a10, b01],
            [a00, b00, a10, b10],
            [a11, b00, a10, b10],
        ],
        [
            [a00, b00, a01, b01],
            [a00, b00, a01, b01],
            [a00, b11, a01, b10],
            [a11, b11, a10, b10],
        ],
        [
            [a00, b00, a01, b01],
            [a00, b11, a01, b01],
            [a11, b11, a01, b01],
            [a11, b11, a01, b10],
        ],
    ]
};

/// The standard bilinear weights of Table 190, `M = 0`.
const BILINEAR: [u32; 4] = [0, 3, 5, 8];

/// The punch-through weights of Table 190, `M = 1`; `0b10` is the punched
/// texel and never reads its weight.
const PUNCH_THROUGH: [u32; 4] = [0, 4, 0, 8];

/// Equation 11 on every channel, alpha included, of two 8-bit colours.
fn blend(a: Lanes, b: Lanes, weight: u32) -> Lanes {
    let weight = u64::from(weight);
    ((a * Wrapping(8 - weight) + b * Wrapping(weight)) >> 3) & Wrapping(0x00FF_00FF_00FF_00FF)
}

struct Grid<'a> {
    words: &'a [Word],
    across: usize,
    down: usize,
}

impl Grid<'_> {
    /// The word at `(x, y)` in words, wrapped toroidally (24.2.3). A sample
    /// region is at most one word outside the grid, so no division is needed.
    fn word(&self, x: isize, y: isize) -> &Word {
        let wrap = |v: isize, len: usize| {
            if v < 0 {
                len - 1
            } else if v as usize >= len {
                0
            } else {
                v as usize
            }
        };
        &self.words[wrap(y, self.down) * self.across + wrap(x, self.across)]
    }

    /// Decodes the texels of one sample region (24.2.3) that lie in `columns` x
    /// `rows`, into `out`, `width` texels a row.
    fn region(
        &self,
        x_low: isize,
        y_low: isize,
        columns: std::ops::Range<usize>,
        rows: std::ops::Range<usize>,
        width: usize,
        out: &mut [[u8; 4]],
    ) {
        let corners = [
            self.word(x_low, y_low),
            self.word(x_low + 1, y_low),
            self.word(x_low, y_low + 1),
            self.word(x_low + 1, y_low + 1),
        ];
        // 24.4.1: the region's `H` is its up-left word's.
        let hard = corners[0].h;
        let [top_left, top_right, bottom_left, bottom_right] = corners;
        // A level a texel or two wide has regions wholly off its right edge.
        if columns.is_empty() {
            return;
        }
        // Of the row's four texels, the first inside the level: `XLow = -1`
        // starts two columns left of it.
        let first = columns.start;
        let kept = (first as isize - 4 * x_low - 2) as usize;
        for y in rows {
            let yr = (y as isize - 2 - 4 * y_low) as usize;
            // Equation 10 is separable: blend the two columns of samples down to
            // this row once, then step across it.
            let (below, above) = (Wrapping(yr as u64), Wrapping(4 - yr as u64));
            let left_a = top_left.a * above + bottom_left.a * below;
            let left_b = top_left.b * above + bottom_left.b * below;
            let step_a = top_right.a * above + bottom_right.a * below - left_a;
            let step_b = top_right.b * above + bottom_right.b * below - left_b;
            let (left_a, left_b) = (left_a << 2, left_b << 2);
            // The horizontal half, and the blend of the two images by `weight`.
            let upscaled = |xr: usize, weight: u32| {
                let across = Wrapping(xr as u64);
                let a = to_8bit(left_a + step_a * across);
                let b = to_8bit(left_b + step_b * across);
                narrow(blend(a, b, weight))
            };
            // All four texels of the row are decoded and the ones inside the
            // level copied out. Each pair of them lies in one modulation block,
            // the word whose `M` and modulation bits they read, so the mode is
            // chosen per pair; `xr` is `(x - 2) mod 4` of the block.
            let (quad_y, local_y) = (usize::from(yr >= 2), (yr + 2) % 4);
            let mut row = [[0u8; 4]; 4];
            for (quad_x, pair) in row.as_chunks_mut::<2>().0.iter_mut().enumerate() {
                let own = corners[2 * quad_y + quad_x];
                // The two modulation bits of each texel of the pair, `xr` first.
                let bits = own.modulation >> (8 * local_y + 4 * (1 - quad_x));
                let modulation = [bits as usize & 3, (bits >> 2) as usize & 3];
                let texels = pair.iter_mut().zip(modulation).enumerate();
                let texels = texels.map(|(i, (out, m))| (2 * quad_x + i, out, m));
                match (own.m, hard) {
                    (false, false) => {
                        for (xr, texel, m) in texels {
                            *texel = upscaled(xr, BILINEAR[m]);
                        }
                    }
                    (true, false) => {
                        for (xr, texel, m) in texels {
                            // 24.4: transparent black, unlike PVRTC1's 50:50 blend.
                            *texel = if m == 0b10 {
                                [0; 4]
                            } else {
                                upscaled(xr, PUNCH_THROUGH[m])
                            };
                        }
                    }
                    (false, true) => {
                        for (_, texel, m) in texels {
                            *texel = narrow(blend(own.a8, own.b8, BILINEAR[m]));
                        }
                    }
                    (true, true) => {
                        let word = |dx: u8, dy: u8| corners[usize::from(dy) * 2 + usize::from(dx)];
                        for (xr, texel, m) in texels {
                            *texel = narrow(match PALETTE[yr][xr][m] {
                                Pick::A(dx, dy) => word(dx, dy).a8,
                                Pick::B(dx, dy) => word(dx, dy).b8,
                                Pick::MostlyA => blend(corners[0].a8, corners[0].b8, 3),
                                Pick::MostlyB => blend(corners[0].a8, corners[0].b8, 5),
                            });
                        }
                    }
                }
            }
            let length = columns.len();
            out[y * width + first..][..length].copy_from_slice(&row[kept..][..length]);
        }
    }
}

/// Equation 10's 5.4 fixed-point colour `C` to 8 bits as `floor(C / 2) +
/// floor(C / 64)`, and its 4.4 alpha as `C + floor(C / 16)` (24.2.4).
fn to_8bit(sum: Lanes) -> Lanes {
    (sum >> 1 & Wrapping(0x0000_00FF_00FF_00FF))
        + (sum >> 6 & Wrapping(0x0000_0007_0007_0007))
        + (sum & Wrapping(0xFFFF_0000_0000_0000))
        + (sum >> 4 & Wrapping(0x000F_0000_0000_0000))
}

#[cfg(test)]
mod tests;
