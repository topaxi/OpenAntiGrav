//! Which song of a race playlist plays: the laws every host shares, with no disc, mixer or
//! thread.

use crate::MUSIC_TRACK;

/// The index one past `index` in a soundtrack of `len` tracks, wrapping.
///
/// A free function so the wrap arithmetic is testable without a disc. `len == 0`
/// leaves `index` alone rather than dividing by zero.
pub fn next_index(index: usize, len: usize) -> usize {
    if len == 0 { index } else { (index + 1) % len }
}

/// The index one before `index` in a soundtrack of `len` tracks, wrapping; the inverse of
/// [`next_index`].
pub fn previous_index(index: usize, len: usize) -> usize {
    if len == 0 {
        index
    } else {
        (index % len + len - 1) % len
    }
}

/// The song a random run opens on: one of `len`, drawn from `seed`, and on a PS2 boot (whose
/// menus loop `MUSIC_TRACK`) never that one. [`MUSIC_TRACK`] when the playlist is unknown.
pub fn random_first_index(seed: u64, len: usize, menu_plays_a_track: bool) -> usize {
    if len == 0 {
        return MUSIC_TRACK;
    }
    let index = oag_core::Rng::new(seed).below(len as u32) as usize;
    if menu_plays_a_track && len > 1 && index == MUSIC_TRACK {
        (index + 1) % len
    } else {
        index
    }
}
