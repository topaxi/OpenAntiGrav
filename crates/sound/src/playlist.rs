//! Which song of a race playlist plays: the laws every host shares, with no disc, mixer or
//! thread.

use crate::MUSIC_TRACK;
use crate::shuffle::{MusicOrder, Shuffle};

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

/// A song to play, as far as it can be said without the playlist's length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    /// This track.
    Exact(usize),
    /// The track after this one, wrapping.
    After(usize),
    /// The track before this one, wrapping.
    Before(usize),
    /// A run's first race: one past [`MUSIC_TRACK`] where the menu plays a track of the
    /// soundtrack, so the race does not restart it; else [`MUSIC_TRACK`].
    FirstRace,
    /// A run's first race under a random order, drawn from this seed; never the menu's track
    /// where the menu plays one.
    Random(u64),
}

impl Pick {
    /// The index in a playlist of `len` songs.
    #[must_use]
    pub fn resolve(self, len: usize, menu_plays_a_track: bool) -> usize {
        match self {
            Self::Exact(index) => index,
            Self::After(index) => next_index(index, len),
            Self::Before(index) => previous_index(index, len),
            Self::FirstRace if menu_plays_a_track => next_index(MUSIC_TRACK, len),
            Self::FirstRace => MUSIC_TRACK,
            Self::Random(seed) => random_first_index(seed, len, menu_plays_a_track),
        }
    }

    /// The index this names with no length known.
    #[must_use]
    pub fn known(self, menu_plays_a_track: bool) -> Option<usize> {
        match self {
            Self::Exact(index) => Some(index),
            Self::FirstRace if !menu_plays_a_track => Some(MUSIC_TRACK),
            _ => None,
        }
    }
}

/// The order setting and the deck it plays by.
#[derive(Debug, Clone)]
pub struct Playlist {
    order: MusicOrder,
    shuffle: Shuffle,
}

impl Playlist {
    /// A playlist in `order`, shuffling from `seed`.
    #[must_use]
    pub fn new(order: MusicOrder, seed: u64) -> Self {
        Self {
            order,
            shuffle: Shuffle::new(seed),
        }
    }

    /// Plays in `order` from the next song on; whether that changed it.
    pub fn set_order(&mut self, order: MusicOrder) -> bool {
        let changed = self.order != order;
        self.order = order;
        changed
    }

    /// Reseeds the shuffle.
    pub fn reseed(&mut self, seed: u64) {
        self.shuffle.reseed(seed);
    }

    /// The playlist is on `index`: remembered for "previous" and the shuffle's cycle.
    pub fn landed(&mut self, index: usize) {
        self.shuffle.landed(index);
    }

    fn random(&self) -> bool {
        self.order == MusicOrder::Random
    }

    /// What follows the song at `index` of `len`, without moving.
    pub fn peek_next(&mut self, index: usize, len: usize) -> Pick {
        match self.shuffle_next(len, Shuffle::peek_next) {
            Some(next) => Pick::Exact(next),
            None => Pick::After(index),
        }
    }

    /// What follows the song at `index` of `len`, moving on to it.
    pub fn take_next(&mut self, index: usize, len: usize) -> Pick {
        match self.shuffle_next(len, Shuffle::advance) {
            Some(next) => Pick::Exact(next),
            None => Pick::After(index),
        }
    }

    fn shuffle_next(
        &mut self,
        len: usize,
        draw: fn(&mut Shuffle, usize) -> Option<usize>,
    ) -> Option<usize> {
        self.random()
            .then(|| draw(&mut self.shuffle, len))
            .flatten()
    }

    /// The song before the one at `index` of `len`, moving back to it; `None` under Random
    /// when nothing earlier is remembered.
    pub fn take_previous(&mut self, index: usize, len: usize) -> Option<Pick> {
        if !self.random() {
            return Some(Pick::Before(index));
        }
        self.shuffle.previous(len).map(Pick::Exact)
    }

    /// The first song of a run with no saved place.
    pub fn first(&mut self) -> Pick {
        if self.random() {
            Pick::Random(self.shuffle.draw_seed())
        } else {
            Pick::FirstRace
        }
    }
}
