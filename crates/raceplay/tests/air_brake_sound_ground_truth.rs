//! The held cues off the discs whose stop plays a release: `~AIRBRAKE_MONO` in a race whose air
//! brake is held and let go (`docs/ghidra/functions/psp-pulse-usa/air-brake-sound.md`), and
//! `~AUTOPILOT` in the same race when the Autopilot ends
//! (`docs/ghidra/functions/psp-pulse-usa/autopilot-sound-end.md`).
//!
//! **`#[ignore]`d and never run in CI**: it needs game content. Run with `just test-data`.

use oag_gameplay::PlayerInputs;
use oag_gameplay::cue::Cue;
use oag_gameplay::input::InputSnapshot;
use oag_raceplay::sound::{Ears, Queued, SoundRefs, frame_of};
use oag_raceplay::{Options, Race};

/// Enough for the press sound to end, and for the release sound.
const SPAN: usize = 180;

/// The `~AUTOPILOT` bank's three waveforms, in the order its list names them.
const BLIP: usize = 0;
const LOOP: usize = 1;
const RELEASE: usize = 2;

#[derive(Clone, Copy)]
enum How {
    Tick,
    Rebuild,
}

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

    /// Which of the `~AUTOPILOT` bank's waveforms sound, by the length and rate of each voice.
    fn autopilot_voices(&self) -> Vec<usize> {
        let banks = self.race.sounds();
        let keys: Vec<(usize, u32)> = [BLIP, LOOP, RELEASE]
            .map(|index| {
                let (sound, _) = banks.pick_at(Cue::Autopilot, index).expect("waveform");
                (sound.frames(), sound.sample_rate())
            })
            .to_vec();
        let mut heard: Vec<usize> = self.audio.output().with_mixer(|mixer| {
            mixer
                .voices()
                .filter(|voice| !voice.releasing)
                .filter_map(|voice| {
                    let key = (voice.sound.frames(), voice.sound.sample_rate());
                    keys.iter().position(|k| *k == key)
                })
                .collect()
        });
        heard.sort_unstable();
        heard
    }

    /// Arms the player's Autopilot for two seconds, and what of its cue sounds soon after it
    /// starts, late in the stint, just after it ends, and long after.
    fn autopilot(&mut self) -> [Vec<usize>; 4] {
        let slot = self.race.core.player_slot();
        self.race.core.sim.world.ships[slot].autopilot_timer = 2.0;
        let mut at = [const { Vec::new() }; 4];
        for tick in 1..=4 * 120 {
            self.tick(false);
            let which = match tick {
                5 => 0,
                100 => 1,
                126 => 2,
                480 => 3,
                _ => continue,
            };
            at[which] = self.autopilot_voices();
        }
        at
    }

    /// Which `~AIRBRAKE_MONO` and `~AUTOPILOT` waveforms sound, by the length and rate of each
    /// voice.
    fn held_cue_voices(&self) -> Vec<(Cue, usize)> {
        let banks = self.race.sounds();
        let keys: Vec<((Cue, usize), (usize, u32))> = [Cue::AirBrake, Cue::Autopilot]
            .into_iter()
            .flat_map(|cue| [0, 1, 2].map(|index| (cue, index)))
            .map(|(cue, index)| {
                let (sound, _) = banks.pick_at(cue, index).expect("waveform");
                ((cue, index), (sound.frames(), sound.sample_rate()))
            })
            .collect();
        let mut heard: Vec<(Cue, usize)> = self.audio.output().with_mixer(|mixer| {
            mixer
                .voices()
                .filter(|voice| !voice.releasing)
                .filter_map(|voice| {
                    let key = (voice.sound.frames(), voice.sound.sample_rate());
                    keys.iter()
                        .find(|(_, k)| *k == key)
                        .map(|(named, _)| *named)
                })
                .collect()
        });
        heard.sort_unstable_by_key(|(cue, index)| (*cue == Cue::Autopilot, *index));
        heard
    }

    /// The left brake down and the Autopilot running for long enough to outlast the test.
    fn hold_brake_and_autopilot(&mut self) -> Vec<(Cue, usize)> {
        let slot = self.race.core.player_slot();
        self.race.core.sim.world.ships[slot].autopilot_timer = 60.0;
        for _ in 0..SPAN {
            self.tick(true);
        }
        self.held_cue_voices()
    }

    /// The game's pause screen: the race's sounds parked, the world not stepped, the pause
    /// screen resumed.
    fn pause(&mut self) -> usize {
        self.audio.park_race_sfx();
        for _ in 0..60 {
            self.audio.tick();
        }
        let held = self.audio.held_race_voices();
        self.audio.resume_race_voices();
        held
    }

    /// The race's sounds as they stand, handed to a tick or to a seek's rebuild.
    fn sound(&mut self, how: How) {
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
        let frame = frame_of(&race.core, sounds, ears, Queued::default());
        match how {
            How::Tick => self.audio.race_tick(frame),
            How::Rebuild => self.audio.rebuild_race_sfx(frame, race.core.sim.world.tick),
        }
    }

    fn rebuild(&mut self) {
        self.sound(How::Rebuild);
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
        self.sound(How::Tick);
        self.audio.tick();
        self.audio
            .output()
            .with_mixer(|mixer| mixer.active_voices())
    }
}

