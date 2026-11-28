//! Hand-built words, one test per clause of the Khronos Data Format
//! Specification 1.4 chapter 24, the expected texels worked out from the text.

use super::*;

/// The colour fields of one word, before packing.
#[derive(Clone, Copy, Default)]
struct Fields {
    /// Bit 63.
    opaque: bool,
    /// Bits 62..48, Colour B as Table 194 lays it out.
    b: u32,
    /// Bit 47.
    h: bool,
    /// Bits 46..33, Colour A as Table 194 lays it out.
    a: u32,
    /// Bit 32.
    m: bool,
    /// Bits 31..0.
    modulation: u32,
}

impl Fields {
    fn pack(self) -> u64 {
        (u64::from(self.opaque) << 63)
            | (u64::from(self.b & 0x7FFF) << 48)
            | (u64::from(self.h) << 47)
            | (u64::from(self.a & 0x3FFF) << 33)
            | (u64::from(self.m) << 32)
            | u64::from(self.modulation)
    }
}

/// Opaque Colour B: `R5 G5 B5` (Table 194, `Op = 1`).
fn opaque_b(r: u32, g: u32, b: u32) -> u32 {
    (r << 10) | (g << 5) | b
}

/// Opaque Colour A: `R5 G5 B4` (Table 194, `Op = 1`).
fn opaque_a(r: u32, g: u32, b: u32) -> u32 {
    (r << 9) | (g << 4) | b
}

/// Translucent Colour B: `A3 R4 G4 B4` (Table 194, `Op = 0`).
fn translucent_b(a: u32, r: u32, g: u32, b: u32) -> u32 {
    (a << 12) | (r << 8) | (g << 4) | b
}

/// Translucent Colour A: `A3 R4 G4 B3` (Table 194, `Op = 0`).
fn translucent_a(a: u32, r: u32, g: u32, b: u32) -> u32 {
    (a << 11) | (r << 7) | (g << 3) | b
}

/// Every texel of a block taking modulation value `value` (Table 187).
fn all(value: u32) -> u32 {
    (0..16).fold(0, |acc, i| acc | (value << (2 * i)))
}

/// Sets texel `(x, y)` of a block's modulation to `value` (Table 187).
fn set(modulation: &mut u32, x: usize, y: usize, value: u32) {
    let shift = 2 * (y * 4 + x);
    *modulation = (*modulation & !(3 << shift)) | (value << shift);
}

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

/// One opaque word, red A and blue B, as a 4x4 level.
fn one_word(modulation: u32, m: bool) -> Vec<[u8; 4]> {
    let word = Fields {
        opaque: true,
        a: opaque_a(31, 0, 0),
        b: opaque_b(0, 0, 31),
        m,
        modulation,
        ..Fields::default()
    }
    .pack();
    decode_linear(&[word], 4, 4).expect("one word is a 4x4 level")
}

/// 24.2.4/Equation 10 and Table 190's standard weights 0, 3, 5, 8, blended by
/// Equation 11. A one-word level wraps onto itself (24.2.3), so Image A is
/// Colour A everywhere: 31 x 16 = 496 is `496 / 2 + 496 / 64 = 255`.
#[test]
fn standard_bilinear_weights_are_0_3_5_8_of_eight() {
    assert!(one_word(all(0b00), false).iter().all(|t| *t == RED));
    assert!(one_word(all(0b11), false).iter().all(|t| *t == BLUE));
    // (255 * 5 + 0 * 3) / 8 = 159; (0 * 5 + 255 * 3) / 8 = 95.
    assert!(
        one_word(all(0b01), false)
            .iter()
            .all(|t| *t == [159, 0, 95, 255])
    );
    assert!(
        one_word(all(0b10), false)
            .iter()
            .all(|t| *t == [95, 0, 159, 255])
    );
}

