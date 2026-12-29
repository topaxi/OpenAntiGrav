//! The handles followed from the race's levels, over an in-memory loop: what Pure's cue is.
//! Pulse's list is `crates/raceplay/tests/air_brake_sound_ground_truth.rs`.

use std::sync::Arc;

use oag_audio::Sound;

use super::super::Loaded;
use super::*;

fn banks() -> Banks {
    let sound = Arc::new(Sound::new(vec![8_000; 4_410], 1, 44_100).expect("a sound"));
    Banks {
        sounds: [(
            Cue::AirBrake,
            Loaded {
                waveforms: vec![(sound, true)],
                limits: Default::default(),
            },
        )]
        .into_iter()
        .collect(),
        ..Default::default()
    }
}

/// The left and right energy of the next tick.
fn heard(mixer: &mut Mixer) -> [f32; 2] {
    let mut out = vec![0.0; 2 * 735];
    mixer.render(&mut out);
    [0, 1].map(|side| out.chunks(2).map(|frame| frame[side] * frame[side]).sum())
}

#[test]
fn a_held_side_loops_on_its_own_side_until_it_is_let_go() {
    let (banks, mut mixer, mut rng) = (banks(), Mixer::new(44_100), Rng::new(1));
    let mut handles = Handles::default();
    let mut sides = [[None; 2]; MAX_SHIPS];

    handles.drive(&sides, &banks, &mut mixer, &mut rng);
    assert_eq!(mixer.active_voices(), 0);

    sides[0][0] = Some(315);
    for _ in 0..30 {
        handles.drive(&sides, &banks, &mut mixer, &mut rng);
        assert_eq!(mixer.active_voices(), 1, "a held side is one handle");
        heard(&mut mixer);
    }
    let [left, right] = heard(&mut mixer);
    assert!(left > 2.0 * right, "{left} against {right}");

    sides[0] = [None, Some(45)];
    handles.drive(&sides, &banks, &mut mixer, &mut rng);
    heard(&mut mixer);
    let [left, right] = heard(&mut mixer);
    assert!(right > 2.0 * left, "{right} against {left}");
    assert_eq!(mixer.active_voices(), 1, "the left loop outlived its brake");

    handles.stop_all(&mut mixer);
    heard(&mut mixer);
    assert_eq!(mixer.active_voices(), 0);
}
