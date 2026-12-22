use std::sync::Arc;

use oag_audio::{Mixer, Sound};

use super::*;

const RATE: u32 = 48_000;
const TTL: [u16; 2] = [90, 300];

/// A line of `ticks` ticks of sound.
fn line(ticks: u32) -> Vec<CueVoice> {
    let samples = vec![1000; (RATE / 60 * ticks) as usize];
    let sound = Arc::new(Sound::new(samples, 1, RATE).expect("a sound"));
    vec![CueVoice::plain(sound, false)]
}

/// Renders `ticks` ticks, ticking the queue before each as the race does.
fn run(queue: &mut Queue, mixer: &mut Mixer, ticks: u32) {
    let mut out = vec![0.0; (RATE / 60 * 2) as usize];
    for _ in 0..ticks {
        queue.tick(mixer);
        mixer.render(&mut out);
    }
}

fn playing(queue: &Queue, mixer: &Mixer) -> usize {
    queue
        .playing
        .iter()
        .filter(|&&id| mixer.is_playing(id))
        .count()
}

#[test]
fn a_zone_line_waits_for_the_playing_one() {
    let (mut queue, mut mixer) = (Queue::default(), Mixer::new(RATE));
    queue.post(&mut mixer, line(60), Bus::Speech, WAITS, TTL);
    let first = queue.playing.clone();
    queue.post(&mut mixer, line(60), Bus::Speech, WAITS, TTL);
    assert_eq!(
        queue.playing, first,
        "the second line started over the first"
    );
    run(&mut queue, &mut mixer, 70);
    assert_ne!(queue.playing, first, "the waiting line never started");
    assert_eq!(playing(&queue, &mixer), 1);
}

#[test]
fn a_countdown_line_cuts_the_playing_one() {
    let (mut queue, mut mixer) = (Queue::default(), Mixer::new(RATE));
    queue.post(&mut mixer, line(120), Bus::Speech, CUT, TTL);
    let ready = queue.playing.clone();
    run(&mut queue, &mut mixer, 10);
    queue.post(&mut mixer, line(30), Bus::Speech, CUT, TTL);
    run(&mut queue, &mut mixer, 1);
    assert!(
        ready.iter().all(|&id| !mixer.is_playing(id)),
        "go did not stop ready"
    );
    assert_eq!(playing(&queue, &mixer), 1);
}

#[test]
fn a_line_that_outlives_its_wait_is_dropped() {
    let (mut queue, mut mixer) = (Queue::default(), Mixer::new(RATE));
    queue.post(&mut mixer, line(200), Bus::Speech, WAITS, TTL);
    queue.post(&mut mixer, line(10), Bus::Speech, 0, TTL);
    run(&mut queue, &mut mixer, 210);
    assert_eq!(
        playing(&queue, &mixer),
        0,
        "a priority-0 line outlived its 90 ticks"
    );
    assert!(queue.waiting.iter().all(Option::is_none));
}

/// A race's `go`, posted through the frame, cuts the `ready` that is playing;
/// without a queue on the banks both sound.
#[test]
fn the_race_frame_posts_the_countdown_through_the_queue() {
    use std::sync::Arc;

    use crate::sfx::gearbox::tests::pause::frame;
    use crate::sfx::{Banks, Cue, Loaded};
    use crate::tests::psp_boot_fixture;
    use oag_gameplay::cue::CueEvent;

    let sounding = |queue: Option<[u16; 2]>| {
        let long = Arc::new(Sound::new(vec![1000; 44_100 * 3], 1, 44_100).expect("a sound"));
        let cue = |cue| {
            let loaded = Loaded {
                waveforms: vec![(Arc::clone(&long), false)],
                limits: Default::default(),
            };
            (cue, loaded)
        };
        let banks = Banks {
            sounds: [cue(Cue::Ready), cue(Cue::Go)].into_iter().collect(),
            speech_queue: queue,
            ..Default::default()
        };
        let (mut audio, ..) = psp_boot_fixture();
        for posted in [Cue::Ready, Cue::Go] {
            let mut frame = frame(&banks, 0.0, 0.0);
            frame.cues = vec![CueEvent::new(posted, 0)];
            audio.race_tick(frame);
            audio.tick();
        }
        audio.output().with_mixer(|mixer| mixer.active_voices())
    };
    let cut = sounding(Some(TTL));
    assert_eq!(sounding(None), cut + 1, "ready was not stopped by go");
}

/// The pickup, verdict and race lines wait their turn: posted through the frame, the second
/// does not start over the first. Without a queue on the banks both sound.
#[test]
fn the_race_frame_holds_an_announcer_line_behind_the_playing_one() {
    use std::sync::Arc;

    use crate::sfx::gearbox::tests::pause::frame;
    use crate::sfx::{Banks, Cue, Loaded};
    use crate::tests::psp_boot_fixture;
    use oag_gameplay::cue::{CueEvent, PickupVoice, RaceVoice};

    let lines = [
        Cue::PickupVoice(PickupVoice::Turbo),
        Cue::RaceVoice(RaceVoice::FinalLap),
        Cue::PassVoice,
    ];
    let sounding = |queue: Option<[u16; 2]>| {
        let long = Arc::new(Sound::new(vec![1000; 44_100 * 3], 1, 44_100).expect("a sound"));
        let banks = Banks {
            sounds: lines
                .map(|cue| {
                    let loaded = Loaded {
                        waveforms: vec![(Arc::clone(&long), false)],
                        limits: Default::default(),
                    };
                    (cue, loaded)
                })
                .into_iter()
                .collect(),
            speech_queue: queue,
            ..Default::default()
        };
        let (mut audio, ..) = psp_boot_fixture();
        for posted in lines {
            let mut frame = frame(&banks, 0.0, 0.0);
            frame.cues = vec![CueEvent::new(posted, 0)];
            audio.race_tick(frame);
            audio.tick();
        }
        audio.output().with_mixer(|mixer| mixer.active_voices())
    };
    let queued = sounding(Some(TTL));
    assert_eq!(sounding(None), queued + 2, "a line started over another");
}

/// `Hud_UpdateMessages` posts the perfect-lap line at 0 and the record line at 1.
#[test]
fn the_lap_lines_are_posted_at_the_originals_priorities() {
    use crate::sfx::Cue;

    assert_eq!(priority_of(Cue::PerfectLap), Some(0));
    assert_eq!(priority_of(Cue::NewLapRecord), Some(1));
}
