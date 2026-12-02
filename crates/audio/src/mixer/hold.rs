//! Voices that stand still while a race is paused and carry on from the same sample after.

use super::{Bus, Mixer, VoiceId};

impl Mixer {
    /// Freezes every voice sounding now that is not on `kept`: its playhead, its start delay
    /// and its place in a fade stop, and it mixes nothing, until [`Self::release_held`].
    /// Returns how many it froze.
    ///
    /// A race's pause calls it with the music bus kept, so a countdown voice in flight, a
    /// weapon cue or an announcer line waits for the race to run again instead of talking over
    /// the pause screen. A voice started after the call is not held, which is what lets the
    /// pause screen's own sounds play. A voice already fading out is left to finish, and
    /// [`Self::is_playing`] and [`Self::position`] answer for a held voice as for any other.
    pub fn hold_all_but(&mut self, kept: Bus) -> usize {
        let mut held = 0;
        for voice in &mut self.voices {
            if !voice.is_free() && voice.release.is_none() && voice.bus != Some(kept) {
                voice.held = true;
                held += 1;
            }
        }
        held
    }

    /// Freezes one voice, which may be on the bus [`Self::hold_all_but`] keeps. A stale handle,
    /// or a voice already fading out, does nothing.
    pub fn hold(&mut self, id: VoiceId) {
        if let Some(voice) = self.voice_mut(id)
            && voice.release.is_none()
        {
            voice.held = true;
        }
    }

    /// Lets every held voice run on from where it stood.
    pub fn release_held(&mut self) {
        for voice in &mut self.voices {
            voice.held = false;
        }
    }

    /// Stops every held voice, fading out as [`Self::stop`] does: a pause that is not resumed
    /// (the race was quit or restarted) leaves none of them behind.
    pub fn stop_held(&mut self) {
        for voice in &mut self.voices {
            if voice.held {
                voice.release();
            }
        }
    }

    /// How many voices are sounding on `bus`, held ones included, fading ones not.
    #[must_use]
    pub fn voices_on(&self, bus: Bus) -> usize {
        self.voices
            .iter()
            .filter(|voice| !voice.is_free() && voice.release.is_none() && voice.bus == Some(bus))
            .count()
    }

    /// How many voices are held.
    #[must_use]
    pub fn held_voices(&self) -> usize {
        self.voices.iter().filter(|voice| voice.held).count()
    }
}
