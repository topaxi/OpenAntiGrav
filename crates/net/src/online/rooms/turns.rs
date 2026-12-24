//! Whose room the next free race slot goes to
//! (`docs/networking/server-roadmap.md`, "What a stranger costs before the session"), and a
//! start that failed on the server's side.
//!
//! A room whose address (its owner's when it joined the line) already has a race up, or had one
//! in the last few minutes, waits behind the rooms of other addresses. It is never refused: with
//! nobody else waiting it starts at once.

use std::collections::BTreeMap;
use std::net::IpAddr;

use super::{ClientId, Rooms, Stage};

/// How long an address waits behind others after a race of its ended. Chosen.
pub const AFTER_RACE_WAIT_MS: u64 = 5 * 60 * 1_000;

/// How often one start is tried again after it failed on the server's side. Chosen.
const START_RETRIES: u8 = 2;

/// Milliseconds before it is tried again: time for the last race's port to be let go. Chosen.
const RETRY_AFTER_MS: u64 = 2_000;

/// What the rule remembers.
#[derive(Debug, Default)]
pub(super) struct Turns {
    /// The address each room in line, or just taken off it, is counted as.
    queued_as: BTreeMap<u32, IpAddr>,
    /// The room holding a slot and its owner's address when it got it.
    running: BTreeMap<u32, IpAddr>,
    /// Addresses that had a race, and when that stops counting.
    raced: BTreeMap<IpAddr, u64>,
    /// How often the start of the room holding a slot was tried again.
    retried: BTreeMap<u32, u8>,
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
        // A Tournament under way keeps its turn: its own last leg is no reason to lose it.
        if self
            .room_index(room)
            .is_some_and(|index| self.in_tournament(index))
        {
            return false;
        }
        self.turns.queued_as.get(&room).is_some_and(|&origin| {
            self.turns.running.values().any(|&held| held == origin)
                || self
                    .turns
                    .raced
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

    /// The race of `room` could not be started, by no fault of its people: it keeps its slot and
    /// is tried again shortly. `false` when it has been tried often enough, or nobody is there to
    /// try it for.
    pub fn start_again(&mut self, room: u32) -> bool {
        let Some(index) = self.room_index(room) else {
            return false;
        };
        if self.closing || self.rooms[index].members.is_empty() {
            return false;
        }
        let retried = self.turns.retried.entry(room).or_default();
        if *retried >= START_RETRIES {
            return false;
        }
        *retried += 1;
        self.rooms[index].stage = Stage::Countdown {
            until: self.now + RETRY_AFTER_MS,
            shown: u32::MAX,
        };
        self.push_room(index);
        true
    }

    /// `room`'s slot is free; `raced` when a race of its ended, which a countdown called off and
    /// a start that failed are not.
    pub(super) fn left_slot(&mut self, room: u32, raced: bool) {
        let now = self.now;
        self.turns.raced.retain(|_, until| now < *until);
        self.turns.retried.remove(&room);
        if let Some(origin) = self.turns.running.remove(&room)
            && raced
        {
            self.turns.raced.insert(origin, now + AFTER_RACE_WAIT_MS);
        }
    }
}
