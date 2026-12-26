//! The desktop's half of [`crate::playlist::Playlist`]: the order applied to the pool's
//! numbering, resolved on the fetch worker, which knows the listing.

use crate::shuffle::MusicOrder;
use crate::*;

/// The seed a shuffle starts from until the host gives it one; tests rely on it being fixed.
pub(crate) const DEFAULT_SEED: u64 = 0x5348_5546_464C_4531;

impl Audio {
    /// Plays the race playlist in `order` from the next song on. A song fetched ahead for the
    /// old order is dropped; the one playing goes on.
    pub fn set_music_order(&mut self, order: MusicOrder) {
        if self.race_order.set_order(order) {
            self.race_prefetch = None;
        }
    }

    /// Seeds the shuffle from something the host has and the simulation does not (the clock).
    pub fn seed_music_shuffle(&mut self, seed: u64) {
        self.race_order.reseed(seed);
    }

    /// The playlist is on `index`: remembered for the shuffle's "previous" and its cycle.
    pub(super) fn set_race_index(&mut self, index: usize) {
        self.race_index = Some(index);
        self.race_order.landed(index);
    }

    /// The playlist's length as far as the frame thread knows it.
    fn known_playlist_len(&self, discs: &MusicDiscs) -> usize {
        pool::playlist_len(&discs.pool, self.race_tracks)
    }

    /// What follows the song at `index`, without moving: for the fetch ahead.
    pub(super) fn peek_next_race_pick(&mut self, discs: &MusicDiscs, index: usize) -> RacePick {
        let len = self.known_playlist_len(discs);
        self.race_order.peek_next(index, len).into()
    }

    /// What follows the song at `index`, moving the playlist on to it.
    pub(super) fn take_next_race_pick(&mut self, discs: &MusicDiscs, index: usize) -> RacePick {
        let len = self.known_playlist_len(discs);
        self.race_order.take_next(index, len).into()
    }

    /// The song played before the one at `index`, moving the playlist back to it; `None` under
    /// Random when nothing earlier is remembered.
    pub(super) fn take_previous_race_pick(
        &mut self,
        discs: &MusicDiscs,
        index: usize,
    ) -> Option<RacePick> {
        let len = self.known_playlist_len(discs);
        self.race_order.take_previous(index, len).map(Into::into)
    }

    /// The first song of a run: the saved place if there is one and it holds, else the disc's
    /// own first race song, or under Random a song drawn on the worker.
    pub(super) fn first_race_pick(&mut self) -> RacePick {
        let saved = self.pending_restore.take();
        RacePick::from(self.race_order.first()).checking(saved)
    }
}

#[cfg(test)]
mod tests;
