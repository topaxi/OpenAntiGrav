//! A race's sound effects on a console: the desktop's own banks, cues and mixer
//! (`oag_raceplay::sound`, `oag_sound::Audio`), without a camera or a device. The program
//! says where the listener is, then either renders [`Sound::mixer`] into its own output or,
//! built with [`Sound::compressed`], takes [`Sound::commands`] to its sound chip.

use oag_audio::{Listener, MixerHandle};
use oag_raceplay::front::options::Volumes;
use oag_raceplay::sound::{self, Ears, Queued, RaceSounds, SoundRequest};
use oag_sound::sfx::pcm_memo;
use oag_sound::{Audio, Volume, settings::Settings};

use crate::field::{Choice, Field};
use crate::voices::{self, Command, Tracker};
use oag_raceplay::intro_camera::IntroCue;

/// The DSP's own rate on a 3DS.
pub const RATE: u32 = 32_728;

pub struct Sound {
    audio: Audio,
    /// The banks of the race now loaded.
    race: Option<RaceSounds>,
    /// What [`Self::race`] was loaded for, so a race restarted does not read it again.
    held: Option<Held>,
    /// The banks stay PS-ADPCM and the mixer only keeps time.
    compressed: bool,
    /// What the race's banks hold of them.
    footprint: usize,
    tracker: Tracker,
    /// Each cue raised and voice started, a line each, while a comparison collects them.
    log: Option<Vec<String>>,
    tick: u64,
}

/// What a race's banks and track sounds depend on.
#[derive(PartialEq)]
struct Held {
    source: String,
    track: String,
    mode: oag_race::Mode,
    teams: Vec<String>,
}

/// Inputs to [`Sound::load_from`] when the caller already holds an open archive set.
pub struct LoadFrom<'a> {
    pub archives: &'a mut oag_assets::Archives,
    pub title: &'static oag_title::Title,
    pub source: &'a str,
    pub choice: &'a Choice,
    pub teams: &'a [String],
    pub emitters: &'a oag_sound::sfx::TrackEmitters,
}

impl Sound {
    /// A player mixing at `rate` with the settings a new desktop profile has.
    #[must_use]
    pub fn new(rate: u32) -> Self {
        Self {
            audio: Audio::hosted(&Settings::default(), rate),
            race: None,
            held: None,
            compressed: false,
            footprint: 0,
            tracker: Tracker::default(),
            log: None,
            tick: 0,
        }
    }

    /// The volume rows, as the desktop's buses take them; the master stays at full.
    pub fn set_mix(&mut self, volumes: &Volumes) {
        let percent = |percent: u32| Volume::try_from(percent.min(100)).unwrap_or_default();
        self.audio.apply(&Settings {
            music_volume: percent(volumes.music_volume),
            sfx_volume: percent(volumes.sfx_volume),
            speech_volume: percent(volumes.speech_volume),
            ..Settings::default()
        });
    }

    /// A player for a console whose sound chip plays the banks' own waveforms. Its mixer
    /// is never rendered and keeps the voices' time: [`Self::commands`] after each tick, then
    /// [`Self::advance`].
    #[must_use]
    pub fn compressed() -> Self {
        let mut sound = Self::new(voices::RATE);
        sound.compressed = true;
        sound
    }

    /// Bytes of compressed waveforms the race's banks hold.
    #[must_use]
    pub fn footprint(&self) -> usize {
        self.footprint
    }

    /// Starts collecting a line for each cue and each voice started.
    pub fn log_keys(&mut self) {
        self.log = Some(Vec::new());
        self.tick = 0;
    }

    /// The lines collected so far.
    #[must_use]
    pub fn take_log(&mut self) -> Vec<String> {
        self.log.as_mut().map(core::mem::take).unwrap_or_default()
    }

    /// What the chip is to be told after a tick, a stop or a pause.
    pub fn commands(&mut self, out: &mut Vec<Command>) {
        let from = out.len();
        let tracker = &mut self.tracker;
        self.audio
            .mixer_handle()
            .with_mixer(|mixer| tracker.follow(mixer, out));
        if let Some(log) = &mut self.log {
            log.extend(
                out[from..]
                    .iter()
                    .filter_map(|command| voices::line(self.tick.saturating_sub(1), command)),
            );
        }
    }

    /// Moves the voices of a compressed player on by the tick just told.
    pub fn advance(&mut self) {
        if self.compressed {
            self.audio
                .mixer_handle()
                .with_mixer(|mixer| mixer.skip_tick(60));
        }
    }

