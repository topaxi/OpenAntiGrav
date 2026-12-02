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

/// The countdown's voice, a pause during it, and the resume: the playhead stands where the pause
/// found it, the pause screen's own sound plays through it, and the voice goes on after.
#[test]
fn a_countdown_voice_waits_out_a_pause_and_goes_on_after_it() {
    let mut audio = audio();
    let ready = voice(&audio, Bus::Speech);
    ticks(&mut audio, 30);
    let before = at(&audio, ready);
    assert!(before > 0.4, "the voice is under way: {before}");

    audio.park_race_sfx();
    let accept = voice(&audio, Bus::Sfx);
    ticks(&mut audio, 60);
    assert_eq!(
        at(&audio, ready),
        before,
        "the playhead holds through the pause"
    );
    assert!(
        at(&audio, accept) > 0.9,
        "the pause screen's own sound is not held"
    );
    assert_eq!(audio.held_race_voices(), 1);

    audio.resume_race_voices();
    ticks(&mut audio, 30);
    let after = at(&audio, ready);
    assert!(
        (after - before - 0.5).abs() < 0.02,
        "it goes on from where it stood: {before} then {after}"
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
    let ready = voice(&audio, Bus::Speech);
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
