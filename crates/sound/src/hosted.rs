//! A player whose output a host renders itself: a console, whose audio thread and DSP stream
//! are its own. No device is opened.

use oag_audio::{MixerHandle, Output};

use crate::Audio;

impl Audio {
    /// [`Audio::open`] without a device, mixing at `sample_rate`. The host renders
    /// [`Audio::mixer_handle`]; nothing else may advance the mixer, so [`Audio::tick`] is
    /// not for such a host.
    #[must_use]
    pub fn hosted(settings: &crate::settings::Settings, sample_rate: u32) -> Self {
        Self::on(settings, Output::null(sample_rate), None)
    }

    /// The mixer the host renders.
    #[must_use]
    pub fn mixer_handle(&self) -> MixerHandle {
        self.output.mixer_handle()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use oag_audio::{Bus, Play, Sound};

    use crate::Audio;

    /// A voice the player starts is what the host's handle renders, at the rate asked for.
    #[test]
    fn the_host_renders_the_voices_the_player_holds() {
        let audio = Audio::hosted(&crate::settings::Settings::default(), 32_728);
        assert_eq!(audio.output.sample_rate(), 32_728);
        let sound = Arc::new(Sound::new(vec![8_000; 32_728], 1, 32_728).expect("sound"));
        audio
            .output
            .with_mixer(|mixer| mixer.play(Play::once(sound, Bus::Sfx)))
            .expect("a voice");
        let mut out = [0.0_f32; 512];
        audio.mixer_handle().render(&mut out);
        assert!(
            out.iter().any(|&sample| sample != 0.0),
            "the voice is heard"
        );
    }
}