/// Table 190's punch-through weights 0, 4, -, 8, and 24.4: a `0b10` texel in
/// punch-through mode is transparent black, however opaque its colours.
#[test]
fn punch_through_texels_are_transparent_black_in_pvrtc2() {
    assert!(one_word(all(0b10), true).iter().all(|t| *t == [0, 0, 0, 0]));
    assert!(
        one_word(all(0b01), true)
            .iter()
            .all(|t| *t == [127, 0, 127, 255])
    );
    assert!(one_word(all(0b00), true).iter().all(|t| *t == RED));
    assert!(one_word(all(0b11), true).iter().all(|t| *t == BLUE));
}

/// Table 187: texel `(x, y)` of the block reads modulation bits `2(4y + x) + 1 ..
/// 2(4y + x)`.
#[test]
fn modulation_bits_run_row_by_row_from_bit_zero() {
    let mut modulation = 0;
    set(&mut modulation, 3, 1, 0b11);
    let texels = one_word(modulation, false);
    for (i, texel) in texels.iter().enumerate() {
        let expected = if i == 4 + 3 { BLUE } else { RED };
        assert_eq!(*texel, expected, "texel {i}");
    }
}

/// 24.2.4 and 24.4: 4-bit channels replicate to `C3C2C1C0C3`, 3-bit ones to
/// `C2C1C0C2C1`; Colour A's 3-bit alpha pads with 0 and Colour B's with 1.
#[test]
fn translucent_colours_expand_by_replication_and_pad_alpha_by_colour() {
    let word = |modulation| {
        Fields {
            opaque: false,
            a: translucent_a(0b101, 0b1000, 0b0001, 0b100),
            b: translucent_b(0b000, 0b1111, 0b0110, 0b0011),
            modulation,
            ..Fields::default()
        }
        .pack()
    };
    // A: r 0b1000 -> 0b10001 (17), g 0b0001 -> 0b00010 (2), b 0b100 -> 0b10010
    // (18), alpha 0b101 -> 0b1010 (10). To 8 bits: 17 -> 140, 2 -> 16, 18 -> 148,
    // 10 -> 170.
    let a = decode_linear(&[word(all(0b00))], 4, 4).unwrap();
    assert!(a.iter().all(|t| *t == [140, 16, 148, 170]), "{:?}", a[0]);
    // B: r 0b1111 -> 31, g 0b0110 -> 0b01100 (12), b 0b0011 -> 0b00110 (6), alpha
    // 0b000 -> 0b0001. To 8 bits: 255, 99, 49, 17.
    let b = decode_linear(&[word(all(0b11))], 4, 4).unwrap();
    assert!(b.iter().all(|t| *t == [255, 99, 49, 17]), "{:?}", b[0]);
}

/// 24.2.3/Equation 10: the colour sample of `W(X, Y)` sits on texel `(4X + 2,
/// 4Y + 2)`, halfway between two samples is half of each, and the left edge
/// wraps to the right-hand word.
#[test]
fn colours_interpolate_between_sample_centres_and_wrap_toroidally() {
    let red = Fields {
        opaque: true,
        a: opaque_a(31, 0, 0),
        ..Fields::default()
    }
    .pack();
    let black = Fields {
        opaque: true,
        ..Fields::default()
    }
    .pack();
    let texels = decode_linear(&[red, black], 8, 4).unwrap();
    let red_at = |x: usize| texels[2 * 8 + x][0];
    // Sample centres.
    assert_eq!(red_at(2), 255);
    assert_eq!(red_at(6), 0);
    // xr = 2 of 4 between them: 31 x 2 x 4 = 248, 248 / 2 + 248 / 64 = 127.
    assert_eq!(red_at(4), 127);
    // xr = 1: 31 x 3 x 4 = 372, 186 + 5 = 191.
    assert_eq!(red_at(3), 191);
    // x = 0 reads XLow = -1, which wraps to the black word: xr = 2, same as x = 4.
    assert_eq!(red_at(0), 127);
    // A single row of words wraps onto itself vertically: every row agrees.
    for y in 0..4 {
        assert_eq!(texels[y * 8 + 4][0], 127, "row {y}");
    }
}

