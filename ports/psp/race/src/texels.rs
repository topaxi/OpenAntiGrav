//! Textures the program makes itself, in the order the graphics chip reads fastest.
//! Nothing here calls the PSP, so the tests run on the desktop:
//! `rustc --edition 2024 --test race/src/texels.rs -o target/texels && target/texels`.

extern crate alloc;

use alloc::vec::Vec;

/// Puts rows of `row` sixteens of bytes into the chip's blocks, sixteen bytes wide and eight
/// rows high, one after another: neighbours below each other are then near in memory, too.
/// Rows past the last whole eight stay as they are.
///
/// The same order as `oag_formats::swizzle::swizzle`, kept apart because that one fills a
/// second buffer and this works where the texels already lie, which a race's loading has no
/// room to do twice.
pub fn into_blocks<Sixteen: Copy>(texels: &mut [Sixteen], row: usize) {
    let mut rows = Vec::new();
    for eight in texels.chunks_exact_mut(row * 8) {
        rows.clear();
        rows.extend_from_slice(eight);
        for (at, sixteen) in rows.iter().enumerate() {
            eight[at % row * 8 + at / row] = *sixteen;
        }
    }
}

/// The RGBA8888 texel at `x`, `y` of pixels that [`into_blocks`] rearranged, `row` bytes a row.
pub fn block_texel(rgba: &[u8], row: usize, x: usize, y: usize) -> [u8; 4] {
    let sixteen = y / 8 * (row / 16) * 8 + x / 4 * 8 + y % 8;
    let at = sixteen * 16 + x % 4 * 4;
    let p = &rgba[at..at + 4];
    [p[0], p[1], p[2], p[3]]
}

/// Whether [`into_blocks`] gives what the chip reads of `rows` rows of `row` sixteens. One block
/// across has the same order both ways; past that the chip reads whole blocks alone.
pub fn has_blocks(row: usize, rows: usize) -> bool {
    row == 1 || row > 1 && rows.is_multiple_of(8)
}

/// RGBA8888 `texels` as their colours and a byte a texel, or `None` past 256 colours.
pub fn indexed(texels: &[u8]) -> Option<(Vec<[u8; 4]>, Vec<u8>)> {
    // Colour number plus one by a hash of the colour; nought is free.
    let mut slots = [0_u16; 1024];
    let mut colours: Vec<[u8; 4]> = Vec::new();
    let mut indices = Vec::with_capacity(texels.len() / 4);
    for texel in texels.chunks_exact(4) {
        let colour = [texel[0], texel[1], texel[2], texel[3]];
        let mut slot = (u32::from_le_bytes(colour).wrapping_mul(0x9E37_79B1) >> 22) as usize;
        let index = loop {
            match usize::from(slots[slot]) {
                0 if colours.len() == 256 => return None,
                0 => {
                    colours.push(colour);
                    slots[slot] = colours.len() as u16;
                    break colours.len() - 1;
                }
                found if colours[found - 1] == colour => break found - 1,
                _ => slot = (slot + 1) % slots.len(),
            }
        };
        indices.push(index as u8);
    }
    Some((colours, indices))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_is_eight_rows_high_and_the_next_is_beside_it() {
        // Two blocks wide and two high, each sixteen named by its row and column.
        let mut texels: Vec<u128> = (0..32).map(|i| i / 2 * 10 + i % 2).collect();
        into_blocks(&mut texels, 2);
        assert_eq!(texels[..9], [0, 10, 20, 30, 40, 50, 60, 70, 1]);
        assert_eq!(texels[16..18], [80, 90]);
        assert_eq!(texels[31], 151);
    }

    #[test]
    fn a_texel_is_found_where_the_blocks_put_it() {
        // Three sixteens across and two blocks high, each byte told apart by its place.
        let (row, rows) = (48, 16);
        let linear: Vec<u8> = (0..row * rows).map(|i| (i * 7 % 251) as u8).collect();
        let mut sixteens: Vec<[u8; 16]> = linear
            .chunks_exact(16)
            .map(|s| s.try_into().unwrap())
            .collect();
        into_blocks(&mut sixteens, row / 16);
        let blocks: Vec<u8> = sixteens.concat();
        for y in 0..rows {
            for x in 0..row / 4 {
                assert_eq!(block_texel(&blocks, row, x, y), linear[y * row + x * 4..][..4]);
            }
        }
    }

    #[test]
    fn a_level_without_whole_blocks_has_none() {
        assert!(has_blocks(1, 4) && has_blocks(2, 8) && has_blocks(32, 64));
        assert!(!has_blocks(2, 4) && !has_blocks(4, 12) && !has_blocks(0, 8));
    }

    #[test]
    fn a_palette_gives_back_every_colour_and_has_no_257th() {
        let texels = |many: u32| -> Vec<u8> {
            (0..2048_u32)
                .flat_map(|i| (i * 7 % many).wrapping_mul(0x0100_0113).to_le_bytes())
                .collect()
        };
        for many in [1, 16, 256] {
            let (colours, indices) = indexed(&texels(many)).unwrap();
            assert_eq!(colours.len(), many as usize);
            let back: Vec<u8> = indices
                .iter()
                .flat_map(|&i| colours[usize::from(i)])
                .collect();
            assert_eq!(back, texels(many));
        }
        assert!(indexed(&texels(257)).is_none());
    }
}
