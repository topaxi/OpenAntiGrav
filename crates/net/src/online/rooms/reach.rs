//! A member whose way to the room's host is still being tried
//! (`docs/architecture/adr/0125-a-host-behind-a-router-is-reached-by-udp-hole-punching.md`): they
//! hold a place and read as not ready, so no race starts on the answer.

use super::{ClientId, NO_PATH, Rooms};
use crate::wire::online::{Message, Refusal};

impl Rooms {
    /// `id`, who just joined, has yet to show that they can reach the host.
    pub fn reaching(&mut self, id: ClientId) {
        self.reaching.insert(id);
    }

    /// `id` reached the host: their ready counts.
    pub fn reached(&mut self, id: ClientId) {
        if !self.reaching.remove(&id) {
            return;
        }
        if let Some(index) = self.room_of(id).and_then(|room| self.room_index(room)) {
            self.push_room(index);
            self.try_rematch(index);
        }
    }

    /// `id` cannot reach the host: they are out of the room, and told why.
    pub fn unreachable(&mut self, id: ClientId) {
        if !self.reaching.contains(&id) {
            return;
        }
        self.leave(id, NO_PATH);
        self.say(
            id,
            Message::Rejected {
                code: Refusal::NoPath,
                text: NO_PATH.to_string(),
            },
        );
    }
}