/// A 2x2 grid of opaque words, each with its own A and B, all texels at
/// modulation 0, for the hard-transition modes.
struct Quad {
    fields: [Fields; 4],
}

impl Quad {
    fn new() -> Self {
        let colour = |i: u32| Fields {
            opaque: true,
            // Each word's A and B differ in every channel from every other
            // word's, so a pick is identifiable.
            a: opaque_a(4 + i, 8 + i, 1 + i),
            b: opaque_b(20 + i, 24 + i, 12 + i),
            ..Fields::default()
        };
        Self {
            fields: [colour(0), colour(1), colour(2), colour(3)],
        }
    }

    fn word(&mut self, x: usize, y: usize) -> &mut Fields {
        &mut self.fields[y * 2 + x]
    }

    fn decode(&self) -> Vec<[u8; 4]> {
        let words: Vec<u64> = self.fields.iter().map(|f| f.pack()).collect();
        decode_linear(&words, 8, 8).unwrap()
    }

    /// Colour A or B of word `(x, y)` in ARGB8888 (24.4.3's two replications).
    fn colour(&self, x: usize, y: usize, a: bool) -> [u8; 4] {
        to_8888(Word::new(self.fields[y * 2 + x].pack()).pick(a))
    }
}

impl Word {
    fn pick(&self, a: bool) -> Color4555 {
        if a { self.a } else { self.b }
    }
}

/// 24.4.2: with `H` set and `M` clear, a texel blends its own word's colours,
/// not the upscaled images. `H` is read from `W(XLow, YLow)` (Figure 64's
/// region), so texel `(5, 5)` follows word `(0, 0)`'s flag but word `(1, 1)`'s
/// colours.
#[test]
fn non_interpolated_mode_uses_the_texel_s_own_word() {
    let mut quad = Quad::new();
    let bilinear = quad.decode();
    quad.word(0, 0).h = true;
    let hard = quad.decode();
    assert_eq!(hard[3 * 8 + 3], quad.colour(0, 0, true));
    assert_ne!(bilinear[3 * 8 + 3], quad.colour(0, 0, true));
    assert_eq!(hard[5 * 8 + 5], quad.colour(1, 1, true));
    assert_ne!(bilinear[5 * 8 + 5], quad.colour(1, 1, true));
    // Texel (1, 1) has XLow = YLow = -1, word (1, 1) after the wrap, whose H is
    // clear: still bilinear.
    assert_eq!(hard[8 + 1], bilinear[8 + 1]);
    // Standard weights apply (24.4.2): 0b11 is Colour B.
    let mut modulation = 0;
    set(&mut modulation, 2, 2, 0b11);
    quad.word(0, 0).modulation = modulation;
    assert_eq!(quad.decode()[2 * 8 + 2], quad.colour(0, 0, false));
}

/// A local palette pick: the word's offset from `(XLow, YLow)`, and Colour A
/// when true.
type Expected = (usize, usize, bool);

/// 24.4.3, Table 196, cells the test names. Every texel of the region
/// `(2..6, 2..6)` takes `XLow = YLow = 0`, so word `(0, 0)`'s `H` governs it and
/// each texel's own word's `M` picks local palette.
#[test]
fn local_palette_picks_follow_table_196() {
    // ((xr, yr), modulation, the colour Table 196 names).
    let cases: [((usize, usize), u32, Expected); 10] = [
        ((0, 0), 0, (0, 0, true)),
        ((0, 0), 3, (0, 0, false)),
        ((1, 0), 2, (1, 0, true)),
        ((3, 0), 3, (1, 0, false)),
        ((3, 1), 0, (1, 1, true)),
        ((1, 1), 3, (0, 1, false)),
        ((2, 2), 1, (1, 1, false)),
        ((3, 2), 2, (1, 0, true)),
        ((2, 3), 0, (1, 1, true)),
        ((3, 3), 3, (1, 0, false)),
    ];
    for ((xr, yr), value, (wx, wy, a)) in cases {
        let mut quad = Quad::new();
        for f in &mut quad.fields {
            f.m = true;
        }
        quad.word(0, 0).h = true;
        let (x, y) = (2 + xr, 2 + yr);
        set(&mut quad.word(x / 4, y / 4).modulation, x % 4, y % 4, value);
        let texel = quad.decode()[y * 8 + x];
        assert_eq!(
            texel,
            quad.colour(wx, wy, a),
            "(xr {xr}, yr {yr}) modulation {value}"
        );
    }
}

