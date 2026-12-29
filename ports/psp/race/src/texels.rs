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

/// Whether [`into_blocks`] gives what the chip reads of `rows` rows of `row` sixteens. One block
/// across has the same order both ways; past that the chip reads whole blocks alone.
pub fn has_blocks(row: usize, rows: usize) -> bool {
    row == 1 || row > 1 && rows.is_multiple_of(8)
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
    fn a_level_without_whole_blocks_has_none() {
        assert!(has_blocks(1, 4) && has_blocks(2, 8) && has_blocks(32, 64));
        assert!(!has_blocks(2, 4) && !has_blocks(4, 12) && !has_blocks(0, 8));
    }
}