/// How many voices a held brake adds to the same race without one: soon after it goes down, at
/// the end of a long hold, soon after it is let go, and long after. The braked race comes back
/// for the Autopilot.
fn added(image: &str) -> Option<([usize; 4], Heard)> {
    let (mut braked, mut plain) = (Heard::new(image)?, Heard::new(image)?);
    let more: Vec<usize> = (0..3 * SPAN)
        .map(|tick| {
            let with = braked.tick(tick < SPAN);
            with.checked_sub(plain.tick(false))
                .expect("the brake took a voice away")
        })
        .collect();
    let counts = [more[3], more[SPAN - 1], more[SPAN + 6], more[3 * SPAN - 1]];
    Some((counts, braked))
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn pulse_plays_a_press_a_loop_and_a_release() {
    for image in ["pulse-psp-eu.chd", "pulse-psp-usa.chd", "pulse-ps2-eu.chd"] {
        if let Some((added, mut race)) = added(image) {
            assert_eq!(added, [2, 1, 1, 0], "{image}");
            assert_eq!(
                race.autopilot(),
                [vec![BLIP], vec![LOOP], vec![RELEASE], vec![]],
                "{image}: the Autopilot's cue"
            );
        }
    }
}

/// Pure's cue lists are run for the Autopilot alone, on its measured tick
/// (`docs/ghidra/functions/psp-pure-usa/sequencer-tick.md`): its air brake is one loop with no
/// release, its Autopilot a blip, a loop and a release.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn pure_plays_one_air_brake_loop_and_the_autopilots_release() {
    for image in ["pure-psp-eu.chd", "pure-psp-usa.chd"] {
        if let Some((added, mut race)) = added(image) {
            assert_eq!(added, [1, 1, 0, 0], "{image}");
            assert_eq!(
                race.autopilot(),
                [vec![BLIP], vec![LOOP], vec![RELEASE], vec![]],
                "{image}: the Autopilot's cue"
            );
        }
    }
}

/// Pulse's pause mutes the held brake and Autopilot without stopping them, and the resume goes
/// on with both and replays no press sound (`docs/ui/pause-menu.md`, "Sound").
#[test]
#[ignore = "needs a disc image in data/images/"]
fn pulse_holds_the_brake_and_the_autopilot_through_a_pause() {
    for image in ["pulse-psp-eu.chd", "pulse-psp-usa.chd", "pulse-ps2-eu.chd"] {
        let Some(mut kept) = Heard::new(image) else {
            continue;
        };
        let before = kept.hold_brake_and_autopilot();
        assert_eq!(
            before.len(),
            2,
            "{image}: one brake loop, one Autopilot loop: {before:?}"
        );
        assert!(kept.pause() >= 2, "{image}: nothing was held");
        kept.tick(true);
        assert_eq!(kept.held_cue_voices(), before, "{image}: the resume");

        // Let go in the pause: the release plays on the first tick after it.
        kept.pause();
        kept.tick(false);
        let released = kept.held_cue_voices();
        assert!(
            released.contains(&(Cue::AirBrake, 2)) && !released.contains(&before[0]),
            "{image}: the release after the resume: {released:?}"
        );

        // Pressed in the pause: the press sound starts with the resume.
        for _ in 0..SPAN {
            kept.tick(false);
        }
        kept.pause();
        kept.tick(true);
        assert!(
            kept.held_cue_voices().contains(&(Cue::AirBrake, 0)),
            "{image}: the press after the resume"
        );

        // A rewind from the pause screen's photo mode rebuilds the race's sounds and leaves
        // no held loop behind it.
        kept.hold_brake_and_autopilot();
        kept.audio.park_race_sfx();
        kept.rebuild();
        kept.audio.resume_race_voices();
        kept.audio.stop_race_sfx();
        assert_eq!(
            kept.held_cue_voices(),
            vec![],
            "{image}: the rewind left a loop"
        );

        // Restart and quit cut everything at once.
        kept.audio.park_race_sfx();
        kept.audio.stop_race_sfx();
        assert_eq!(kept.held_cue_voices(), vec![], "{image}: left the race");
    }
}