/// Table 196's `(0, 0)` cell keeps standard bilinear's blends:
/// `floor((5A + 3B) / 8)` and `floor((3A + 5B) / 8)` of `W(XLow, YLow)`.
#[test]
fn local_palette_origin_blends_five_three() {
    for (value, weight) in [(1, 3), (2, 5)] {
        let mut quad = Quad::new();
        for f in &mut quad.fields {
            f.m = true;
        }
        quad.word(0, 0).h = true;
        set(&mut quad.word(0, 0).modulation, 2, 2, value);
        let a = quad.colour(0, 0, true);
        let b = quad.colour(0, 0, false);
        let expected: [u8; 4] = std::array::from_fn(|c| {
            ((u32::from(a[c]) * (8 - weight) + u32::from(b[c]) * weight) / 8) as u8
        });
        assert_eq!(quad.decode()[2 * 8 + 2], expected, "modulation {value}");
    }
}

/// 24.4.3: "the column xr = 0 has no contribution from words W(XLow + 1, ..)
/// and row yr = 0 has no contribution from words W(.., YLow + 1)". Holds for the
/// table read as `(xr, yr)` headers; the transposed reading breaks it.
#[test]
fn table_196_honours_the_stated_column_and_row_invariant() {
    let offset = |pick: Pick| match pick {
        Pick::A(dx, dy) | Pick::B(dx, dy) => (dx, dy),
        Pick::MostlyA | Pick::MostlyB => (0, 0),
    };
    for (yr, row) in PALETTE.iter().enumerate() {
        for (xr, cell) in row.iter().enumerate() {
            for pick in cell {
                let (dx, dy) = offset(*pick);
                assert!(xr != 0 || dx == 0, "({xr}, {yr}) reads XLow + 1");
                assert!(yr != 0 || dy == 0, "({xr}, {yr}) reads YLow + 1");
            }
        }
    }
    // The transposed table breaks it, so the test can tell the two apart.
    let transposed_breaks = (0..4).any(|yr| {
        (0..4).any(|xr| {
            PALETTE[xr][yr]
                .iter()
                .any(|p| (xr == 0 && offset(*p).0 == 1) || (yr == 0 && offset(*p).1 == 1))
        })
    });
    assert!(transposed_breaks);
}

/// 24.2.2's reflected Morton offset, transcribed from the specification's own
/// listing: `y` in the low bit of each interleaved pair, the longer axis's
/// remaining bits appended.
fn reflected_morton(x: u32, y: u32, across: u32, down: u32) -> u32 {
    let min = across.min(down);
    let (mut offset, mut shift, mut mask) = (0, 0, 1);
    while mask < min {
        offset |= ((y & mask) | ((x & mask) << 1)) << shift;
        shift += 1;
        mask <<= 1;
    }
    offset | ((x | y) >> shift) << (shift * 2)
}

