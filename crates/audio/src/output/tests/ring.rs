//! The callback's body against the render thread's pass, with no device and no
//! thread: each call lets the renderer finish first, which is the best it could
//! ever do, so a shortfall here is the ring's size and nothing else.

use std::time::Instant;

use super::*;
use crate::output::render::{Demand, Renderer};

const RATE: u32 = 48_000;

fn playing() -> Mixer {
    let samples = (0..65_536_i32)
        .map(|i| ((i.wrapping_mul(i).wrapping_mul(31)) % 20_011) as i16)
        .collect();
    let sound = Arc::new(Sound::new(samples, 2, RATE).expect("sound"));
    let mut mixer = Mixer::new(RATE);
    mixer
        .play(Play::looping(sound, Bus::Music))
        .expect("a voice");
    mixer
}

struct Rig {
    renderer: Renderer<rtrb::Producer<f32>>,
    feed: Feed,
    demand: Arc<Demand>,
}

impl Rig {
    fn new() -> Self {
        Self::with(Arc::new(Demand::growing(RATE, MIN_BUFFER)))
    }

    fn with(demand: Arc<Demand>) -> Self {
        let (producer, consumer) = rtrb::RingBuffer::new(demand.capacity());
        let renderer = Renderer::new(
            Arc::new(Mutex::new(playing())),
            producer,
            Arc::clone(&demand),
            RATE,
            Arc::new(Spectrum::new()),
        );
        let feed = Feed::new(consumer, Arc::clone(&demand), Arc::new(Health::default()));
        Self {
            renderer,
            feed,
            demand,
        }
    }

    /// One callback of `frames`: what of it came from the ring.
    fn call(&mut self, frames: usize) -> &[f32] {
        assert!(self.renderer.pass());
        let (stereo, content) = self.feed.pull(frames);
        &stereo[..content * CHANNELS]
    }
}

#[test]
fn a_callback_of_any_size_is_filled_in_full_after_the_first() {
    const CALLS: usize = 50;
    let shares: Vec<(usize, usize)> = [5, 20, 60, 80, 120, 200]
        .into_iter()
        .map(|ms| {
            let frames = RATE as usize * ms / 1000;
            let mut rig = Rig::new();
            rig.call(frames);
            let played: usize = (0..CALLS).map(|_| rig.call(frames).len() / CHANNELS).sum();
            (ms, played * 100 / (CALLS * frames))
        })
        .collect();
    assert!(
        shares.iter().all(|&(_, share)| share == 100),
        "(callback ms, % of the frames asked for that held audio): {shares:?}"
    );
}

/// Today's depth is [`Demand::fixed`] at the base: a small device must see the
/// same ring, frame for frame, on every call.
#[test]
fn small_callbacks_are_held_exactly_as_deep_as_before() {
    let base = render::target_samples(RATE, MIN_BUFFER);
    for frames in [240, 960, 1_282, 2_368] {
        let mut before = Rig::with(Arc::new(Demand::fixed(base)));
        let mut after = Rig::new();
        after.demand.set_burst(frames);
        for call in 0..16 {
            before.call(frames);
            after.call(frames);
            assert_eq!(
                after.renderer.held(),
                before.renderer.held(),
                "call {call} of {frames} frames"
            );
        }
        assert_eq!(after.demand.newly_raised(), None);
    }
}

#[test]
fn a_rise_in_the_middle_of_play_skips_and_repeats_nothing() {
    let mut rig = Rig::new();
    let mut heard = Vec::new();
    let mut seams = Vec::new();
    for frames in [480; 10].into_iter().chain([5_760; 10]) {
        let content = rig.call(frames);
        let short = content.len() < frames * CHANNELS;
        heard.extend_from_slice(content);
        if short {
            seams.push(heard.len() / CHANNELS);
        }
    }
    assert!(seams.len() <= 1, "only the first large call may run short");

    let mut reference = vec![0.0f32; heard.len().next_multiple_of(512 * CHANNELS)];
    let mut mixer = playing();
    for chunk in reference.chunks_mut(512 * CHANNELS) {
        mixer.render(chunk);
    }
    for (frame, (got, want)) in heard
        .as_chunks::<CHANNELS>()
        .0
        .iter()
        .zip(reference.as_chunks::<CHANNELS>().0)
        .enumerate()
    {
        // The declick ramps either side of a gap change the level, not the
        // position.
        if seams.iter().any(|&at| frame.abs_diff(at) <= DECLICK_FRAMES) {
            continue;
        }
        assert_eq!(got, want, "frame {frame}");
    }
}

