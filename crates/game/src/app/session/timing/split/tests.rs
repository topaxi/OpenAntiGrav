use super::{Chain, Gather, Waiting};
use oag_gpu::timing::Reading;
use oag_present::drs;

/// A frame's seconds as the controller sees them, once every view is in.
fn whole(gather: &mut Gather, frame: u64, views: &[f32]) -> Option<f32> {
    gather.expect(frame, views.len());
    views
        .iter()
        .filter_map(|&seconds| gather.add(frame, seconds))
        .map(|all| all.iter().sum())
        .next()
}

#[test]
fn a_frame_is_reported_only_once_every_view_is_in() {
    let mut gather = Gather::default();
    gather.expect(7, 3);
    assert_eq!(gather.add(7, 0.001), None);
    assert_eq!(gather.add(8, 0.5), None, "a frame that was not expected");
    assert_eq!(gather.add(7, 0.002), None);
    assert_eq!(gather.add(7, 0.003), Some(vec![0.001, 0.002, 0.003]));
    assert_eq!(gather.add(7, 0.004), None, "reported once");
}

#[test]
fn a_frame_missing_a_view_is_forgotten_and_never_reported() {
    let mut gather = Gather::default();
    gather.expect(3, 2);
    gather.add(3, 0.001);
    gather.forget_to(3);
    assert_eq!(gather.add(3, 0.001), None);
}

/// Two views at 10 ms each miss a 60 Hz budget that either alone would meet, so the controller
/// must be fed their sum: it drops the extent, and returns it once the views get cheap. Two
/// at 2 ms never leave the ceiling. Times are injected, no clock.
#[test]
fn two_views_share_one_budget() {
    let limits = drs::Limits::new(
        (1440, 816),
        (720, 408),
        drs::Target::OFFERED
            .into_iter()
            .find(|target| target.hz() == Some(60))
            .expect("60 Hz is offered"),
    );
    for (each, drops) in [(0.010, true), (0.002, false)] {
        let mut gather = Gather::default();
        let mut controller = drs::Controller::new();
        let mut run = |frames: std::ops::Range<u64>, each: f32| {
            for frame in frames {
                let seconds = whole(&mut gather, frame, &[each, each]).expect("both views");
                let cost = drs::Cost {
                    scalable: seconds,
                    fixed: 0.0,
                    blur: 0.0,
                    passes: 0.0,
                };
                controller.record(cost, Some(1.0 / 60.0), limits);
            }
            controller.extent(limits)
        };
        let extent = run(0..600, each);
        assert_eq!(extent != (1440, 816), drops, "{each}: {extent:?}");
        assert_eq!(
            run(600..3600, 0.001),
            (1440, 816),
            "{each}: does not return"
        );
    }
}

/// The views' sum and HD's bloom come back in different drains: the frame waits for both, and
/// the blur it did not encode is not waited for.
#[test]
fn a_split_frame_waits_for_the_chain_read_a_drain_later() {
    let mut waiting = Waiting::default();
    let reading = |seconds| Reading { frame: 5, seconds };
    waiting.scene(reading(0.002));
    assert!(waiting.ready(|_| false, true).is_empty(), "no bloom yet");
    waiting.chain(Chain::Bloom, reading(0.001));
    let frames = waiting.ready(|_| false, true);
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].scene.seconds, 0.002);
    assert_eq!(frames[0].bloom[0].map(|r| r.seconds), Some(0.001));
    assert!(frames[0].blur[0].is_none());
    assert!(waiting.ready(|_| false, true).is_empty(), "handed out once");
    waiting.scene(reading(0.002));
    waiting.forget_to(5);
    assert!(waiting.ready(|_| false, false).is_empty());
}
