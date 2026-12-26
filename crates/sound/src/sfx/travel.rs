//! [`TravelVoices`]: one weapon's held travel loop, per **projectile** slot.
//!
//! Generalised from the shape [`super::Cue::PlasmaTravel`] first built into
//! `Audio::race_tick`, when the Rocket, Missile and Shuriken each needed a copy.
//! A bolt is neither one craft nor the whole race, several can be in the air, and
//! a slot index is the only stable handle a `Copy` world snapshot gives one
//! (see [`super::SfxVoices::plasma_travel`]).
//!
//! Never pushed through the cue queue: every travel cue's [`super::Cue::held`] is
//! `true`, so a stray push is dropped, and this is driven off the world's
//! projectile array each tick.

use oag_audio::{Emitter, Listener, Mixer, VoiceId};
use oag_core::Rng;
use oag_core::math::Vec3;
use oag_weapons::projectile::{MAX_PROJECTILES, Occupied, Projectile, Projectiles};

use super::CueTables;
use super::layers::{self, CueVoice, RearPan, Where};
use super::ranges::Reach;
use super::repeating::TICK_SECONDS;
use super::{Banks, Cue, Playing};

/// One weapon's held voices per projectile slot.
#[derive(Debug, Clone)]
pub(super) struct TravelVoices {
    /// [`MAX_PROJECTILES`] long, on the heap: inline, it grows `Audio` past what the
    /// Android main thread's frames hold (`docs/tools/android.md`, "The stack").
    slots: Box<[Slot]>,
    /// The slots something was followed in on the last tick: any other is empty.
    held: Occupied,
}

const _: () = assert!(std::mem::size_of::<TravelVoices>() <= 4096);

/// What one projectile slot holds, empty where the weapon does not occupy it:
/// one looping voice from a title's own bank, every voice the event starts from
/// a Wwise event ([`Banks::held_voices`]), or the open list of a cue that runs
/// one ([`Banks::program`]).
#[derive(Debug, Clone, Default)]
struct Slot {
    voices: Vec<Held>,
    playing: Option<Playing>,
    /// The cue's instance limit refused or has cut these voices, so the slot is silent until
    /// what it follows goes, or leaves the cue's range and comes back.
    cut: bool,
}

/// One held voice and the authored angle it keeps around the emitter.
#[derive(Debug, Clone, Copy)]
struct Held {
    id: VoiceId,
    angle: i32,
    rear: RearPan,
}

/// Where a voice at `at` is heard from, `radius` its emitter's.
pub(super) fn heard(at: Vec3, radius: f32, listener: &Listener) -> Where {
    let placed = Emitter {
        position: at.to_array(),
        radius,
        cone: None,
    }
    .place(listener, 1.0);
    Where {
        gain: placed.map_or(0.0, |p| p.gain),
        pan: placed.map(|p| p.pan),
        front: placed.map_or(1.0, |p| p.front),
    }
}

impl TravelVoices {
    /// No voices open yet.
    pub(super) fn new() -> Self {
        Self {
            slots: (0..MAX_PROJECTILES).map(|_| Slot::default()).collect(),
            held: Occupied::default(),
        }
    }

