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
pub(crate) fn decode_linear(words: &[u64], width: u32, height: u32) -> Option<Vec<[u8; 4]>> {
    let across = width.div_ceil(4) as usize;
    let down = height.div_ceil(4) as usize;
    if words.len() < across * down {
        return None;
    }
    let words: Vec<Word> = words[..across * down].iter().map(|&w| Word::new(w)).collect();
    let grid = Grid {
        words: &words,
        across,
        down,
    };
    let mut out = Vec::with_capacity(width as usize * height as usize);
    for y in 0..height as usize {
        for x in 0..width as usize {
            out.push(grid.texel(x, y));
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
    a: Color4555,
    b: Color4555,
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
            a,
            b,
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

/// Equation 11 on every channel, alpha included.
fn blend(a: [u8; 4], b: [u8; 4], weight: u32) -> [u8; 4] {
    std::array::from_fn(|c| ((u32::from(a[c]) * (8 - weight) + u32::from(b[c]) * weight) / 8) as u8)
}

struct Grid<'a> {
    words: &'a [Word],
    across: usize,
    down: usize,
}

impl Grid<'_> {
    /// The word at `(x, y)` in words, wrapped toroidally (24.2.3).
    fn word(&self, x: isize, y: isize) -> &Word {
        let x = x.rem_euclid(self.across as isize) as usize;
        let y = y.rem_euclid(self.down as isize) as usize;
        &self.words[y * self.across + x]
    }

    fn texel(&self, x: usize, y: usize) -> [u8; 4] {
        let own = &self.words[(y / 4) * self.across + x / 4];
        let modulation = (own.modulation >> (2 * ((y % 4) * 4 + x % 4))) & 3;
        // 24.2.3: the four samples around the texel.
        let (sx, sy) = (x as isize - 2, y as isize - 2);
        let (x_low, y_low) = (sx.div_euclid(4), sy.div_euclid(4));
        let (xr, yr) = (sx.rem_euclid(4) as usize, sy.rem_euclid(4) as usize);
        let hard = self.word(x_low, y_low).h;
        match (own.m, hard) {
            (false, false) => {
                let (a, b) = self.upscaled(x_low, y_low, xr, yr);
                blend(a, b, BILINEAR[modulation as usize])
            }
            (true, false) => {
                if modulation == 0b10 {
                    // 24.4: transparent black, unlike PVRTC1's 50:50 blend.
                    return [0; 4];
                }
                let (a, b) = self.upscaled(x_low, y_low, xr, yr);
                blend(a, b, PUNCH_THROUGH[modulation as usize])
            }
            (false, true) => blend(to_8888(own.a), to_8888(own.b), BILINEAR[modulation as usize]),
            (true, true) => {
                let color = |dx: u8, dy: u8, pick_a: bool| {
                    let word = self.word(x_low + isize::from(dx), y_low + isize::from(dy));
                    to_8888(if pick_a { word.a } else { word.b })
                };
                match PALETTE[yr][xr][modulation as usize] {
                    Pick::A(dx, dy) => color(dx, dy, true),
                    Pick::B(dx, dy) => color(dx, dy, false),
                    Pick::MostlyA => blend(color(0, 0, true), color(0, 0, false), 3),
                    Pick::MostlyB => blend(color(0, 0, true), color(0, 0, false), 5),
                }
            }
        }
    }

    /// Image A and Image B at the texel: Equation 10 over the four words, then
    /// the 5.4 (colour) and 4.4 (alpha) fixed-point values to 8 bits (24.2.4).
    fn upscaled(&self, x_low: isize, y_low: isize, xr: usize, yr: usize) -> ([u8; 4], [u8; 4]) {
        let (xr, yr) = (xr as u32, yr as u32);
        let corners = [
            (self.word(x_low, y_low), (4 - xr) * (4 - yr)),
            (self.word(x_low + 1, y_low), xr * (4 - yr)),
            (self.word(x_low, y_low + 1), (4 - xr) * yr),
            (self.word(x_low + 1, y_low + 1), xr * yr),
        ];
        let image = |pick: fn(&Word) -> Color4555| -> [u8; 4] {
            std::array::from_fn(|c| {
                let sum: u32 = corners.iter().map(|(w, weight)| pick(w)[c] * weight).sum();
                if c < 3 {
                    (sum / 2 + sum / 64) as u8
                } else {
                    (sum + sum / 16) as u8
                }
            })
        };
        (image(|w| w.a), image(|w| w.b))
    }
}

#[cfg(test)]
mod tests;