#[test]
fn the_rise_is_reported_once() {
    let demand = Demand::growing(RATE, MIN_BUFFER);
    assert_eq!(demand.newly_raised(), None);
    demand.ask(5_760);
    let (frames, held, base) = demand.newly_raised().expect("raised");
    assert_eq!(frames, 5_760);
    assert_eq!(base, render::target_samples(RATE, MIN_BUFFER));
    assert_eq!(held, (5_760 + 512) * CHANNELS);
    assert_eq!(demand.newly_raised(), None);
}

#[test]
fn a_callback_past_the_most_the_ring_holds_is_capped() {
    let demand = Demand::growing(RATE, MIN_BUFFER);
    demand.ask(RATE as usize);
    assert_eq!(demand.target(), RATE as usize / 2 * CHANNELS);
    assert!(demand.capacity() > demand.target());
}

/// The same loop on its own thread reads the demand on every pass.
#[test]
fn the_render_thread_follows_a_rise() {
    let demand = Arc::new(Demand::growing(RATE, MIN_BUFFER));
    let (producer, consumer) = rtrb::RingBuffer::new(demand.capacity());
    let ahead = render::Ahead::spawn(
        Arc::new(Mutex::new(playing())),
        producer,
        Arc::clone(&demand),
        RATE,
        Arc::new(Spectrum::new()),
    );
    demand.ask(9_600);
    let deadline = Instant::now() + Duration::from_secs(5);
    while consumer.slots() < 9_600 * CHANNELS && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(consumer.slots() >= 9_600 * CHANNELS, "{}", consumer.slots());
    drop(ahead);
}

/// Calls and gaps (ms) as a Galaxy S21 delivered them in a healthy race: one
/// 1282-frame period handed over in pieces.
const S21: [(usize, f64); 12] = [
    (196, 35.1),
    (308, 0.4),
    (974, 0.1),
    (442, 10.2),
    (840, 28.9),
    (1_080, 4.4),
    (202, 35.1),
    (558, 1.1),
    (724, 0.1),
    (436, 10.1),
    (846, 29.7),
    (1_074, 4.6),
];

fn late_calls(burst: usize, calls: impl IntoIterator<Item = (usize, f64)>) -> usize {
    let mut pace = Pace::default();
    let mut at = Instant::now();
    calls
        .into_iter()
        .filter(|&(frames, gap_ms)| {
            at += Duration::from_secs_f64(gap_ms / 1000.0);
            pace.tick(at, frames, burst, RATE).is_some()
        })
        .count()
}

#[test]
fn a_period_split_into_pieces_is_not_late_and_a_stall_is() {
    assert_eq!(late_calls(1_282, [(1_282, 0.0)].into_iter().chain(S21)), 0);
    // Two 20 ms ticks of the device's mixer between two pieces.
    let beat = S21.into_iter().chain([(442, 42.0)]);
    assert_eq!(late_calls(1_282, beat), 0);
    let stalled = S21.into_iter().chain([(1_282, 90.0)]);
    assert_eq!(late_calls(1_282, stalled), 1);
}

#[test]
fn lateness_is_judged_by_the_buffer_before() {
    // A small call after a whole period's gap was fed by the period before it.
    assert_eq!(late_calls(0, [(1_282, 0.0), (72, 26.7)]), 0);
    // And a whole period after a small one was not.
    assert_eq!(late_calls(0, [(72, 0.0), (1_282, 26.7)]), 1);
}

#[test]
fn an_underrun_is_counted_and_nothing_else_is() {
    let health = Health::default();
    stream_error(&health, &cpal::Error::new(cpal::ErrorKind::Xrun));
    stream_error(
        &health,
        &cpal::Error::new(cpal::ErrorKind::DeviceNotAvailable),
    );
    assert_eq!(health.underruns(), 1);
}
