//! The lobby on its way out: it was asked to stop, and lets the races under way finish
//! (`docs/networking/online-lobby.md`, part 15). A room that has not started its race never
//! will, and everyone is told why. A player-hosted race runs on its host's machine and is not
//! the lobby's to stop.

use super::{Rooms, Stage};

/// What a player is told while the server is closing: the note of every room, and the refusal
/// of a new arrival, a new room, a START or a rematch.
pub const CLOSING: &str = "this server is closing: no new race can start";

impl Rooms {
    /// From now on no race starts. Rooms queued or counting down, and any whose launch was
    /// not yet taken, go back to open, and every room is told ([`CLOSING`]).
    pub fn begin_closing(&mut self) {
        if self.closing {
            return;
        }
        self.closing = true;
        while let Some(launch) = self.launches_due.pop_front() {
            if let Some(index) = self.room_index(launch.room) {
                self.cancel_start(index, CLOSING);
            }
        }
        for index in 0..self.rooms.len() {
            self.rooms[index].armed = false;
            if matches!(
                self.rooms[index].stage,
                Stage::Queued | Stage::Countdown { .. }
            ) {
                self.cancel_start(index, CLOSING);
            }
        }
        for index in 0..self.rooms.len() {
            self.push_room(index);
        }
    }

    /// Whether [`Self::begin_closing`] was called.
    #[must_use]
    pub fn closing(&self) -> bool {
        self.closing
    }
}
