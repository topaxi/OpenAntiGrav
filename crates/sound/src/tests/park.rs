//! A pause that keeps the race holds the voices in flight where they are, and a resume lets them
//! go on from the same sample.

use super::*;

fn audio() -> Audio {
    Audio::open(
        &crate::settings::Settings::default(),
        None,
        None,
        oag_audio::MIN_BUFFER,
        true,
    )
}

fn voice(audio: &Audio, bus: Bus) -> oag_audio::VoiceId {
    let sound = Arc::new(Sound::new(vec![0i16; 44_100 * 2 * 4], 2, 44_100).expect("a sound"));
    audio
        .output()
        .with_mixer(|mixer| mixer.play(Play::once(sound, bus)))
        .expect("a free slot")
}

fn at(audio: &Audio, id: oag_audio::VoiceId) -> f64 {
    audio
        .output()
        .with_mixer(|mixer| mixer.position(id))
        .expect("still sounding")
}

fn ticks(audio: &mut Audio, count: usize) {
    for _ in 0..count {
        audio.tick();
    }
}

fn word_after(audio: &Audio, bus: Bus, seconds: f64) -> oag_audio::VoiceId {
    let id = voice(audio, bus);
    audio
        .output()
        .with_mixer(|mixer| mixer.delay_start(id, seconds));
    id
}

/// The countdown's `ready` is words on delays: a pause during it holds the words that have not
/// begun, so the next one starts the same time after the resume as it would have without the
/// pause, and lets the word already sounding play out, as the original does
/// (`docs/ui/pause-menu.md`, "Sound").
#[test]
fn a_countdown_voice_holds_its_later_words_through_a_pause() {
    let mut audio = audio();
    let sounding = voice(&audio, Bus::Speech);
    let later = word_after(&audio, Bus::Speech, 1.0);
    ticks(&mut audio, 30);
    assert_eq!(at(&audio, later), 0.0, "half a second of its delay is left");
    let word = at(&audio, sounding);

    audio.park_race_sfx();
    let accept = voice(&audio, Bus::Sfx);
    ticks(&mut audio, 60);
    assert_eq!(
        at(&audio, later),
        0.0,
        "the later word does not start in the pause"
    );
    assert!(
        (at(&audio, sounding) - word - 1.0).abs() < 0.02,
        "the sounding word is not cut: {word} then {}",
        at(&audio, sounding)
    );
    assert!(
        at(&audio, accept) > 0.9,
        "the pause screen's own sound plays"
    );
    assert_eq!(audio.held_race_voices(), 1);

    audio.resume_race_voices();
    ticks(&mut audio, 25);
    assert_eq!(at(&audio, later), 0.0, "still inside the delay it had left");
    ticks(&mut audio, 10);
    let started = at(&audio, later);
    assert!(
        (started - 5.0 / 60.0).abs() < 0.02,
        "it started half a second after the resume, 30 ticks: {started}"
    );
    assert_eq!(audio.held_race_voices(), 0);
}

/// The race song is the music player's and plays on its own terms: a pause does not freeze it.
#[test]
fn a_pause_leaves_the_music_voice_alone() {
    let mut audio = audio();
    let song = voice(&audio, Bus::Music);
    audio.park_race_sfx();
    ticks(&mut audio, 30);
    assert!(at(&audio, song) > 0.4);
    assert_eq!(audio.held_race_voices(), 0);
}

/// A pause that is not resumed (the race is quit or restarted) leaves no voice held: ending the
/// race's sound ends them.
#[test]
fn leaving_the_race_from_a_pause_ends_the_held_voices() {
    let mut audio = audio();
    let ready = word_after(&audio, Bus::Speech, 1.0);
    audio.park_race_sfx();
    assert_eq!(audio.held_race_voices(), 1);
    audio.stop_race_sfx();
    assert_eq!(audio.held_race_voices(), 0);
    ticks(&mut audio, 12);
    assert!(
        !audio.output().with_mixer(|mixer| mixer.is_playing(ready)),
        "the held voice faded out and freed its slot"
    );
}
