use std::sync::Arc;

use super::{Modulate, Modulation};
use crate::{Bus, Mixer, Play, Sound, VoiceId};

const RATE: u32 = 48_000;

/// Walks a list of modulations, one a step, and stays on the last.
#[derive(Debug, Clone)]
struct Steps(Vec<Modulation>, usize);

impl Modulate for Steps {
    fn current(&self) -> Modulation {
        self.0[self.1]
    }
    fn step(&mut self) -> Modulation {
        self.1 = (self.1 + 1).min(self.0.len() - 1);
        self.current()
    }
    fn boxed(&self) -> Box<dyn Modulate> {
        Box::new(self.clone())
    }
}

fn steps(of: impl IntoIterator<Item = Modulation>) -> Box<dyn Modulate> {
    Box::new(Steps(of.into_iter().collect(), 0))
}

fn gain(gain: f32) -> Modulation {
    Modulation {
        gain,
        ..Modulation::NONE
    }
}

fn turn(degrees: i32) -> Modulation {
    Modulation {
        degrees,
        ..Modulation::NONE
    }
}

fn mixer() -> Mixer {
    let mut mixer = Mixer::new(RATE);
    mixer.set_limiting(false);
    mixer
}

/// A flat one, so what comes out is the level.
fn play(mixer: &mut Mixer, frames: usize, looping: bool, pan: Option<f32>) -> VoiceId {
    let sound = Arc::new(Sound::new(vec![16_384; frames], 1, RATE).unwrap());
    let base = if looping {
        Play::looping(sound, Bus::Sfx)
    } else {
        Play::once(sound, Bus::Sfx)
    };
    mixer.play(Play { pan, ..base }).unwrap()
}

fn render(mixer: &mut Mixer, frames: usize) -> Vec<[f32; 2]> {
    let mut out = vec![0.0; frames * 2];
    mixer.render(&mut out);
    out.as_chunks::<2>().0.to_vec()
}

#[test]
fn a_modulator_steps_on_its_own_clock_inside_one_render() {
    let mut mixer = mixer();
    let voice = play(&mut mixer, 4096, true, None);
    let other = play(&mut mixer, 4096, true, None);
    mixer.set_gain(other, 0.0);
    let id = mixer.start_modulator(steps([gain(1.0), gain(0.5), gain(0.0)]), 240.0, 0.0);
    mixer.modulate(id, voice, 0);
    // 200 frames a step, whatever the buffer.
    let out = render(&mut mixer, 800);
    for (frame, want) in [(0, 0.5), (199, 0.5), (200, 0.25), (399, 0.25), (400, 0.0)] {
        assert_eq!(out[frame][0], want, "frame {frame}");
    }
    assert_eq!(
        mixer.modulation(other),
        Modulation::NONE,
        "only the voices it was handed"
    );
}

#[test]
fn the_buffer_length_does_not_move_a_step() {
    let wave = |chunk: usize| {
        let mut mixer = mixer();
        let voice = play(&mut mixer, 4096, true, None);
        let id = mixer.start_modulator(
            steps((0..9).map(|n| gain(n as f32 / 8.0))),
            // Not a whole number of frames.
            257.7,
            0.001,
        );
        mixer.modulate(id, voice, 0);
        let mut out = Vec::new();
        while out.len() < 1600 {
            out.extend(render(&mut mixer, chunk));
        }
        out.truncate(1600);
        out
    };
    assert_eq!(wave(1600), wave(64));
}

#[test]
fn a_turn_is_added_to_the_bearing_round_the_whole_circle() {
    let mut mixer = mixer();
    // 30 degrees right, then carried to 180 (centred, behind) and to 270 (hard left).
    let voice = play(&mut mixer, 4096, true, Some(0.5));
    let id = mixer.start_modulator(steps([turn(0), turn(150), turn(240)]), 240.0, 0.0);
    mixer.modulate(id, voice, 30);
    let out = render(&mut mixer, 600);
    assert!(out[0][1] > out[0][0] && out[0][0] > 0.0);
    assert!((out[200][0] - out[200][1]).abs() < 1e-4, "{:?}", out[200]);
    assert!(
        out[400][1].abs() < 1e-4 && out[400][0] > 0.49,
        "{:?}",
        out[400]
    );
}

#[test]
fn a_rate_moves_the_playhead_the_same_heard_or_silent() {
    for silent in [false, true] {
        let mut mixer = mixer();
        mixer.set_silent(silent);
        let voice = play(&mut mixer, 48_000, false, None);
        let double = Modulation {
            rate: 2.0,
            ..Modulation::NONE
        };
        let id = mixer.start_modulator(steps([Modulation::NONE, double]), 240.0, 0.0);
        mixer.modulate(id, voice, 0);
        render(&mut mixer, 400);
        assert_eq!(mixer.position(voice), Some(600.0 / 48_000.0), "{silent}");
    }
}

#[test]
fn a_modulator_goes_with_its_last_voice_and_its_handle_dies() {
    let mut mixer = mixer();
    let short = play(&mut mixer, 100, false, None);
    let long = play(&mut mixer, 4096, true, None);
    let id = mixer.start_modulator(steps([gain(0.5)]), 240.0, 0.0);
    mixer.modulate(id, short, 0);
    mixer.modulate(id, long, 0);
    render(&mut mixer, 800);
    assert!(!mixer.is_playing(short) && mixer.has_modulator(id));
    mixer.stop(long);
    render(&mut mixer, 800);
    assert_eq!((mixer.active_modulators(), mixer.active_voices()), (0, 0));
    assert!(!mixer.has_modulator(id));
    // The slot's next tenant does not answer to the old handle.
    let next = mixer.start_modulator(steps([gain(0.25)]), 240.0, 0.0);
    assert!(mixer.has_modulator(next) && !mixer.has_modulator(id));
    assert!(!mixer.replace_modulator(id, steps([gain(1.0)]), 240.0, 0.0));
}

#[test]
fn a_replacement_takes_over_after_its_delay_and_keeps_the_voices() {
    let mut mixer = mixer();
    let voice = play(&mut mixer, 4096, true, None);
    let id = mixer.start_modulator(steps([gain(0.5)]), 240.0, 0.0);
    mixer.modulate(id, voice, 0);
    assert!(mixer.replace_modulator(id, steps([gain(0.25), gain(1.0)]), 240.0, 0.01));
    let out = render(&mut mixer, 800);
    assert_eq!(
        [out[479][0], out[480][0], out[679][0], out[680][0]],
        [0.25, 0.125, 0.125, 0.5]
    );
}

#[test]
fn a_paused_cues_modulator_stands_still_with_its_voices() {
    let mut mixer = mixer();
    let voice = play(&mut mixer, 4096, true, None);
    let id = mixer.start_modulator(steps([gain(1.0), gain(0.5)]), 240.0, 0.0);
    mixer.modulate(id, voice, 0);
    mixer.hold(voice);
    render(&mut mixer, 4800);
    assert_eq!(mixer.modulation(voice), gain(1.0));
    mixer.release_held();
    render(&mut mixer, 200);
    assert_eq!(mixer.modulation(voice), gain(0.5));
}
