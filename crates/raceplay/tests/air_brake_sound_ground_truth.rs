//! `~AIRBRAKE_MONO` off the discs, in a race whose air brake is held and let go
//! (`docs/ghidra/functions/psp-pulse-usa/air-brake-sound.md`).
//!
//! **`#[ignore]`d and never run in CI**: it needs game content. Run with `just test-data`.

use oag_gameplay::PlayerInputs;
use oag_gameplay::input::InputSnapshot;
use oag_raceplay::sound::{Ears, Queued, SoundRefs, frame_of};
use oag_raceplay::{Options, Race};

/// Enough for the press sound to end, and for the release sound.
const SPAN: usize = 180;

struct Heard {
    race: Race,
    audio: oag_sound::Audio,
}

impl Heard {
    fn new(image: &str) -> Option<Self> {
        let path = oag_testdata::image(image)?;
        let loaded = oag_raceplay::load(&Options {
            source: path.display().to_string(),
            class: "VENOM".to_string(),
            mode: oag_race::Mode::TimeTrial,
            seed: Some(1),
            ..Options::default()
        })
        .expect("loading the race");
        assert!(
            loaded
                .report
                .iter()
                .any(|line| line.starts_with("sfx: ~AIRBRAKE_MONO -> ")),
            "{image}: the cue did not load"
        );
        let mut race = Race::start(loaded.setup, loaded.view, loaded.modules);
        race.core.sim.world.tick = oag_race::COUNTDOWN_TICKS;
        let audio = oag_sound::Audio::open(
            &oag_sound::settings::Settings::default(),
            Some(std::path::PathBuf::from("/dev/null")),
            None,
            oag_audio::MIN_BUFFER,
            false,
        );
        Some(Self { race, audio })
    }

    /// One tick, and the voices that sound after it. The queued cues are dropped, so what is
    /// left is the held voices.
    fn tick(&mut self, left: bool) -> usize {
        let snapshot = InputSnapshot {
            airbrake_left: if left { 1.0 } else { 0.0 },
            ..InputSnapshot::default()
        };
        self.race.tick(&PlayerInputs::single(snapshot));
        drop(self.race.core.sim.drain_cues());
        let race = &self.race;
        let sounds = SoundRefs {
            banks: race.sounds(),
            emitters: race.track_emitters(),
            announcer: race.announcer(),
            class_announcer: race.class_announcer(),
        };
        let ears = Ears {
            listener: oag_audio::Listener::at_origin(),
            internal_view: false,
            sight: oag_race::sight::State::Absent,
            quake_points: [None; 2],
        };
        self.audio
            .race_tick(frame_of(&race.core, sounds, ears, Queued::default()));
        self.audio.tick();
        self.audio
            .output()
            .with_mixer(|mixer| mixer.active_voices())
    }
}

/// How many voices a held brake adds to the same race without one: soon after it goes down, at
/// the end of a long hold, soon after it is let go, and long after.
fn added(image: &str) -> Option<[usize; 4]> {
    let (mut braked, mut plain) = (Heard::new(image)?, Heard::new(image)?);
    let more: Vec<usize> = (0..3 * SPAN)
        .map(|tick| {
            let with = braked.tick(tick < SPAN);
            with.checked_sub(plain.tick(false))
                .expect("the brake took a voice away")
        })
        .collect();
    Some([more[3], more[SPAN - 1], more[SPAN + 6], more[3 * SPAN - 1]])
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn pulse_plays_a_press_a_loop_and_a_release() {
    for image in ["pulse-psp-eu.chd", "pulse-psp-usa.chd", "pulse-ps2-eu.chd"] {
        if let Some(added) = added(image) {
            assert_eq!(added, [2, 1, 1, 0], "{image}");
        }
    }
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn pure_plays_one_loop() {
    for image in ["pure-psp-eu.chd", "pure-psp-usa.chd"] {
        if let Some(added) = added(image) {
            assert_eq!(added, [1, 1, 0, 0], "{image}");
        }
    }
}
