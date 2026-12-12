//! The race's own milestones as events a module is told of: the race going, a lap, a finish,
//! a destruction and a put-back (`docs/architecture/wasm-extensions/hooks.md`, "Lifecycle
//! events"). Each is raised where the race already decides it and delivered at the next call,
//! except the start, which is a function of the tick; the pending ones are race state,
//! cloned with a snapshot and hashed.

use super::Extensions;

#[cfg(feature = "extensions")]
use oag_ext_abi::{Event, Slot};

/// What happened since the last call, one entry a slot.
#[cfg(feature = "extensions")]
#[derive(Debug, Clone, Default)]
pub(super) struct Life {
    /// The lap each slot completed (1 for the first), 0 for none.
    laps: [u16; oag_gameplay::MAX_SHIPS],
    /// The place each slot finished in, 0 for none.
    finished: [u16; oag_gameplay::MAX_SHIPS],
    /// Slots whose craft left the racing state.
    destroyed: u32,
    /// Slots put back on the circuit.
    put_back: u32,
    /// Slots already reported as finished, so a finish is told once.
    finish_told: u32,
    /// Slots in the wreck as of the last sweep: the edge into it is the event.
    down: u32,
}

#[cfg(feature = "extensions")]
impl Life {
    /// The events of slot `slot`, in the order they are delivered.
    pub(super) fn events(&self, slot: Slot) -> impl Iterator<Item = Event> + '_ {
        let i = slot.index();
        let bit = move |mask: u32| mask & slot.bit() != 0;
        [
            (self.laps[i] != 0).then_some(Event::LapComplete {
                slot,
                lap: self.laps[i],
            }),
            (self.finished[i] != 0).then_some(Event::Finish {
                slot,
                place: self.finished[i],
            }),
            bit(self.destroyed).then_some(Event::Destroyed { slot }),
            bit(self.put_back).then_some(Event::PutBack { slot }),
        ]
        .into_iter()
        .flatten()
    }

    /// Taken at the call: what was told is not told again.
    pub(super) fn clear(&mut self) {
        self.laps = [0; oag_gameplay::MAX_SHIPS];
        self.finished = [0; oag_gameplay::MAX_SHIPS];
        self.destroyed = 0;
        self.put_back = 0;
    }

    pub(super) fn hash_into(&self, hasher: &mut oag_core::hash::StateHasher) {
        for (lap, place) in self.laps.iter().zip(&self.finished) {
            hasher.write_u32(u32::from(*lap) << 16 | u32::from(*place));
        }
        for mask in [self.destroyed, self.put_back, self.finish_told, self.down] {
            hasher.write_u32(mask);
        }
    }
}

impl Extensions {
    /// Slot `slot` completed lap `lap` this tick.
    pub(crate) fn lap_completed(&mut self, slot: usize, lap: u32) {
        #[cfg(feature = "extensions")]
        if !self.on.slots.is_empty() {
            self.on.life.laps[slot] = u16::try_from(lap).unwrap_or(u16::MAX);
        }
        #[cfg(not(feature = "extensions"))]
        let _ = (slot, lap);
    }

    /// The slots that have finished, as of this tick: those new since the sweep before, to
    /// be told with [`Self::finish_places`].
    pub(crate) fn finished_sweep(&mut self, finished: u32) -> u32 {
        #[cfg(feature = "extensions")]
        if !self.on.slots.is_empty() {
            let new = finished & !self.on.life.finish_told;
            self.on.life.finish_told |= finished;
            return new;
        }
        let _ = finished;
        0
    }

    /// The places of the slots [`Self::finished_sweep`] returned.
    pub(crate) fn finish_places(&mut self, new: u32, places: [u8; oag_gameplay::MAX_SHIPS]) {
        #[cfg(feature = "extensions")]
        for slot in (0..oag_gameplay::MAX_SHIPS).filter(|s| new & (1 << s) != 0) {
            self.on.life.finished[slot] = u16::from(places[slot]).max(1);
        }
        #[cfg(not(feature = "extensions"))]
        let _ = (new, places);
    }

    /// The slots in the wreck, as of this tick: the ones that were not before are
    /// destroyed.
    pub(crate) fn wreck_sweep(&mut self, down: u32) {
        #[cfg(feature = "extensions")]
        if !self.on.slots.is_empty() {
            self.on.life.destroyed |= down & !self.on.life.down;
            self.on.life.down = down;
        }
        #[cfg(not(feature = "extensions"))]
        let _ = down;
    }

    /// Slot `slot` was put back on the circuit.
    pub(crate) fn put_back(&mut self, slot: usize) {
        #[cfg(feature = "extensions")]
        if !self.on.slots.is_empty() {
            self.on.life.put_back |= 1 << slot;
        }
        #[cfg(not(feature = "extensions"))]
        let _ = slot;
    }
}
