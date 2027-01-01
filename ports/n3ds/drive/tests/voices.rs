//! The voices of the engine's mixer as a sound chip is told them (`src/voices.rs`).

#![cfg(feature = "sound")]

use std::sync::Arc;

use oag_audio::{Adpcm, Bus, Mixer, Play, Sound};

use n3ds_drive::Input;
use n3ds_drive::field::{Choice, Field};
use n3ds_drive::replay::Pad;
use n3ds_drive::sound::Sound as Player;
use n3ds_drive::voices::{Command, Tracker};
use oag_audio::Listener;
use oag_audio::mixer::MUSIC_MASTER_TRIM;
use oag_raceplay::front::options::Volumes;

/// The tests that load banks take turns: `Player::footprint` reads a count of compressed
/// bytes the whole process shares.
static BANKS: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn waveform() -> Arc<Sound> {
    // 100 blocks: 2,800 samples.
    let adpcm = Arc::new(Adpcm::new(&[0x11; 1600]));
    Arc::new(Sound::adpcm(adpcm, 22_050).expect("sound"))
}

fn told(tracker: &mut Tracker, mixer: &Mixer) -> Vec<Command> {
    let mut out = Vec::new();
    tracker.follow(mixer, &mut out);
    out
}

#[test]
fn a_start_is_told_once_with_the_chips_words_and_a_stop_after_it() {
    let mut mixer = Mixer::new(44_100);
    let mut tracker = Tracker::default();
    let id = mixer
        .play(Play {
            gain: 0.5,
            ..Play::looping(waveform(), Bus::Sfx)
        })
        .expect("a voice");
    let out = told(&mut tracker, &mixer);
    assert!(
        matches!(
            out.as_slice(),
            [Command::Start {
                voice: 0,
                pitch: 2048,
                level: [2048, 2048],
                looping: true,
                delay: 0,
                ..
            }]
        ),
        "{out:?}"
    );
    assert!(told(&mut tracker, &mixer).is_empty(), "nothing changed");
    mixer.set_gain(id, 0.25);
    assert!(matches!(
        told(&mut tracker, &mixer).as_slice(),
        [Command::Set {
            level: [1024, 1024],
            ..
        }]
    ));
    mixer.stop(id);
    assert!(matches!(
        told(&mut tracker, &mixer).as_slice(),
        [Command::Stop { voice: 0 }]
    ));
    mixer.render(&mut [0.0; 2048]);
    assert!(told(&mut tracker, &mixer).is_empty(), "stopped once");
}

#[test]
fn a_one_shot_that_runs_out_is_left_to_the_chip_and_a_delay_is_told_with_it() {
    let mut mixer = Mixer::new(44_100);
    let mut tracker = Tracker::default();
    let id = mixer
        .play(Play::once(waveform(), Bus::Sfx))
        .expect("a voice");
    mixer.delay_start(id, 0.5);
    assert!(matches!(
        told(&mut tracker, &mixer).as_slice(),
        [Command::Start { delay: 22_050, .. }]
    ));
    mixer.render(&mut vec![0.0; 2 * 44_100]);
    assert!(told(&mut tracker, &mixer).is_empty());
}

#[test]
fn a_new_voice_in_a_slot_whose_loop_still_sounds_stops_it_first() {
    let mut mixer = Mixer::new(44_100);
    let mut tracker = Tracker::default();
    let id = mixer
        .play(Play::looping(waveform(), Bus::Sfx))
        .expect("a voice");
    told(&mut tracker, &mixer);
    mixer.stop(id);
    mixer.render(&mut [0.0; 2048]);
    mixer
        .play(Play::once(waveform(), Bus::Sfx))
        .expect("a voice");
    assert!(matches!(
        told(&mut tracker, &mixer).as_slice(),
        [Command::Stop { voice: 0 }, Command::Start { voice: 0, .. }]
    ));
}

#[test]
#[ignore = "needs a Wipeout Pulse disc image in data/images/"]
fn a_race_keys_the_chip_with_the_banks_own_adpcm() {
    let _banks = BANKS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let image = oag_testdata::image("pulse-psp-eu.chd").expect("the image");
    let image = image.to_str().expect("a path");
    let choice = Choice {
        ai_ours: false,
        weapons: true,
        ..Choice::default()
    };
    let mut field = Field::load(image, &choice).expect("the race");
    let none = field.bake_plans().expect("plans");
    field.take_plans(&none).expect("plans");
    let mut sound = Player::compressed();
    sound.load(image, &choice, &mut field).expect("banks");
    assert!(sound.footprint() > 500_000, "{} B", sound.footprint());
    field.race.core.sim.set_autopilot(true);
    let mut input = Input::default();
    let (mut starts, mut commands) = (0, Vec::new());
    for _ in 0..600 {
        field.tick(
            Pad {
                held: 0,
                x: 0,
                y: 0,
                brake: false,
            }
            .snapshot(&mut input),
        );
        sound.tick(&mut field, Listener::at_origin());
        commands.clear();
        sound.commands(&mut commands);
        sound.advance();
        for command in &commands {
            if let Command::Start { sound, .. } = command {
                assert!(sound.compressed().is_some(), "a decoded waveform was keyed");
                starts += 1;
            }
        }
    }
    assert!(starts >= 16, "the countdown and the engines: {starts}");
}

