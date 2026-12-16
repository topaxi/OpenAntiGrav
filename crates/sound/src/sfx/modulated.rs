//! A cue's modulators (2048's list opcode `0x04`) handed to the mixer, which steps them on the
//! list's own clock: one [`oag_audio::Modulate`] per handler, holding the voices it keyed.

use std::sync::Arc;

use oag_audio::{Mixer, Modulate, Modulation, ModulatorId, VoiceId};
use oag_core::Rng;
use oag_formats::sblk::modulator::{Modulators, Offsets, PITCH_UNITS_PER_SEMITONE};
use oag_formats::sblk::timeline::ModulatorStart;

use super::layers::{CueVoice, Where};

/// One handler's modulators and the clock they run on. The voices of a play that share one
/// `Arc` are that handler's.
#[derive(Debug, Clone)]
pub struct Modulated {
    modulators: Modulators,
    /// Master ticks per second.
    ticks_per_second: f64,
}

impl Modulated {
    pub(super) fn new(modulators: Modulators, ticks_per_second: f64) -> Self {
        Self {
            modulators,
            ticks_per_second,
        }
    }

    /// `starts` by the handler that runs each, empty when there are none.
    pub(super) fn by_handler(
        starts: &[ModulatorStart],
        handlers: usize,
        ticks_per_second: f64,
    ) -> Vec<Option<Self>> {
        if starts.is_empty() {
            return Vec::new();
        }
        (0..handlers)
            .map(|handler| {
                let own = starts.iter().filter(|start| start.handler == handler);
                let modulators = Modulators::new(own.map(|s| (s.tick, s.record)), 0);
                (!modulators.is_empty()).then(|| Self::new(modulators, ticks_per_second))
            })
            .collect()
    }

    /// The same for one play. Draws from `rng` only where the law itself does.
    pub(super) fn play(&self, rng: &mut Rng) -> Arc<Self> {
        let mut play = self.clone();
        if play.modulators.draws() {
            play.modulators = play.modulators.seeded(u64::from(rng.next_u32()));
        }
        Arc::new(play)
    }

    /// Whether they turn the voices, which then take their angles from the first frame.
    #[must_use]
    pub fn pans(&self) -> bool {
        self.modulators.pans()
    }

    /// Starts them on `mixer`, `delay` seconds from now.
    pub(super) fn start(&self, mixer: &mut Mixer, delay: f64) -> ModulatorId {
        mixer.start_modulator(Box::new(self.clone()), self.ticks_per_second, delay)
    }

    /// Puts them in place of what `id` runs. Returns whether `id` still addresses one.
    pub(super) fn replace(&self, mixer: &mut Mixer, id: ModulatorId, delay: f64) -> bool {
        mixer.replace_modulator(id, Box::new(self.clone()), self.ticks_per_second, delay)
    }
}

impl Modulate for Modulated {
    fn current(&self) -> Modulation {
        modulation(self.modulators.offsets())
    }

    fn step(&mut self) -> Modulation {
        modulation(self.modulators.tick())
    }

    fn boxed(&self) -> Box<dyn Modulate> {
        Box::new(self.clone())
    }
}

fn modulation(offsets: Offsets) -> Modulation {
    let semitones = offsets.pitch as f32 / PITCH_UNITS_PER_SEMITONE as f32;
    Modulation {
        gain: offsets.gain,
        degrees: offsets.degrees,
        rate: (semitones / 12.0).exp2(),
    }
}

/// The angle a voice authored at `angle` is panned at when its cue is heard at `at`.
pub(super) fn bearing(at: Where, angle: i32) -> i32 {
    let emitter = at
        .pan
        .map_or(0.0, |pan| pan.clamp(-1.0, 1.0).asin().to_degrees().round());
    emitter as i32 + angle
}

/// The modulators the voices of one play have started so far.
#[derive(Default)]
pub(super) struct Attached(Vec<(Arc<Modulated>, ModulatorId)>);

impl Attached {
    /// Hands the just-started `id` to its handler's modulators, if it has any.
    pub(super) fn attach(&mut self, mixer: &mut Mixer, voice: &CueVoice, id: VoiceId, at: Where) {
        let Some(modulated) = &voice.modulated else {
            return;
        };
        let running = match self.0.iter().find(|(m, _)| Arc::ptr_eq(m, modulated)) {
            Some(&(_, running)) => running,
            None => {
                let running = modulated.start(mixer, 0.0);
                self.0.push((Arc::clone(modulated), running));
                running
            }
        };
        mixer.modulate(running, id, bearing(at, voice.angle));
    }
}

#[cfg(test)]
mod tests;