/// The `.gxt` word order: a 16x8 level (4x2 words) whose words each carry a
/// distinct flat colour lands every colour on its own block.
#[test]
fn gxt_words_are_untwiddled_before_decoding() {
    let (across, down) = (4u32, 2u32);
    let mut data = vec![0u8; (across * down) as usize * WORD_LEN];
    let colour = |x: u32, y: u32| opaque_a(x * 8, y * 16, 0);
    for y in 0..down {
        for x in 0..across {
            let word = Fields {
                opaque: true,
                // Non-interpolated, so each block shows its own word.
                h: true,
                a: colour(x, y),
                ..Fields::default()
            }
            .pack();
            let at = reflected_morton(x, y, across, down) as usize * WORD_LEN;
            data[at..at + WORD_LEN].copy_from_slice(&word.to_le_bytes());
        }
    }
    let texels = decode_ii_4bpp(&data, 16, 8).unwrap();
    for y in 0..down {
        for x in 0..across {
            let texel = texels[(y * 4 + 1) as usize * 16 + (x * 4 + 1) as usize];
            let expected = [five_to_eight(x * 8), five_to_eight(y * 16), 0, 255];
            assert_eq!(texel, expected, "block ({x}, {y})");
        }
    }
}

/// 24.4: sizes need not be multiples of four, and the grid is not padded to two
/// words. A short buffer is refused, a long one (a level floored at
/// `MIN_LEVEL_LEN`) is read for its own words only.
#[test]
fn level_sizes_are_any_and_short_data_is_refused() {
    let word = Fields {
        opaque: true,
        a: opaque_a(31, 0, 0),
        ..Fields::default()
    }
    .pack();
    let mut padded = word.to_le_bytes().to_vec();
    padded.extend_from_slice(&[0xFF; 8]);
    let texels = decode_ii_4bpp(&padded, 2, 3).unwrap();
    assert_eq!(texels, vec![RED; 6]);
    assert_eq!(decode_ii_4bpp(&padded[..7], 2, 3), None);
    assert_eq!(decode_ii_4bpp(&padded, 8, 4).map(|t| t.len()), Some(32));
    assert_eq!(decode_ii_4bpp(&padded, 8, 8), None);
}

/// A zero side is not a level the specification describes: no texels, and no
/// panic on the empty word grid.
#[test]
fn a_zero_side_decodes_to_no_texels() {
    let word = [0u8; WORD_LEN];
    for (width, height) in [(0, 0), (0, 8), (8, 0)] {
        assert_eq!(decode_ii_4bpp(&word, width, height), Some(Vec::new()));
        assert_eq!(decode_ii_4bpp(&[], width, height), Some(Vec::new()));
        assert_eq!(decode_linear(&[], width, height), Some(Vec::new()));
    }
}

/// `SplitMix64`, for words the specification's modes all appear in.
fn next_word(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Pins every texel of random words in all four modes, over sizes that are not
/// multiples of four, one word wide, and wider than their grid's wrap. The
/// shipped textures reach only two modes (`docs/formats/pvrtc.md`, "Census and
/// ground truth"), so the disc cannot catch a change to the other two. The
/// constant is this decoder's own output: it says a change moved a texel, not
/// that the texel was right.
#[test]
fn random_surfaces_in_every_mode_decode_to_the_pinned_texels() {
    const H: u64 = 1 << 47;
    const M: u64 = 1 << 32;
    // Flags as the random word has them, then every word forced to each mode.
    let forced = [None, Some(0), Some(M), Some(H), Some(H | M)];
    let sides: [u32; 13] = [1, 2, 3, 4, 5, 6, 8, 9, 12, 13, 16, 20, 32];
    let mut state = 0;
    let mut hash = 0xCBF2_9CE4_8422_2325u64;
    for flags in forced {
        for width in sides {
            for height in sides {
                let count = width.div_ceil(4) * height.div_ceil(4);
                let words: Vec<u64> = (0..count)
                    .map(|_| {
                        let word = next_word(&mut state);
                        flags.map_or(word, |f| word & !(H | M) | f)
                    })
                    .collect();
                let texels = decode_linear(&words, width, height).unwrap();
                assert_eq!(texels.len(), (width * height) as usize);
                for byte in texels.into_flattened() {
                    hash = (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01B3);
                }
            }
        }
    }
    assert_eq!(hash, 0xB0A9_2670_483E_6878, "{hash:#018x}");
}