#[test]
#[ignore = "needs a Wipeout Pulse disc image in data/images/"]
fn a_compressed_zone_race_keys_the_milestone_announcer() {
    let _banks = BANKS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let image = oag_testdata::image("pulse-psp-eu.chd").expect("the image");
    let image = image.to_str().expect("a path");
    let choice = Choice {
        mode: oag_race::Mode::Zone,
        ..Choice::default()
    };
    let mut field = Field::load(image, &choice).expect("the race");
    let none = field.bake_plans().expect("plans");
    field.take_plans(&none).expect("plans");
    let mut sound = Player::compressed();
    sound.load(image, &choice, &mut field).expect("banks");
    field.race.core.sim.set_autopilot(true);
    let mut input = Input::default();
    let mut commands = Vec::new();
    // Zone 5, the first milestone, is under a minute and a half into a run.
    for _ in 0..5_400 {
        field.tick(
            Pad {
                held: 0,
                x: 0,
                y: 0,
                brake: false,
            }
            .snapshot(&mut input),
        );
        sound.tick(&mut field, Listener::at_origin());
        commands.clear();
        sound.commands(&mut commands);
        sound.advance();
        // "CLEAR" is keyed over a second after "ZONE"; no other cue waits so long.
        let late = commands.iter().any(|command| {
            matches!(command, Command::Start { delay, .. } if *delay > n3ds_drive::voices::RATE)
        });
        if late {
            return;
        }
    }
    panic!("no milestone line was keyed");
}

#[test]
fn the_rows_move_their_buses_and_the_master_stays_at_full() {
    let mut player = Player::new(32_728);
    player.set_mix(&Volumes {
        music_volume: 50,
        sfx_volume: 25,
        ..Volumes::default()
    });
    player.mixer().with_mixer(|mixer| {
        assert!((mixer.bus_gain(Bus::Music) - 0.5 * MUSIC_MASTER_TRIM).abs() < 1e-6);
        assert!((mixer.master_gain() - 1.0).abs() < 1e-6);
    });
}

/// What a Zone race sounds like to `ticks`, rendered as the 3DS renders it.
fn rendered_zone(image: &str, speech_volume: u32, ticks: u32) -> Vec<f32> {
    let choice = Choice {
        mode: oag_race::Mode::Zone,
        ..Choice::default()
    };
    let mut field = Field::load(image, &choice).expect("the race");
    let none = field.bake_plans().expect("plans");
    field.take_plans(&none).expect("plans");
    let mut sound = Player::new(32_728);
    sound.load(image, &choice, &mut field).expect("banks");
    sound.set_mix(&Volumes {
        speech_volume,
        ..Volumes::default()
    });
    field.race.core.sim.set_autopilot(true);
    let mut input = Input::default();
    let mut heard = Vec::new();
    let mut tick = [0.0_f32; 2 * 545];
    for _ in 0..ticks {
        field.tick(
            Pad {
                held: 0,
                x: 0,
                y: 0,
                brake: false,
            }
            .snapshot(&mut input),
        );
        sound.tick(&mut field, Listener::at_origin());
        sound.mixer().with_mixer(|mixer| mixer.render(&mut tick));
        heard.extend_from_slice(&tick);
    }
    heard
}

#[test]
#[ignore = "needs a Wipeout Pulse disc image in data/images/"]
fn a_rendered_zone_race_speaks_and_the_announcer_row_silences_it() {
    let _banks = BANKS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let image = oag_testdata::image("pulse-psp-eu.chd").expect("the image");
    let image = image.to_str().expect("a path");
    let (loud, quiet) = (
        rendered_zone(image, 100, 5_400),
        rendered_zone(image, 0, 5_400),
    );
    let apart = loud
        .iter()
        .zip(&quiet)
        .filter(|(a, b)| (*a - *b).abs() > 1e-3)
        .count();
    // A second of one channel: the first milestone's lines are longer than that.
    assert!(apart > 32_728, "{apart} samples carry the announcer");
}

#[test]
#[ignore = "needs a Wipeout Pulse disc image in data/images/"]
fn the_effects_are_back_at_full_after_the_flight_over_the_grid() {
    let _banks = BANKS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let image = oag_testdata::image("pulse-psp-eu.chd").expect("the image");
    let image = image.to_str().expect("a path");
    for mut sound in [Player::new(32_728), Player::compressed()] {
        let choice = Choice::default();
        let mut field = Field::load(image, &choice).expect("the race");
        let none = field.bake_plans().expect("plans");
        field.take_plans(&none).expect("plans");
        sound.load(image, &choice, &mut field).expect("banks");
        sound.set_mix(&Volumes::default());
        field.play_flyby();
        assert!(field.race.intro_to_play(), "Pulse flies the grid");
        let full = sound.mixer().with_mixer(|mixer| mixer.bus_gain(Bus::Sfx));
        assert!(full > 0.0);
        let mut input = Input::default();
        let mut flown = 0;
        let mut quietest = full;
        while flown < 2_000 {
            field.tick(
                Pad {
                    held: 0,
                    x: 0,
                    y: 0,
                    brake: false,
                }
                .snapshot(&mut input),
            );
            sound.tick(&mut field, Listener::at_origin());
            sound.advance();
            let gain = sound.mixer().with_mixer(|mixer| mixer.bus_gain(Bus::Sfx));
            quietest = quietest.min(gain);
            flown += 1;
            if !field.race.flying_grid() {
                break;
            }
        }
        assert!(!field.race.flying_grid(), "the flight ends");
        assert!(quietest < 1e-6, "the flight opens in silence: {quietest}");
        let after = sound.mixer().with_mixer(|mixer| mixer.bus_gain(Bus::Sfx));
        assert!(
            (after - full).abs() < 1e-6,
            "effects at {after} of {full} after the flight"
        );
    }
}