    /// One tick: starts, follows or stops every slot's voice. Of `projectiles`, the race's and
    /// which of them are in use, the empty ones are not looked at: 128 slots a weapon a tick
    /// are more than a console's cache holds.
    ///
    /// `flying` decides which slots sound (`kind == <weapon>`, plus
    /// `charge <= 0.0` for the Plasma). `position` says where a slot is heard
    /// from; `None` stops the voice the tick a bolt ends. `reach` is
    /// [`Banks::reach`], read once by the caller.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn tick(
        &mut self,
        mixer: &mut Mixer,
        banks: &Banks,
        rng: &mut Rng,
        listener: &Listener,
        (projectiles, occupied): (&Projectiles, Occupied),
        cue: Cue,
        reach: Reach,
        flying: impl Fn(&Projectile) -> bool,
        position: impl Fn(&Projectile) -> Option<Vec3>,
    ) {
        for slot in occupied.or(self.held).slots() {
            let projectile = &projectiles.slots[slot];
            let at = flying(projectile).then(|| position(projectile)).flatten();
            self.follow(slot, at, mixer, banks, rng, listener, cue, reach);
        }
    }

    /// One slot's voice for one tick: `at` is where it is heard from, [`None`]
    /// when the thing it follows has gone. The body of [`Self::tick`]'s loop, so
    /// a non-projectile (the Quake's wave) can share it.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn follow(
        &mut self,
        slot: usize,
        at: Option<Vec3>,
        mixer: &mut Mixer,
        banks: &Banks,
        rng: &mut Rng,
        listener: &Listener,
        cue: Cue,
        reach: Reach,
    ) {
        if at.is_none() && !self.held.has(slot) {
            return;
        }
        // Without a place this very tick empties the slot.
        self.held.set(slot, at.is_some());
        let slot = &mut self.slots[slot];
        // A cue under an instance limit is stopped out of range, not held at no gain: a held copy
        // would count against the ones that are heard. It starts over on the way back in
        // (`docs/ghidra/functions/vita-2048-eu-v104/cue-instance-limit.md`, "Held cues").
        let limited = !banks.limits(cue).is_empty();
        // So is one on a title that stops every request of an emitter out of range. What an
        // older build does with a held loop there is unread, so it keeps it.
        let stops = (limited && !banks.spares_player_loops()) || reach.stops_out_of_range();
        let at = at.filter(|&at| !stops || reach.heard(at, listener).pan.is_some());
        if at.is_none() {
            slot.cut = false;
        }
        if let Some(program) = banks.program(cue) {
            let playing = &mut slot.playing;
            match at {
                Some(at) => {
                    let place = reach.heard(at, listener);
                    match playing {
                        Some(playing) => playing.place(mixer, place),
                        None => {
                            *playing = Some(Playing::open(program, mixer, cue.bus(), place, rng));
                            log::trace!("sfx: held {cue:?} opened, running its list");
                        }
                    }
                    if let Some(playing) = playing {
                        playing.advance(TICK_SECONDS, mixer, cue.bus(), place, rng);
                    }
                }
                None => {
                    if let Some(playing) = playing.take() {
                        log::trace!("sfx: held {cue:?} released");
                        playing.release(mixer, cue.bus(), rng);
                    }
                }
            }
            return;
        }
        let held = &mut slot.voices;
        // Forget a handle the pool reclaimed before the bolt ended (starved, not
        // stopped), so a later tick does not stop whatever the pool gave it next.
        let was_held = !held.is_empty();
        held.retain(|voice| mixer.is_playing(voice.id));
        match at {
            // Reclaimed this tick: started again on the next, unless a newer copy cut it.
            Some(_) if was_held && held.is_empty() => slot.cut = limited,
            Some(_) if slot.cut => {}
            // The rising edge: this slot started flying (or came into range) this tick.
            Some(at) if held.is_empty() => {
                let place = reach.heard(at, listener);
                let layered = banks.held_voices(cue, rng);
                let one = || {
                    let (sound, looping) = banks.pick(cue, rng)?;
                    let voice = CueVoice::plain(sound, looping).limited(&banks.limits(cue));
                    looping.then(|| vec![voice])
                };
                if let Some(event) = layered.or_else(one) {
                    let panned = event.iter().any(|v| v.angle != 0);
                    let started = layers::start_each(mixer, &event, cue.bus(), place, panned);
                    slot.cut = started.refused;
                    let ids = started.ids.iter().zip(&event);
                    held.extend(ids.filter_map(|(id, voice)| {
                        Some(Held {
                            id: (*id)?,
                            angle: voice.angle,
                            rear: voice.rear,
                        })
                    }));
                    if event.iter().filter(|v| v.sound.group_limited()).count() > 1 {
                        let ids: Vec<VoiceId> = held.iter().map(|v| v.id).collect();
                        mixer.group(&ids);
                    }
                    if !held.is_empty() {
                        log::trace!("sfx: held {cue:?} opened, {} voice(s)", held.len());
                    }
                }
                // Nothing loaded, or the bank says it is not a loop: the guard of
                // `Engine::tick` for `~ENGINE`.
            }
            // Still flying and still held: follow it.
            Some(at) => {
                let place = reach.heard(at, listener);
                let panned = held.iter().any(|v| v.angle != 0);
                for voice in held.iter() {
                    mixer.set_gain(voice.id, place.gain);
                    let pan = layers::pan_for(place, voice.angle, panned, voice.rear);
                    mixer.set_pan(voice.id, pan);
                    mixer.set_front(voice.id, place.front);
                }
            }
            // The falling edge: no longer flying, or nowhere to place it. The
            // original stops a held post with no fade (`StopPlayingID(id, 0,
            // linear)`, `docs/ghidra/functions/ps4-omega-eu/wwise-cues.md`, "Held
            // loops"); the mixer's own release is the declick.
            None => {
                if !held.is_empty() {
                    log::trace!("sfx: held {cue:?} released, {} voice(s)", held.len());
                }
                for voice in held.drain(..) {
                    mixer.stop(voice.id);
                }
            }
        }
    }

    /// Releases every held voice, for [`super::Audio::stop_race_sfx`].
    pub(super) fn stop_all(&mut self, mixer: &mut Mixer) {
        for playing in self.slots.iter_mut().filter_map(|s| s.playing.take()) {
            playing.stop(mixer);
        }
        for voice in self.slots.iter_mut().flat_map(|s| s.voices.drain(..)) {
            mixer.stop(voice.id);
        }
    }
}

#[cfg(test)]
mod tests;
