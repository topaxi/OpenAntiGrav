//! What the rooms count for the day's visits ([`super::super::visits`]): rooms opened, and
//! rooms closed that no race ever came up in.

use super::Rooms;

/// The rooms opened and closed since the last [`Rooms::take_tally`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tally {
    /// Rooms made, server-run and player-hosted.
    pub opened: u64,
    /// Of the rooms removed, those no race came up in.
    pub closed_without_race: u64,
}

impl Rooms {
    /// The counts since the last call, and resets them.
    pub fn take_tally(&mut self) -> Tally {
        std::mem::take(&mut self.tally)
    }

    /// The rooms in line for a race slot.
    pub fn waiting(&self) -> impl Iterator<Item = u32> {
        self.queue.iter().copied()
    }

    /// A race of `room` came up and its people were sent to it.
    pub fn raced(&mut self, room: u32) {
        if let Some(index) = self.room_index(room) {
            self.rooms[index].raced = true;
        }
    }

    /// Before the room at `index` is removed.
    pub(super) fn count_closed(&mut self, index: usize) {
        if !self.rooms[index].raced {
            self.tally.closed_without_race += 1;
        }
    }
}
