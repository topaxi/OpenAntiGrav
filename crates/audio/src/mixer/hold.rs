//! Voices that stand still while a race is paused and carry on from the same sample after.

use super::{Bus, Mixer, VoiceId};

impl Mixer {
    /// Freezes every voice that has not begun: its start delay stops running, so a cue's later
    /// words (a timeline's voices, each on its own delay) wait and start the same distance after
    /// [`Self::release_held`] as they would have without the pause. A voice already sounding is
    /// left to play out, as the original does (`docs/ui/pause-menu.md`, "Sound"). Returns how many
    /// it froze.
    ///
    /// A voice started after the call is not held, which is what lets a pause screen's own sounds
    /// play. A voice already fading out is left to finish, and [`Self::is_playing`] and
    /// [`Self::position`] answer for a held voice as for any other.
    pub fn hold_unstarted(&mut self) -> usize {
        let mut held = 0;
        for voice in &mut self.voices {
            if !voice.is_free() && voice.release.is_none() && voice.delay > 0 {
                voice.held = true;
                held += 1;
            }
        }
        held
    }

    /// Freezes one voice, even one already sounding. A stale handle, or a voice already fading out, does nothing.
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
