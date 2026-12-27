//! A mixed room's race states on their way in: datagram parts put together, the newest whole
//! ones kept until the inputs that lead to them are here
//! (`docs/architecture/adr/0130-a-mixed-room-sends-the-servers-state.md`).

use std::collections::BTreeMap;

use crate::wire::State;

/// How many ticks' states are kept, whole or in parts; past it the oldest go. A lost state costs
/// nothing, the next holds all of it. Chosen: a quarter of a second.
const KEPT: usize = 16;

/// The states heard for ticks the confirmed race has not reached.
#[derive(Debug, Default)]
pub(super) struct States {
    parts: BTreeMap<u32, Vec<Option<Vec<u8>>>>,
}

impl States {
    /// Takes a part of a state for a tick after `confirmed`.
    pub(super) fn hear(&mut self, state: State, confirmed: u32) {
        if state.tick <= confirmed {
            return;
        }
        let parts = self
            .parts
            .entry(state.tick)
            .or_insert_with(|| vec![None; usize::from(state.parts)]);
        // The copy a race ends on comes whole on the reliable stream and has no next tick to
        // repair it, so it replaces what the lossy parts of its tick left.
        if state.parts == 1 && parts.len() != 1 {
            *parts = vec![Some(state.bytes)];
            return;
        }
        // Cut otherwise than its tick's first part: the server says the whole again next tick.
        if parts.len() == usize::from(state.parts)
            && let Some(part) = parts.get_mut(usize::from(state.part))
        {
            part.get_or_insert(state.bytes);
        }
        while self.parts.len() > KEPT {
            self.parts.pop_first();
        }
    }

    /// The newest tick up to `last` whose state is whole.
    pub(super) fn newest_whole(&self, last: u32) -> Option<u32> {
        self.parts
            .range(..=last)
            .rev()
            .find(|(_, parts)| parts.iter().all(Option::is_some))
            .map(|(tick, _)| *tick)
    }

    /// The whole state of `tick`, if it is here; that tick and the ones before it are
    /// forgotten.
    pub(super) fn take(&mut self, tick: u32) -> Option<Vec<u8>> {
        let later = self.parts.split_off(&tick.saturating_add(1));
        let parts = std::mem::replace(&mut self.parts, later).remove(&tick)?;
        parts
            .into_iter()
            .collect::<Option<Vec<_>>>()
            .map(|parts| parts.concat())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(tick: u32, part: u8, parts: u8) -> State {
        State {
            tick,
            part,
            parts,
            bytes: vec![part],
        }
    }

    #[test]
    fn a_state_is_whole_once_every_part_has_come_in_any_order() {
        let mut states = States::default();
        states.hear(part(5, 1, 2), 0);
        assert_eq!(states.newest_whole(9), None);
        states.hear(part(5, 0, 2), 0);
        states.hear(part(6, 0, 2), 0);
        assert_eq!(states.newest_whole(9), Some(5));
        assert_eq!(states.newest_whole(4), None, "its inputs are not here");
        assert_eq!(states.take(5), Some(vec![0, 1]));
        assert_eq!(states.take(6), None, "half of it is lost");
    }

    #[test]
    fn a_whole_state_replaces_the_parts_that_came_before_it() {
        let mut states = States::default();
        states.hear(part(5, 0, 3), 0);
        states.hear(part(5, 2, 3), 0);
        states.hear(part(5, 0, 1), 0);
        assert_eq!(states.newest_whole(9), Some(5), "the end's own copy lands");
        states.hear(part(5, 1, 3), 0);
        assert_eq!(states.take(5), Some(vec![0]), "a late part changes nothing");
    }

    #[test]
    fn a_server_that_never_finishes_a_state_fills_no_memory() {
        let mut states = States::default();
        for tick in 0..10_000 {
            states.hear(part(tick, 0, State::MAX_PARTS), 0);
        }
        assert_eq!(states.parts.len(), KEPT);
        states.hear(part(3, 0, 1), 10_000);
        assert_eq!(states.newest_whole(u32::MAX), None, "a tick already run");
    }
}
