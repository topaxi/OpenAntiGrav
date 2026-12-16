//! Modulators: a source stepped at its own rate that moves the level, angle and rate of every
//! voice it holds, whatever rate the caller ticks at.
//!
//! The mixer knows no law: the caller hands it a [`Modulate`]. A mixer with none renders exactly
//! as it would without this module.

use super::{Mixer, VoiceId};

/// What a modulator does to a voice on top of what its caller set.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Modulation {
    /// A factor on the voice's gain.
    pub gain: f32,
    /// Degrees added to the voice's [bearing](Mixer::modulate).
    pub degrees: i32,
    /// A factor on the voice's pitch.
    pub rate: f32,
}

impl Modulation {
    /// Leaves a voice as its caller set it.
    pub const NONE: Self = Self {
        gain: 1.0,
        degrees: 0,
        rate: 1.0,
    };
}

/// A modulator's law, stepped by the mixer. Must not allocate or block: it runs with the audio.
pub trait Modulate: std::fmt::Debug + Send {
    /// What it does before its next step.
    fn current(&self) -> Modulation;
    /// Moves on by one step and says what it does from there.
    fn step(&mut self) -> Modulation;
    /// A copy in the same state.
    fn boxed(&self) -> Box<dyn Modulate>;
}

/// A modulator the mixer runs. Dead once no voice it holds is left, as a [`VoiceId`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModulatorId {
    slot: u16,
    generation: u32,
}

#[derive(Debug)]
struct Running {
    source: Box<dyn Modulate>,
    /// Output frames between two steps.
    period: f64,
    /// Output frames until the next step.
    left: f64,
    /// The source's own state has not been taken up yet: the next step is that.
    waiting: bool,
    now: Modulation,
    generation: u32,
}

impl Clone for Running {
    fn clone(&self) -> Self {
        Self {
            source: self.source.boxed(),
            ..*self
        }
    }
}

/// The mixer's modulators.
#[derive(Debug, Clone, Default)]
pub(super) struct Modulators {
    slots: Vec<Option<Running>>,
    generation: u32,
}

impl Modulators {
    /// What the modulator in `slot` does now.
    pub(super) fn now(&self, slot: Option<u16>) -> Modulation {
        slot.and_then(|slot| self.slots.get(usize::from(slot))?.as_ref())
            .map_or(Modulation::NONE, |running| running.now)
    }

    /// How many of the next `frames` frames pass before one steps.
    pub(super) fn span(&self, frames: usize) -> usize {
        let running = self.slots.iter().flatten();
        running.fold(frames, |span, r| span.min(r.left.ceil().max(1.0) as usize))
    }

    fn get(&mut self, id: ModulatorId) -> Option<&mut Running> {
        self.slots
            .get_mut(usize::from(id.slot))?
            .as_mut()
            .filter(|running| running.generation == id.generation)
    }
}

impl Mixer {
    /// Starts a modulator on `source`, which steps `steps_per_second` times a second from
    /// `delay` seconds on. It holds no voice until [`Self::modulate`] gives it one, and is gone
    /// after the first [`Self::render`] that leaves it without any.
    pub fn start_modulator(
        &mut self,
        source: Box<dyn Modulate>,
        steps_per_second: f64,
        delay: f64,
    ) -> ModulatorId {
        let now = if delay > 0.0 {
            Modulation::NONE
        } else {
            source.current()
        };
        self.modulators.generation = self.modulators.generation.wrapping_add(1);
        let generation = self.modulators.generation;
        let running = Some(self.running(source, steps_per_second, delay, now, generation));
        let slots = &mut self.modulators.slots;
        let slot = match slots.iter().position(Option::is_none) {
            Some(slot) => {
                slots[slot] = running;
                slot
            }
            None => {
                slots.push(running);
                slots.len() - 1
            }
        };
        ModulatorId {
            slot: slot as u16,
            generation,
        }
    }

    /// Puts `source` in place of the modulator `id`'s, its voices kept, from `delay` seconds on.
    /// Returns whether `id` still addresses one.
    pub fn replace_modulator(
        &mut self,
        id: ModulatorId,
        source: Box<dyn Modulate>,
        steps_per_second: f64,
        delay: f64,
    ) -> bool {
        let Some(now) = self.modulators.get(id).map(|running| running.now) else {
            return false;
        };
        let now = if delay > 0.0 { now } else { source.current() };
        let running = self.running(source, steps_per_second, delay, now, id.generation);
        self.modulators.slots[usize::from(id.slot)] = Some(running);
        true
    }

    fn running(
        &self,
        source: Box<dyn Modulate>,
        steps_per_second: f64,
        delay: f64,
        now: Modulation,
        generation: u32,
    ) -> Running {
        let rate = f64::from(self.sample_rate);
        let period = (rate / steps_per_second.max(1.0)).max(1.0);
        let waiting = delay > 0.0;
        Running {
            source,
            period,
            left: if waiting { delay * rate } else { period },
            waiting,
            now,
            generation,
        }
    }

    /// Hands `voice` to the modulator `id`. `bearing` is the angle the voice is panned at, in
    /// degrees: the modulator's turn is added to it, so a voice carried behind the listener
    /// comes back round. A stale handle does nothing.
    pub fn modulate(&mut self, id: ModulatorId, voice: VoiceId, bearing: i32) {
        if !self.has_modulator(id) {
            return;
        }
        if let Some(voice) = self.voice_mut(voice) {
            voice.modulator = Some(id.slot);
            voice.bearing = bearing;
        }
    }

    /// The angle a modulated voice is panned at now. See [`Self::modulate`].
    pub fn set_bearing(&mut self, voice: VoiceId, bearing: i32) {
        if let Some(voice) = self.voice_mut(voice) {
            voice.bearing = bearing;
        }
    }

    /// Whether `id` still holds a voice, or has yet to be rendered.
    #[must_use]
    pub fn has_modulator(&self, id: ModulatorId) -> bool {
        let running = self.modulators.slots.get(usize::from(id.slot));
        running.is_some_and(|r| r.as_ref().is_some_and(|r| r.generation == id.generation))
    }

    /// How many modulators run.
    #[must_use]
    pub fn active_modulators(&self) -> usize {
        self.modulators.slots.iter().flatten().count()
    }

    /// What `voice`'s modulator does to it now, [`Modulation::NONE`] for a voice without one.
    #[must_use]
    pub fn modulation(&self, voice: VoiceId) -> Modulation {
        self.modulators
            .now(self.voice(voice).and_then(|voice| voice.modulator))
    }

    /// Moves every modulator on by `frames`, and drops those whose voices have all ended. One
    /// whose every voice is [held](Self::hold) stands still with them.
    pub(super) fn step_modulators(&mut self, frames: usize) {
        for (slot, entry) in self.modulators.slots.iter_mut().enumerate() {
            let Some(running) = entry else { continue };
            let mut voices = (self.voices.iter()).filter(|v| v.modulator == Some(slot as u16));
            let Some(first) = voices.next() else {
                *entry = None;
                continue;
            };
            if first.held && voices.all(|v| v.held) {
                continue;
            }
            running.left -= frames as f64;
            while running.left <= 0.0 {
                running.left += running.period;
                running.now = if std::mem::take(&mut running.waiting) {
                    running.source.current()
                } else {
                    running.source.step()
                };
            }
        }
    }
}

#[cfg(test)]
mod tests;
