//! Whose room the next free race slot goes to
//! (`docs/networking/server-roadmap.md`, "What a stranger costs before the session").
//!
//! A room whose address (its owner's when it joined the line) already has a race up, or lately
//! had one nobody loaded into, waits behind the rooms of other addresses. It is never refused: with nobody else waiting it
//! starts at once.

use std::collections::BTreeMap;
use std::net::IpAddr;

use super::{ClientId, Rooms};

/// How long an address waits behind others after a race of its that nobody loaded. Chosen.
pub const UNLOADED_WAIT_MS: u64 = 5 * 60 * 1_000;

/// What the rule remembers.
#[derive(Debug, Default)]
pub(super) struct Turns {
    /// The address each room in line, or just taken off it, is counted as.
    queued_as: BTreeMap<u32, IpAddr>,
    /// The room holding a slot and its owner's address when it got it.
    running: BTreeMap<u32, IpAddr>,
    /// Addresses that had a race nobody loaded, and when that stops counting.
    unloaded: BTreeMap<IpAddr, u64>,
}

/// Whether a race's ending says nobody loaded into it.
fn nobody_loaded(reason: &str) -> bool {
    reason.starts_with(crate::ended::NOT_LOADED)
        || reason.starts_with(crate::ended::TIMED_OUT)
        || reason == crate::ended::EVERY_PERSON_LEFT
}

impl Rooms {
    /// Where a connected person is, as one address stands for them (an IPv6 one by its /64).
    pub fn lives_at(&mut self, id: ClientId, origin: IpAddr) {
        if let Some(person) = self.people.get_mut(&id) {
            person.origin = Some(origin);
        }
    }

    /// Puts `room` in line, counted as where its owner is now, whoever owns it later.
    pub(super) fn join_line(&mut self, room: u32) {
        let queue = &self.queue;
        self.turns.queued_as.retain(|held, _| queue.contains(held));
        let owner = self
            .room_index(room)
            .and_then(|index| self.rooms[index].members.first());
        match owner.and_then(|owner| self.people.get(&owner.client)?.origin) {
            Some(origin) => self.turns.queued_as.insert(room, origin),
            None => self.turns.queued_as.remove(&room),
        };
        self.queue.push_back(room);
    }

    fn waits_behind_others(&self, room: u32) -> bool {
        self.turns.queued_as.get(&room).is_some_and(|&origin| {
            self.turns.running.values().any(|&held| held == origin)
                || self
                    .turns
                    .unloaded
                    .get(&origin)
                    .is_some_and(|&until| self.now < until)
        })
    }

    /// `room`'s number in line, counting from 1: the rooms that need not wait come first.
    pub(super) fn place_in_line(&self, room: u32) -> u16 {
        let in_order = |waits| {
            self.queue
                .iter()
                .copied()
                .filter(move |&queued| self.waits_behind_others(queued) == waits)
        };
        in_order(false)
            .chain(in_order(true))
            .position(|queued| queued == room)
            .map_or(1, |at| u16::try_from(at + 1).unwrap_or(u16::MAX))
    }

    /// Takes the next room off the queue: the first that need not wait, else the first.
    pub(super) fn next_in_line(&mut self) -> Option<u32> {
        let at = self
            .queue
            .iter()
            .position(|&room| !self.waits_behind_others(room))
            .unwrap_or(0);
        self.queue.remove(at)
    }

    /// `room` got a slot.
    pub(super) fn took_slot(&mut self, room: u32) {
        if let Some(&origin) = self.turns.queued_as.get(&room) {
            self.turns.running.insert(room, origin);
        }
    }

    /// `room`'s slot is free; `reason` is how its race ended, if it had one.
    pub(super) fn left_slot(&mut self, room: u32, reason: Option<&str>) {
        let now = self.now;
        self.turns.unloaded.retain(|_, until| now < *until);
        if let Some(origin) = self.turns.running.remove(&room)
            && reason.is_some_and(nobody_loaded)
        {
            self.turns.unloaded.insert(origin, now + UNLOADED_WAIT_MS);
        }
    }
}
