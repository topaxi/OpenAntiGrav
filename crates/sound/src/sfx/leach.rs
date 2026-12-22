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
//! is not reopened when the one-shot ends. A title whose list runs
//! ([`Banks::program`]) holds the open list instead.

use oag_audio::{Listener, Mixer, VoiceId};
use oag_core::Rng;
use oag_core::math::Vec3;
use oag_weapons::projectile::leach_beam::{Beam, DISCONNECT_LINGER_SECONDS, Kind, POOL_SIZE};

use super::copies;
use super::layers::{self, CueVoice};
use super::ranges::Reach;
use super::repeating::TICK_SECONDS;
use super::{Banks, Cue, CueTables, Playing};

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
    /// Whether the beam has had its answer, so it is not started again: a start with no loop
    /// whose one-shot has ended, or one the cue's instance limit refused or has cut since.
    latched: bool,
    /// Whether the beam's one-shot has been fired beside its loop.
    struck: bool,
    /// The open list, where the title runs one.
    playing: Option<Box<Playing>>,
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
        // The list has no `0x2b`, so the game's stop is its voices stopping.
        if let Some(playing) = self.playing.take() {
            log::trace!("sfx: held LeachAttach released");
            playing.stop(mixer);
        }
        self.latched = false;
        self.struck = false;
        self.beam = None;
    }

    /// Starts the cue at `at`: the loop is held, a one-shot beside it fires once
    /// per beam. An event with no loop is held as a whole and latched.
    ///
    /// The loop is keyed first: a one-shot keyed first takes a pool's last free voice,
    /// and each retry for the loop fires it again.
    fn start(&mut self, mixer: &mut Mixer, started: Vec<CueVoice>, at: layers::Where) {
        let bus = Cue::LeachAttach.bus();
        let (looping, once): (Vec<_>, Vec<_>) = started.into_iter().partition(|v| v.looping);
        if looping.is_empty() {
            self.once = layers::start(mixer, &once, bus, at);
            self.latched = true;
            return;
        }
        // One play of the cue, so one copy of it, the loop and the one-shot alike.
        let mut play = vec![looping[0].clone()];
        if !self.struck {
            play.extend(once);
        }
        let off_centre = play.iter().any(|v| v.angle != 0);
        let started = layers::start_each(mixer, &play, bus, at, off_centre);
        self.held = started.ids[0];
        self.latched = started.refused;
        if self.held.is_some() && !self.struck {
            let once: Vec<VoiceId> = started.ids[1..].iter().flatten().copied().collect();
            if play[1..].iter().filter(|v| v.sound.group_limited()).count() > 1 {
                mixer.group(&once);
            }
            self.struck = true;
        }
    }
}

impl LeachVoices {
    /// One tick: starts, follows or stops each entry's voices. `point` says where
    /// a beam is heard from and how far; a beam it places nowhere is not started,
    /// and keeps the placement it had. `severity` is cue variable 0 of the beam owner's
    /// emitter.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn tick(
        &mut self,
        mixer: &mut Mixer,
        (banks, player_slot): (&Banks, usize),
        rng: &mut Rng,
        listener: &Listener,
        beams: &[Option<Beam>; POOL_SIZE],
        point: impl Fn(Beam) -> Option<(Vec3, Reach)>,
        severity: impl Fn(u8) -> i8,
    ) {
        let place_of = |beam| point(beam).map(|(at, reach)| reach.heard(at, listener));
        let gone = |beam| {
            point(beam).is_some_and(|(at, reach)| {
                reach.stops_out_of_range() && reach.heard(at, listener).pan.is_none()
            })
        };
        for (entry, beam) in self.entries.iter_mut().zip(beams) {
            let Some(beam) = beam.filter(|beam| beam.kind == Kind::Locked) else {
                entry.stop(mixer);
                continue;
            };
            if entry.is_replaced_by(&beam) {
                entry.stop(mixer);
            }
            // Silenced out of the emitter's range, and started over on the way back in.
            if gone(beam) {
                entry.stop(mixer);
                continue;
            }
            entry.beam = Some((beam.owner, beam.target, beam.age));
            let spared = banks.spares_player_loops()
                && [beam.owner, beam.target]
                    .map(usize::from)
                    .contains(&player_slot);
            if let Some(program) = banks.program(Cue::LeachAttach) {
                let program = &if spared {
                    program.for_player(banks)
                } else {
                    program.clone()
                };
                let bus = Cue::LeachAttach.bus();
                let at = place_of(beam);
                match &mut entry.playing {
                    Some(playing) => {
                        let place = at.unwrap_or(playing.at());
                        playing.place(mixer, place);
                        playing.advance(TICK_SECONDS, mixer, bus, place, rng);
                    }
                    None => {
                        if let Some(at) = at {
                            let variable = Some(severity(beam.owner));
                            let mut playing =
                                Playing::open_with(program, mixer, bus, at, rng, variable);
                            playing.advance(TICK_SECONDS, mixer, bus, at, rng);
                            entry.playing = Some(Box::new(playing));
                            log::trace!("sfx: held LeachAttach opened, running its list");
                        }
                    }
                }
                continue;
            }
            match entry.held {
                Some(id) if mixer.is_playing(id) => {
                    if let Some(place) = place_of(beam) {
                        mixer.set_gain(id, place.gain);
                        mixer.set_pan(id, place.pan);
                        mixer.set_front(id, place.front);
                    }
                }
                // Reclaimed by the pool while the beam lives: started again next tick. One whose
                // cue has an instance limit was cut by a newer copy, and stays silent.
                Some(_) => {
                    entry.held = None;
                    entry.latched = !spared && !banks.limits(Cue::LeachAttach).is_empty();
                }
                None if !entry.latched => {
                    if let Some(mut started) = banks.voices(Cue::LeachAttach, rng)
                        && let Some(at) = place_of(beam)
                    {
                        if spared {
                            started = copies::unlimited(started);
                        }
                        entry.start(mixer, started, at);
                    }
                }
                None => {}
            }
        }
    }

    /// Where `entry`'s running list is heard from, gain and pan.
    pub(super) fn at(&self, entry: usize) -> Option<(f32, Option<f32>)> {
        let at = self.entries.get(entry)?.playing.as_ref()?.at();
        Some((at.gain, at.pan))
    }

    /// How many entries hold a loop that is sounding.
    pub(super) fn playing(&self, mixer: &Mixer) -> usize {
        self.entries
            .iter()
            .filter(|entry| {
                entry.held.is_some_and(|id| mixer.is_playing(id))
                    || entry.playing.as_ref().is_some_and(|p| p.is_sounding(mixer))
            })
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
