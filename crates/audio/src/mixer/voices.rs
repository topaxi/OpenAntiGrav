//! What each voice is doing now, before any mixing: for a host whose own hardware plays the
//! voices and keeps this mixer only for their time.

use std::sync::Arc;

use super::{Bus, CHANNELS, Mixer, Sound};

/// One live voice.
#[derive(Debug)]
pub struct VoiceNow<'a> {
    /// The pool slot, stable for the voice's life.
    pub slot: usize,
    /// Which start of the slot this is: a new value means a new voice. It stays the same while
    /// the voice fades out.
    pub start: u32,
    pub sound: &'a Arc<Sound>,
    pub bus: Bus,
    /// Source samples a second, with the voice's pitch and modulation applied.
    pub rate_hz: f32,
    /// What [`Mixer::render`] multiplies the waveform by on each side: the voice, bus, trim and
    /// master gains, the modulation and the pan law. No limiter and no rear filter.
    pub level: [f32; CHANNELS],
    pub looping: bool,
    /// Output frames until it starts.
    pub delay_frames: u32,
    /// Fading out after a stop.
    pub releasing: bool,
    /// Standing still for a pause ([`Mixer::hold`]).
    pub held: bool,
}

impl Mixer {
    /// Every voice the pool holds, in slot order.
    pub fn voices(&self) -> impl Iterator<Item = VoiceNow<'_>> {
        let master = self.master_gain * self.master_trim;
        self.voices
            .iter()
            .enumerate()
            .filter_map(move |(slot, voice)| {
                let (sound, bus) = (voice.sound.as_ref()?, voice.bus?);
                let modulation = self.modulators.now(voice.modulator);
                let gain = voice.gain
                    * modulation.gain
                    * self.bus_gain[bus.index()]
                    * self.bus_trim[bus.index()]
                    * master;
                let pan = if modulation.degrees == 0 {
                    voice.pan
                } else {
                    Some(crate::spatial::pan_of_angle_folded(
                        voice.bearing + modulation.degrees,
                    ))
                };
                let sides = pan.map_or([1.0; CHANNELS], crate::spatial::pan_gains);
                Some(VoiceNow {
                    slot,
                    start: if voice.generation == 0 {
                        voice.released
                    } else {
                        voice.generation
                    },
                    sound,
                    bus,
                    rate_hz: sound.sample_rate() as f32 * voice.pitch * modulation.rate,
                    level: sides.map(|side| side * gain),
                    looping: voice.looping,
                    delay_frames: voice.delay,
                    releasing: voice.release.is_some(),
                    held: voice.held,
                })
            })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use crate::{Adpcm, Bus, Mixer, Play, Sound};

    fn compressed(blocks: usize) -> Arc<Sound> {
        let data = vec![0x11_u8; blocks * 16];
        Arc::new(Sound::adpcm(Arc::new(Adpcm::new(&data)), 28_000).expect("sound"))
    }

    #[test]
    fn a_compressed_voice_is_listed_with_its_level_and_ends_on_time() {
        let mut mixer = Mixer::new(28_000);
        mixer.set_limiting(false);
        let sound = compressed(1000);
        assert_eq!(sound.frames(), 28_000);
        let id = mixer
            .play(Play {
                gain: 0.5,
                pan: Some(-1.0),
                ..Play::once(Arc::clone(&sound), Bus::Sfx)
            })
            .expect("a voice");
        let now = mixer.voices().next().expect("listed");
        assert_eq!((now.slot, now.rate_hz), (0, 28_000.0));
        assert!(
            now.level[0] > 0.49 && now.level[1] < 0.01,
            "{:?}",
            now.level
        );
        // Silent, and gone after its own second of samples.
        let mut out = vec![0.0; 2 * 27_999];
        mixer.render(&mut out);
        assert!(out.iter().all(|&sample| sample == 0.0));
        assert!(mixer.is_playing(id));
        mixer.render(&mut [0.0; 8]);
        assert!(!mixer.is_playing(id));
    }

    #[test]
    fn a_stopped_voice_keeps_its_start_while_it_fades_and_a_new_one_gets_another() {
        let mut mixer = Mixer::new(28_000);
        let id = mixer
            .play(Play::looping(compressed(100), Bus::Sfx))
            .expect("a voice");
        let first = mixer.voices().next().expect("listed").start;
        mixer.stop(id);
        let fading = mixer.voices().next().expect("listed");
        assert!(fading.releasing);
        assert_eq!(fading.start, first);
        mixer.render(&mut [0.0; 2048]);
        mixer
            .play(Play::once(compressed(100), Bus::Sfx))
            .expect("a voice");
        assert_ne!(mixer.voices().next().expect("listed").start, first);
    }
}
