//! A race's sound effects on a console: the desktop's own banks, cues and mixer
//! (`oag_raceplay::sound`, `oag_sound::Audio`), without a camera or a device. The program
//! says where the listener is and renders [`Sound::mixer`] into its own output.

use oag_audio::{Listener, MixerHandle};
use oag_raceplay::sound::{self, Ears, Queued, RaceSounds, SoundRequest};
use oag_sound::{Audio, settings::Settings};

use crate::field::{Choice, Field};

/// The DSP's own rate on a 3DS.
pub const RATE: u32 = 32_728;

pub struct Sound {
    audio: Audio,
    /// The banks of the race now loaded.
    race: Option<RaceSounds>,
    /// What [`Self::race`] was loaded for, so a race restarted does not read it again.
    held: Option<Held>,
}

/// What a race's banks and track sounds depend on.
#[derive(PartialEq)]
struct Held {
    source: String,
    track: String,
    mode: oag_race::Mode,
    teams: Vec<String>,
}

impl Sound {
    /// A player mixing at `rate` with the settings a new desktop profile has.
    #[must_use]
    pub fn new(rate: u32) -> Self {
        Self {
            audio: Audio::hosted(&Settings::default(), rate),
            race: None,
            held: None,
        }
    }

    #[must_use]
    pub fn mixer(&self) -> MixerHandle {
        self.audio.mixer_handle()
    }

    /// Loads the banks of `field`'s race from `source` and has the race keep its cues for
    /// [`Self::tick`]. A cue that cannot be read is a line in the returned report and silence.
    /// What is already held for the same circuit, mode and teams is kept, and `None` returned.
    ///
    /// # Errors
    ///
    /// The source does not open or lacks the circuit.
    pub fn load(
        &mut self,
        source: &str,
        choice: &Choice,
        field: &mut Field,
    ) -> Result<Option<Vec<String>>, String> {
        self.audio.stop_race_sfx();
        let wanted = Held {
            source: source.to_owned(),
            track: choice.track.clone(),
            mode: choice.mode,
            teams: field.teams.clone(),
        };
        if let Some(sounds) = self
            .race
            .as_ref()
            .filter(|_| self.held.as_ref() == Some(&wanted))
        {
            field.race.hear(sounds);
            field.heard = true;
            return Ok(None);
        }
        // Before the next are read, so two sets are never held.
        self.race = None;
        self.held = None;
        let mut disc = oag_source::title::open_source(source, Vec::new(), Vec::new())
            .map_err(|e| format!("{e:#}"))?;
        let track = disc
            .archives
            .read_name(&choice.track)
            .map_err(|e| e.to_string())?;
        let mut report = Vec::new();
        let sounds = sound::load_race_sounds(
            &mut disc.archives,
            &SoundRequest {
                title: disc.title,
                mode: choice.mode,
                track: &choice.track,
                track_blob: &track,
                slot_teams: &field.teams,
                language: None,
            },
            &mut report,
        );
        self.audio.set_title_mix(disc.title);
        self.audio.arm_rear_low_pass(disc.title, &sounds.emitters);
        field.race.hear(&sounds);
        field.heard = true;
        self.race = Some(sounds);
        self.held = Some(wanted);
        Ok(Some(report))
    }

    /// Tells the voices what the tick `field` has just run sounds like from `listener`.
    ///
    /// Left out against the desktop: the cues the drawing half of the race raises (weapon
    /// hits, the leech beam, the HUD message), what the reticle does and where the Quake wave is.
    pub fn tick(&mut self, field: &mut Field, listener: Listener) {
        let Some(sounds) = &self.race else {
            return;
        };
        let sim = &mut field.race.core.sim;
        let queued = Queued {
            cues: sim.drain_cues(),
            mod_sounds: sim.drain_mod_sounds(),
            announcements: sim.drain_announcements(),
            class_announcements: sim.drain_class_announcements(),
        };
        let ears = Ears {
            listener,
            internal_view: false,
            sight: Default::default(),
            quake_point: None,
        };
        self.audio.race_tick(sound::frame_of(
            &field.race.core,
            sounds.refs(),
            ears,
            queued,
        ));
    }

    /// Holds the race's voices where they are, for a paused race.
    pub fn hold(&mut self) {
        self.audio.hold_race_voices();
    }

    pub fn resume(&mut self) {
        self.audio.resume_race_voices();
    }

    pub fn stop(&mut self) {
        self.audio.stop_race_sfx();
    }
}

/// The ticks' audio kept in memory, for a test's comparison of one machine's mix with another's.
#[derive(Default)]
pub struct Tape {
    samples: Vec<f32>,
}

impl Tape {
    /// Renders the 60th of a second that follows the tick just run.
    pub fn take_tick(&mut self, mixer: &MixerHandle) {
        mixer.render_tick(60, &mut self.samples);
    }

    /// The tape as a 16-bit WAV at `rate`.
    #[must_use]
    pub fn wav(&self, rate: u32) -> Vec<u8> {
        oag_audio::wav::from_samples(&self.samples, rate)
    }
}

/// One sample as the output takes it, as [`oag_audio::wav::from_samples`] writes it.
#[must_use]
pub fn pcm16(sample: f32) -> i16 {
    (sample * -f32::from(i16::MIN)).clamp(f32::from(i16::MIN), f32::from(i16::MAX)) as i16
}
