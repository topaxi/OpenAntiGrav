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
    queue.post(&mut mixer, line(60), Bus::Speech, ZONE_LINE, TTL);
    let first = queue.playing.clone();
    queue.post(&mut mixer, line(60), Bus::Speech, ZONE_LINE, TTL);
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
    queue.post(&mut mixer, line(200), Bus::Speech, ZONE_LINE, TTL);
    queue.post(&mut mixer, line(10), Bus::Speech, 0, TTL);
    run(&mut queue, &mut mixer, 210);
    assert_eq!(
        playing(&queue, &mixer),
        0,
        "a priority-0 line outlived its 90 ticks"
    );
    assert!(queue.waiting.iter().all(Option::is_none));
}
