use std::collections::BTreeMap;

use oag_present::{drs, perf};

use super::*;
use crate::app::session::timing::{Part, Seen, complete_frames};

const LEFT: drs::Cost = drs::Cost {
    scalable: 0.004,
    fixed: 0.001,
    blur: 0.0,
    passes: 0.0,
};

fn eyes() -> EyeTiming {
    EyeTiming::new(Rings {
        pass: None,
        blur: None,
        hd_bloom: None,
        upscale: None,
        upscale_presented: None,
        seen: BTreeMap::new(),
        blur_drawn: Drawn::default(),
    })
}

/// A stereo frame with its right eye's scene pass and both FSR 3 halves read back.
fn right_reading(eyes: &mut EyeTiming, frame: u64, scene: f32) {
    eyes.rings.blur_drawn.mark(frame, false);
    eyes.rings.seen.insert(
        frame,
        Seen {
            scene: Some(scene),
            upscale: Some(0.001),
            upscale_presented: Some(0.0005),
            ..Seen::default()
        },
    );
}

fn feed(ahead: &mut BTreeMap<u64, drs::Cost>, eyes: &EyeTiming) -> Vec<(u64, drs::Cost)> {
    complete_frames(ahead, |frame| eyes.second_eye(frame, false, true))
}

#[test]
fn a_stereo_frame_is_fed_the_sum_of_both_eyes_and_not_before_the_second() {
    let mut eyes = eyes();
    eyes.claim(10);
    let mut ahead = BTreeMap::from([(10, LEFT)]);
    assert!(feed(&mut ahead, &eyes).is_empty(), "one eye alone is half");
    right_reading(&mut eyes, 10, 0.003);
    let [(frame, total)] = feed(&mut ahead, &eyes)[..] else {
        panic!("one frame");
    };
    assert_eq!(frame, 10);
    assert!((total.scalable - 0.008).abs() < 1e-6, "{total:?}");
    assert!((total.fixed - 0.0015).abs() < 1e-6, "{total:?}");
}

#[test]
fn the_readings_of_two_different_frames_are_never_summed() {
    let mut eyes = eyes();
    eyes.claim(10);
    eyes.claim(11);
    right_reading(&mut eyes, 11, 0.003);
    // Frame 10's right eye never comes back: its left eye is not completed by frame 11's.
    let mut ahead = BTreeMap::from([(10, LEFT)]);
    assert!(feed(&mut ahead, &eyes).is_empty());
    ahead.insert(11, LEFT);
    ahead.insert(20, LEFT);
    eyes.claim(20);
    let fed = feed(&mut ahead, &eyes);
    assert_eq!(
        fed.iter().map(|(frame, _)| *frame).collect::<Vec<_>>(),
        [11],
        "frame 10 is given up on, 11 has its own two eyes, 20 still waits"
    );
}

#[test]
fn a_mono_frame_needs_no_second_eye() {
    let eyes = eyes();
    let mut ahead = BTreeMap::from([(3, LEFT)]);
    let fed = feed(&mut ahead, &eyes);
    assert_eq!(fed, [(3, LEFT)]);
}

/// A millisecond count of a row, as seconds.
fn ms(value: f32) -> Option<f32> {
    Some(value / 1000.0)
}

#[test]
fn the_overlays_rows_hold_both_eyes() {
    let mut eyes = eyes();
    let left = perf::GpuCost {
        scene: ms(4.0),
        blur: ms(2.0),
        bloom: ms(1.0),
        upscale: ms(1.0),
        upscale_presented: ms(0.5),
        ..perf::GpuCost::default()
    };
    for frame in 1..=4 {
        for (part, seconds) in [
            (Part::Scene, 0.003),
            (Part::Blur, 0.0025),
            (Part::Bloom, 0.0015),
            (Part::Upscale, 0.0012),
            (Part::UpscalePresented, 0.0004),
        ] {
            eyes.shown.record(part, frame, seconds);
        }
    }
    let both = eyes.both(left);
    for (row, total, expected) in [
        ("scene", both.scene, 0.007),
        ("blur", both.blur, 0.0045),
        ("bloom", both.bloom, 0.0025),
        ("upscale", both.upscale, 0.0022),
        ("upscale presented", both.upscale_presented, 0.0009),
    ] {
        let total = total.expect("a reading");
        assert!((total - expected).abs() < 1e-6, "{row}: {total}");
    }
    // A mono race frame leaves the left eye's numbers as they were, and late right-eye
    // readings of the frames before it are refused.
    eyes.idle(5);
    eyes.shown.record(Part::Scene, 4, 0.003);
    assert_eq!(eyes.both(left), left);
}
