//! `~AIRBRAKE_MONO`, held while an air brake is down: one handle a side and craft, dry, turned
//! towards its side (`docs/ghidra/functions/psp-pulse-usa/air-brake-sound.md`). When a side
//! sounds and at which angle is the race's to say ([`super::RaceFrame::air_brakes`]).
//!
//! Pulse's list keys a press sound and a loop together, detuned by one draw, and a last sound
//! when the handle is let go. Pure's is one loop, on a build whose sequencer tick is unread, so
//! no list runs there and its loop is held as it is.

use oag_audio::{Mixer, VoiceId};
use oag_core::Rng;
use oag_gameplay::MAX_SHIPS;

use super::layers::{self, Where};
use super::repeating::{Playing, TICK_SECONDS};
use super::{Banks, Cue, CueTables};

/// One side's open handle.
enum Handle {
    List(Box<Playing>),
    Loop(Vec<VoiceId>),
}

/// Every open handle, by grid slot, left then right.
#[derive(Default)]
pub(super) struct Handles([[Option<Handle>; 2]; MAX_SHIPS]);

impl Handles {
    /// Opens a handle for each side that began to sound, lets go of each that ended, and runs
    /// the open lists on by a tick.
    pub(super) fn drive(
        &mut self,
        sides: &[[Option<i32>; 2]; MAX_SHIPS],
        banks: &Banks,
        mixer: &mut Mixer,
        rng: &mut Rng,
    ) {
        let bus = Cue::AirBrake.bus();
        let sides = sides.iter().flatten();
        for (handle, &side) in self.0.iter_mut().flatten().zip(sides) {
            match (side, handle.is_some()) {
                (Some(angle), false) => *handle = open(angle, banks, mixer, rng),
                (None, true) => match handle.take() {
                    Some(Handle::List(playing)) => playing.release(mixer, bus, rng),
                    Some(Handle::Loop(ids)) => stop(ids, mixer),
                    None => {}
                },
                _ => {}
            }
            if let Some(Handle::List(playing)) = handle {
                playing.advance(TICK_SECONDS, mixer, bus, Where::DRY, rng);
            }
        }
    }

    /// Every open handle's voices.
    pub(super) fn ids(&self) -> impl Iterator<Item = VoiceId> {
        self.0.iter().flatten().flatten().flat_map(|handle| {
            let (list, held): (Vec<VoiceId>, &[VoiceId]) = match handle {
                Handle::List(playing) => (playing.ids().collect(), &[]),
                Handle::Loop(ids) => (Vec::new(), ids),
            };
            list.into_iter().chain(held.iter().copied())
        })
    }

    /// Ends every handle without its last sound, on leaving the race.
    pub(super) fn stop_all(&mut self, mixer: &mut Mixer) {
        for handle in self.0.iter_mut().flatten().filter_map(Option::take) {
            match handle {
                Handle::List(playing) => playing.stop(mixer),
                Handle::Loop(ids) => stop(ids, mixer),
            }
        }
    }
}

fn open(angle: i32, banks: &Banks, mixer: &mut Mixer, rng: &mut Rng) -> Option<Handle> {
    let bus = Cue::AirBrake.bus();
    if let Some(program) = banks.program(Cue::AirBrake) {
        let turned = program.turned(angle);
        let playing = Playing::open(&turned, mixer, bus, Where::DRY, rng);
        return Some(Handle::List(Box::new(playing)));
    }
    let mut voices = banks.voices(Cue::AirBrake, rng)?;
    for voice in &mut voices {
        voice.angle += angle;
    }
    Some(Handle::Loop(layers::start(mixer, &voices, bus, Where::DRY)))
}

fn stop(ids: Vec<VoiceId>, mixer: &mut Mixer) {
    for id in ids {
        mixer.stop(id);
    }
}

#[cfg(test)]
mod tests;