    /// Holds the voices for the pause screen, as the desktop's does: the held loops end and
    /// are made again on [`Self::resume`], a start still to come waits.
    pub fn park(&mut self) {
        self.audio.park_race_sfx();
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
    /// The source does not open.
    pub fn load(
        &mut self,
        source: &str,
        choice: &Choice,
        field: &mut Field,
    ) -> Result<Option<Vec<String>>, String> {
        let mut disc = oag_source::title::open_server_source(source, Vec::new(), Vec::new())
            .map_err(|e| format!("{e:#}"))?;
        let from = LoadFrom {
            archives: &mut disc.archives,
            title: disc.title,
            source,
            choice,
            teams: &field.teams,
            emitters: &field.emitters,
        };
        let result = self.load_from(from, None);
        if result.is_ok()
            && let Some(sounds) = &self.race
        {
            field.race.hear(sounds);
            field.heard = true;
        }
        result
    }

    /// As [`Self::load`], reusing an already-open archive set and optionally wiring `field`.
    /// Passing `field: None` loads and caches the banks (recording their disc reads) without
    /// needing a constructed [`Field`].
    ///
    /// # Errors
    ///
    /// Returns an error only if called via [`Self::load`] and the source fails to open.
    pub fn load_from(
        &mut self,
        from: LoadFrom<'_>,
        field: Option<&mut Field>,
    ) -> Result<Option<Vec<String>>, String> {
        self.audio.stop_race_sfx();
        let wanted = Held {
            source: from.source.to_owned(),
            track: from.choice.track.clone(),
            mode: from.choice.mode,
            teams: from.teams.to_vec(),
        };
        if let Some(sounds) = self
            .race
            .as_ref()
            .filter(|_| self.held.as_ref() == Some(&wanted))
        {
            if let Some(field) = field {
                field.race.hear(sounds);
                field.heard = true;
            }
            return Ok(None);
        }
        // Before the next are read, so two sets are never held.
        self.race = None;
        self.held = None;
        let mut report = Vec::new();
        let request = SoundRequest {
            title: from.title,
            mode: from.choice.mode,
            track: &from.choice.track,
            emitters: from.emitters.clone(),
            slot_teams: from.teams,
            language: None,
        };
        let before = oag_audio::Adpcm::live_bytes();
        let mut read = || sound::load_race_sounds(from.archives, &request, &mut report);
        let sounds = if self.compressed {
            let sounds = pcm_memo::scoped_as(pcm_memo::Form::Adpcm, read);
            self.footprint = oag_audio::Adpcm::live_bytes().saturating_sub(before);
            sounds
        } else {
            read()
        };
        self.audio.set_title_mix(from.title);
        self.audio.arm_rear_low_pass(from.title, &sounds.emitters);
        if let Some(field) = field {
            field.race.hear(&sounds);
            field.heard = true;
        }
        self.race = Some(sounds);
        self.held = Some(wanted);
        Ok(Some(report))
    }

    /// Tells the voices what the tick `field` has just run sounds like from `listener`.
    ///
    /// Left out against the desktop: the cues the drawing half of the race raises (weapon
    /// hits, the leech beam, the HUD message). The reticle's state is the simulation's own lock,
    /// which the desktop's drawn reticle follows.
    pub fn tick(&mut self, field: &mut Field, listener: Listener) {
        let Some(sounds) = &self.race else {
            return;
        };
        for cue in field.intro_effects.drain(..) {
            match cue {
                IntroCue::SilenceEffects => self.audio.silence_sfx(),
                IntroCue::FadeInEffects { per_tick } => self.audio.fade_in_sfx(per_tick),
                // The music's, taken by the field itself ([`Field::flight_voice`]).
                IntroCue::Start(_) | IntroCue::Stop => {}
            }
        }
        self.audio.tick_sfx_fade();
        // As the desktop's: under the flight a title that fades its effects in hears the
        // circuit, and any other stays silent.
        if field.race.flying_grid() && !field.race.intro_plays_race_sounds() {
            return;
        }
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
            sight: field.race.core.lock_state(),
            quake_points: field.race.core.quake_heard_from(),
        };
        if let Some(log) = &mut self.log {
            log.extend(
                queued
                    .cues
                    .iter()
                    .map(|event| format!("{} cue {:?} slot {}", self.tick, event.cue, event.slot)),
            );
        }
        self.tick += 1;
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

/// Runs `f` with decoded PS-ADPCM waveforms memoised across every bank load on this thread.
pub fn memoise_waveforms<R>(f: impl FnOnce() -> R) -> R {
    pcm_memo::scoped(f)
}

/// One sample as the output takes it, as [`oag_audio::wav::from_samples`] writes it.
#[must_use]
pub fn pcm16(sample: f32) -> i16 {
    (sample * -f32::from(i16::MIN)).clamp(f32::from(i16::MIN), f32::from(i16::MAX)) as i16
}
