//! 2048's speech manager: one line at a time
//! (`docs/ghidra/functions/vita-2048-eu-v104/speech-queue.md`).
//!
//! A priority of 2 or more stops the line that is playing and starts at once.
//! A priority of 0 or 1 starts where nothing plays, and otherwise waits in one
//! of eight slots until the line ends, or until its time to live runs out.

use oag_audio::{Bus, Mixer, VoiceId};
use oag_gameplay::cue::Cue;

use super::layers::{self, CueVoice};

/// The manager's queue slots.
const SLOTS: usize = 8;

/// The priority the countdown is posted at: it cuts the line that is playing.
pub(super) const CUT: u8 = 2;

/// The priority every other announcer line is posted at (Zone's, the pickups', the race's and
/// the verdict's): they wait their turn.
pub(super) const WAITS: u8 = 1;

/// The priority `RACE_Perfect_lap` is posted at: it waits, for the shorter of the two lives.
pub(super) const WAITS_BRIEFLY: u8 = 0;

/// The priority `cue` is posted at, `None` where it is no line of the manager's.
pub(super) fn priority_of(cue: Cue) -> Option<u8> {
    match cue {
        Cue::Ready | Cue::Go => Some(CUT),
        Cue::PickupVoice(_)
        | Cue::PassVoice
        | Cue::ElitePassVoice
        | Cue::NewLapRecord
        | Cue::RaceVoice(_) => Some(WAITS),
        // The medal's posts pass priority 0 (`0x8111bb6c`).
        Cue::PerfectLap | Cue::MedalGold | Cue::MedalSilver | Cue::MedalBronze => {
            Some(WAITS_BRIEFLY)
        }
        _ => None,
    }
}

#[derive(Debug)]
struct Waiting {
    voices: Vec<CueVoice>,
    bus: Bus,
    priority: u8,
    /// Ticks left before the line is dropped unplayed.
    left: u16,
}

/// One race's speech manager.
#[derive(Debug, Default)]
pub(super) struct Queue {
    playing: Vec<VoiceId>,
    waiting: [Option<Waiting>; SLOTS],
}

impl Queue {
    /// Posts one line at `priority`, with `ttl` the ticks a waiting line of
    /// priority 0 and 1 lives for.
    pub(super) fn post(
        &mut self,
        mixer: &mut Mixer,
        voices: Vec<CueVoice>,
        bus: Bus,
        priority: u8,
        ttl: [u16; 2],
    ) {
        if priority >= CUT {
            for id in self.playing.drain(..) {
                mixer.stop(id);
            }
            self.start(mixer, &voices, bus);
        } else if self.busy(mixer) {
            if let Some(slot) = self.slot_for(priority) {
                self.waiting[slot] = Some(Waiting {
                    voices,
                    bus,
                    priority,
                    left: ttl[usize::from(priority)],
                });
            }
        } else {
            self.start(mixer, &voices, bus);
        }
    }

    /// One tick: waiting lines age, and the next one starts once the playing one
    /// has ended. Priority 1 goes first, the longest-waiting of its kind.
    pub(super) fn tick(&mut self, mixer: &mut Mixer) {
        for slot in &mut self.waiting {
            if let Some(line) = slot {
                line.left = line.left.saturating_sub(1);
                if line.left == 0 {
                    *slot = None;
                }
            }
        }
        if self.busy(mixer) {
            return;
        }
        if let Some(slot) = self.oldest(1).or_else(|| self.oldest(0))
            && let Some(line) = self.waiting[slot].take()
        {
            self.start(mixer, &line.voices, line.bus);
        }
    }

    fn start(&mut self, mixer: &mut Mixer, voices: &[CueVoice], bus: Bus) {
        self.playing = layers::start(mixer, voices, bus, layers::Where::DRY);
    }

    fn busy(&self, mixer: &Mixer) -> bool {
        self.playing.iter().any(|&id| mixer.is_playing(id))
    }

    /// The waiting line of `priority` with the least time left.
    fn oldest(&self, priority: u8) -> Option<usize> {
        self.waiting
            .iter()
            .enumerate()
            .filter_map(|(slot, line)| Some((slot, line.as_ref()?)))
            .filter(|(_, line)| line.priority == priority)
            .min_by_key(|(_, line)| line.left)
            .map(|(slot, _)| slot)
    }

    /// A free slot, else the oldest priority-0 line's, else (for a priority-1
    /// post) the oldest priority-1 line's.
    fn slot_for(&self, priority: u8) -> Option<usize> {
        self.waiting
            .iter()
            .position(Option::is_none)
            .or_else(|| self.oldest(0))
            .or_else(|| (priority == 1).then(|| self.oldest(1)).flatten())
    }
}

#[cfg(test)]
mod tests;
