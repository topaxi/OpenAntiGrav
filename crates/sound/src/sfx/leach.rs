//! [`LeachVoices`]: `~LEACHATTACH`, one set of voices per LeachBeam pool entry.
//!
//! `LeachBeam_InitLocked` holds the cue on an emitter each beam instance allocates
//! (`docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md`, "Assets and
//! cues"), so the sound belongs to the beam: it starts when that beam locks and
//! stops when that beam retires, whatever the other entries are doing.
//!
//! The shape of [`super::travel::TravelVoices`] and not that type: the cue keys a
//! one-shot beside its loop (a flat pick of a looping waveform would drop it), and
//! a title whose event authors no loop (Omega's `_NGP_LEACHATTACH`) plays once and
//! is not reopened when the one-shot ends.

use oag_audio::{Listener, Mixer, VoiceId};
use oag_core::Rng;
use oag_core::math::Vec3;
use oag_weapons::projectile::leach_beam::{Beam, DISCONNECT_LINGER_SECONDS, Kind, POOL_SIZE};

use super::layers::{self, CueVoice};
use super::travel::heard;
use super::{Banks, Cue, CueTables};

/// How much younger than the beam an entry answered a locked beam in it must be
/// to count as another one, when no empty tick was seen between them: half the
/// disconnect linger, the least a retired beam has lived. A network correction
/// that moves a beam by a few ticks stays the same beam (chosen).
const REARMED_AGE_DROP: f32 = DISCONNECT_LINGER_SECONDS * 0.5;

/// One entry per beam pool slot.
#[derive(Debug, Default)]
pub(super) struct LeachVoices {
    entries: [Entry; POOL_SIZE],
}

/// What one pool entry's beam holds.
#[derive(Debug, Default)]
struct Entry {
    /// The beam the voices answer: owner, target and its age last tick.
    beam: Option<(u8, u8, f32)>,
    /// The held loop.
    held: Option<VoiceId>,
    /// The voices of an event that authors no loop, stopped with the beam.
    once: Vec<VoiceId>,
    /// Whether the beam was answered with a loopless start, so it is not started
    /// again when the one-shot ends.
    latched: bool,
    /// Whether the beam's one-shot has been fired beside its loop.
    struck: bool,
}

impl Entry {
    /// Whether `beam` is not the one these voices were started for.
    fn is_replaced_by(&self, beam: &Beam) -> bool {
        self.beam.is_some_and(|(owner, target, age)| {
            (owner, target) != (beam.owner, beam.target) || age - beam.age > REARMED_AGE_DROP
        })
    }

    fn stop(&mut self, mixer: &mut Mixer) {
        for id in self.held.take().into_iter().chain(self.once.drain(..)) {
            mixer.stop(id);
        }
        self.latched = false;
        self.struck = false;
        self.beam = None;
    }

    /// Starts the cue at `at`: the loop is held, a one-shot beside it fires once
    /// per beam. An event with no loop is held as a whole and latched.
    ///
    /// The loop is keyed first, and the one-shot only once the loop is up: the
    /// other way round, a pool with one slot free gave it to the one-shot and the
    /// retries on the next ticks fired it again, starving their own loop.
    fn start(&mut self, mixer: &mut Mixer, started: Vec<CueVoice>, at: layers::Where) {
        let bus = Cue::LeachAttach.bus();
        let (looping, once): (Vec<_>, Vec<_>) = started.into_iter().partition(|v| v.looping);
        if looping.is_empty() {
            self.once = layers::start(mixer, &once, bus, at);
            self.latched = true;
            return;
        }
        self.held = layers::start(mixer, &looping[..1], bus, at)
            .first()
            .copied();
        if self.held.is_some() && !self.struck {
            let _ = layers::start(mixer, &once, bus, at);
            self.struck = true;
        }
    }
}

impl LeachVoices {
    /// One tick: starts, follows or stops each entry's voices. `point` says where
    /// a beam is heard from; a beam it places nowhere is not started, and keeps
    /// the placement it had.
    pub(super) fn tick(
        &mut self,
        mixer: &mut Mixer,
        banks: &Banks,
        rng: &mut Rng,
        listener: &Listener,
        beams: &[Option<Beam>; POOL_SIZE],
        point: impl Fn(Beam) -> Option<Vec3>,
    ) {
        let radius = Cue::LeachAttach.radius();
        for (entry, beam) in self.entries.iter_mut().zip(beams) {
            let Some(beam) = beam.filter(|beam| beam.kind == Kind::Locked) else {
                entry.stop(mixer);
                continue;
            };
            if entry.is_replaced_by(&beam) {
                entry.stop(mixer);
            }
            entry.beam = Some((beam.owner, beam.target, beam.age));
            match entry.held {
                Some(id) if mixer.is_playing(id) => {
                    if let Some(at) = point(beam) {
                        let place = heard(at, radius, listener);
                        mixer.set_gain(id, place.gain);
                        mixer.set_pan(id, place.pan);
                        mixer.set_front(id, place.front);
                    }
                }
                // Reclaimed by the pool while the beam lives: started again next tick.
                Some(_) => entry.held = None,
                None if !entry.latched => {
                    if let Some(started) = banks.voices(Cue::LeachAttach, rng)
                        && let Some(at) = point(beam)
                    {
                        entry.start(mixer, started, heard(at, radius, listener));
                    }
                }
                None => {}
            }
        }
    }

    /// How many entries hold a loop that is sounding.
    pub(super) fn playing(&self, mixer: &Mixer) -> usize {
        self.entries
            .iter()
            .filter_map(|entry| entry.held)
            .filter(|&id| mixer.is_playing(id))
            .count()
    }

    /// Releases every held voice, for [`super::super::Audio::stop_race_sfx`].
    pub(super) fn stop_all(&mut self, mixer: &mut Mixer) {
        for entry in &mut self.entries {
            entry.stop(mixer);
        }
    }
}

#[cfg(test)]
mod tests;
