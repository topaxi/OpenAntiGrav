//! The voice-over of the flight over the grid: asked for, heard, stopped, and then the race's
//! song ([`Field::flight_voice`], [`Jukebox::speak`]).

#![cfg(feature = "sound")]

use n3ds_drive::field::{Choice, Field};
use n3ds_drive::music::{self, Jukebox, Want};
use n3ds_drive::replay::Pad;
use n3ds_drive::{Button, Input};
use oag_audio::MusicStream;

/// Bytes a jukebox's entry places are apart.
const PLACE: usize = 8 * 1024;

fn flying(image: &str) -> Field {
    let mut field = Field::load(image, &Choice::default()).expect("the race");
    let none = field.bake_plans().expect("plans");
    field.take_plans(&none).expect("plans");
    field.play_flyby();
    field
}

fn pad(held: u32, input: &mut Input) -> oag_gameplay::InputSnapshot {
    Pad {
        held,
        x: 0,
        y: 0,
        brake: false,
    }
    .snapshot(input)
}

#[test]
#[ignore = "needs a Wipeout Pulse disc image in data/images/"]
fn the_flight_asks_for_its_voice_over_and_gives_way_to_the_song() {
    let image = oag_testdata::image("pulse-psp-eu.chd").expect("the image");
    let image = image.to_str().expect("a path");
    let lock = oag_pulse::TITLE
        .pre_race
        .expect("a flight")
        .lock_ticks
        .value;

    let scratch = oag_testdata::scratch::dir("flight-voice");
    let folder = scratch.path().to_path_buf();
    for dir in ["music", "voice"] {
        std::fs::create_dir_all(folder.join(dir)).expect("a folder");
    }
    std::fs::write(folder.join(music::track(0)), vec![0; 40 * PLACE]).expect("a song");

    let mut field = flying(image);
    let entry = field.flight_voice().expect("a voice-over").entry.to_owned();
    assert_eq!(music::voice(&entry), "voice/16_Track.adp");
    std::fs::write(folder.join(music::voice(&entry)), vec![0; PLACE]).expect("the clip");

    let stream = MusicStream::default();
    let mut jukebox = Jukebox::new(folder.clone(), stream.clone());
    jukebox.want(Want::Race);
    let mut input = Input::default();
    let (mut asked, mut over, mut heard_ticks) = (None, None, 0);
    for tick in 1..4_000_u64 {
        let voice = field.flight_voice();
        jukebox.speak(voice.map(|voice| music::voice(voice.entry)).as_deref());
        jukebox.pump();
        let heard = voice.is_some_and(|voice| voice.wanted) && jukebox.speaking();
        let early = field.race.core.sim.world.tick < oag_raceplay::countdown::GO_TICK;
        if voice.is_none() {
            over = Some(tick);
            assert!(!jukebox.speaking(), "the voice is dropped with the flight");
            assert!(
                music::held(false, early, false, false),
                "the song waits for GO"
            );
            break;
        }
        if heard {
            asked.get_or_insert(tick);
            heard_ticks += 1;
            assert!(
                !music::held(false, early, true, true),
                "GO holds no voice-over"
            );
            assert!(music::held(true, early, true, true), "a pause does");
        } else {
            assert!(
                music::held(false, early, true, false),
                "nothing is heard yet"
            );
        }
        stream.clear();
        field.tick(pad(0, &mut input));
    }
    // The flight's first tick is `play_flyby`'s own.
    assert_eq!(asked, Some(u64::from(lock) + 1));
    assert!(heard_ticks > 1_000, "{heard_ticks} ticks");
    let over = over.expect("the flight ends by itself");
    assert_eq!(
        field.race.core.sim.world.tick, 0,
        "tick {over}: still on the grid"
    );
    assert_eq!(stream.queued(), 16 * 1024, "the song, from its start");
}

#[test]
#[ignore = "needs a Wipeout Pulse disc image in data/images/"]
fn a_skip_ends_the_voice_over_at_once() {
    let image = oag_testdata::image("pulse-psp-eu.chd").expect("the image");
    let image = image.to_str().expect("a path");
    let lock = oag_pulse::TITLE
        .pre_race
        .expect("a flight")
        .lock_ticks
        .value;
    for (press, heard) in [(u64::from(lock) - 1, false), (u64::from(lock) * 5, true)] {
        let mut field = flying(image);
        let mut input = Input::default();
        let mut wanted = false;
        let mut tick = 0;
        while let Some(voice) = field.flight_voice() {
            wanted |= voice.wanted;
            let held = if tick == press {
                Button::Cross.bit()
            } else {
                0
            };
            field.tick(pad(held, &mut input));
            tick += 1;
            assert!(tick <= press + 2, "a press at {press} ends the flight");
        }
        assert_eq!(wanted, heard, "skipped at {press}");
    }
}
