use std::sync::Arc;

use super::*;

fn ramp(frames: i16) -> Arc<Sound> {
    let samples = (0..frames).map(|n| n * 7).collect();
    Arc::new(Sound::new(samples, 1, 22_050).expect("sound"))
}

fn started(sound: Arc<Sound>, gain: f32, looping: bool) -> (Mixer, VoiceId) {
    let mut mixer = Mixer::new(44_100);
    mixer.set_limiting(false);
    let play = Play {
        gain,
        looping,
        ..Play::once(sound, Bus::Sfx)
    };
    let id = mixer.play(play).expect("a free voice");
    (mixer, id)
}

#[test]
fn a_voice_at_no_gain_is_where_a_heard_one_would_be() {
    for looping in [false, true] {
        let (mut heard, a) = started(ramp(1_500), 1.0, looping);
        let (mut unheard, b) = started(ramp(1_500), 0.0, looping);
        let (mut x, mut y) = ([0.0; 1_600], [1.0; 1_600]);
        heard.render(&mut x);
        unheard.render(&mut y);
        assert!(y.iter().all(|s| *s == 0.0));
        assert_eq!(heard.position(a), unheard.position(b));
        unheard.set_gain(b, 1.0);
        for _ in 0..3 {
            heard.render(&mut x);
            unheard.render(&mut y);
            assert_eq!(x, y, "looping {looping}");
            assert_eq!(heard.is_playing(a), unheard.is_playing(b));
        }
    }
}

#[test]
fn a_one_shot_at_no_gain_ends_and_frees_its_voice() {
    let (mut mixer, id) = started(ramp(100), 0.0, false);
    mixer.render(&mut [0.0; 1_600]);
    assert!(!mixer.is_playing(id));
    assert_eq!(mixer.active_voices(), 0);
}

/// A mono voice takes a shorter loop than a stereo one; the same source doubled into two
/// channels is mixed by the general loop, and both must give the same bits, through the
/// fade, the end and the wrap.
#[test]
fn the_mono_loop_gives_the_general_loops_samples() {
    let mono: Vec<i16> = (0..3_000_i16).map(|n| (n % 97) * 301 - 14_000).collect();
    let stereo: Vec<i16> = mono.iter().flat_map(|s| [*s, *s]).collect();
    let mono = Arc::new(Sound::new(mono, 1, 22_050).expect("sound"));
    let stereo = Arc::new(Sound::new(stereo, 2, 22_050).expect("sound"));
    for looping in [false, true] {
        let (mut one, a) = started(mono.clone(), 0.7, looping);
        let (mut two, b) = started(stereo.clone(), 0.7, looping);
        let (mut x, mut y) = ([0.0; 1_600], [0.0; 1_600]);
        for _ in 0..12 {
            one.render(&mut x);
            two.render(&mut y);
            assert_eq!(x, y, "looping {looping}");
            assert_eq!(one.position(a), two.position(b));
        }
    }
}
