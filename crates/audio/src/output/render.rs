//! The thread that renders ahead of the device.
//!
//! # Why this exists
//!
//! Until 2026-08-31 the `cpal` callback rendered the mixer itself, so the only
//! audio queued anywhere was whatever the device chose to ask for in one
//! callback - and on a modern desktop the client does not choose that number.
//! cpal's PipeWire backend turns a buffer-size request into a `node.latency`
//! property, which asks PipeWire for a *ceiling* on latency rather than a
//! floor; measured on this machine, requests of 40 ms, 85 ms and 200 ms all
//! came back as the graph's own 256-frame quantum, 5.3 ms. Meanwhile an HD race
//! on the same machine produced frames of 40 to 80 ms with a callback 25 ms
//! late behind them. A queue that small cannot cover a stall that large, and no
//! amount of asking makes it bigger.
//!
//! So this project holds the audio itself. A dedicated thread renders the mixer
//! into a lock-free ring ahead of time and the callback does nothing but copy
//! out of it. Two things follow, and both are the point:
//!
//! 1. **The tolerance is ours.** How much audio is queued is
//!    [`super::MIN_BUFFER`] and the caller's own target, not the sound
//!    server's quantum, and it is the same number on every host.
//! 2. **The audio thread never takes the mixer lock.** It was doing so with a
//!    bounded spin ([ADR-0031](../../../../docs/architecture/adr/0031-wait-briefly-for-the-mixer-lock.md)),
//!    which was correct and is now unnecessary: the frame loop and this thread
//!    contend for the mixer, and this thread can afford to block where the
//!    callback could not.
//!
//! What it costs is latency, and honestly this time: a cue is heard when the
//! ring drains to it, so the queue depth *is* the delay. That number is now a
//! decision rather than an accident.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::mixer::{CHANNELS, Mixer};
use crate::spectrum::{Analyzer, Spectrum};

/// Output frames rendered per pass under the mixer lock.
///
/// 512, about 10 ms at 48 kHz. Small enough that the frame loop never waits
/// long for the lock - a pass over 32 voices is tens of microseconds - and
/// large enough that the loop below is not woken hundreds of times a second to
/// do nothing.
const CHUNK_FRAMES: usize = 512;

/// How long the thread sleeps when the ring is full.
///
/// Half a chunk, so the ring is topped up well before the device has drained
/// what a chunk holds. **Polling rather than parking**: waking this thread from
/// the callback would put a futex wake on the audio thread, and 200 wake-ups a
/// second of a thread that usually finds nothing to do is the cheaper of the
/// two.
const POLL: Duration = Duration::from_millis(5);

/// How deep the render thread holds the ring, as the callback asks for it.
///
/// The target handed to [`Demand::growing`] is the depth until one callback asks
/// for more than the ring surely holds at it, and from then on it follows the
/// largest such call, for the rest of the stream (`docs/tools/android.md`,
/// "Sound on a phone"). Atomics only: the callback writes, the render thread and
/// the frame loop read.
#[derive(Debug)]
pub(crate) struct Demand {
    /// Samples to hold while every callback is small.
    base: usize,
    /// Samples the ring can be made to hold.
    ceiling: usize,
    /// The most frames one callback has asked for, or the device's burst.
    largest: AtomicUsize,
    /// The device's burst in frames, 0 where it names none.
    #[cfg_attr(target_arch = "wasm32", expect(dead_code, reason = "native only"))]
    burst: AtomicUsize,
    told: AtomicBool,
}

/// How much audio the ring can grow to hold.
#[cfg(not(target_arch = "wasm32"))]
const MOST_AHEAD: Duration = Duration::from_millis(500);

impl Demand {
    /// A depth that never moves, for a consumer of one fixed, small size.
    #[cfg(any(test, target_arch = "wasm32"))]
    pub(crate) fn fixed(target: usize) -> Self {
        Self::new(target, target)
    }

    /// `target` held ahead, growing with the callback up to [`MOST_AHEAD`].
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn growing(sample_rate: u32, target: Duration) -> Self {
        let base = target_samples(sample_rate, target);
        Self::new(base, target_samples(sample_rate, MOST_AHEAD).max(base))
    }

    fn new(base: usize, ceiling: usize) -> Self {
        Self {
            base,
            ceiling,
            largest: AtomicUsize::new(0),
            burst: AtomicUsize::new(0),
            told: AtomicBool::new(false),
        }
    }

    /// A callback asked for `frames`.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn ask(&self, frames: usize) {
        self.largest.fetch_max(frames, Ordering::Relaxed);
    }

    /// The device hands audio over in periods of `frames`, however its calls
    /// split them.
    #[cfg(any(test, target_os = "android"))]
    pub(crate) fn set_burst(&self, frames: usize) {
        self.burst.store(frames, Ordering::Relaxed);
        self.ask(frames);
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn burst(&self) -> usize {
        self.burst.load(Ordering::Relaxed)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn ceiling(&self) -> usize {
        self.ceiling
    }

    /// Samples the ring is built with: a chunk over the most it can be told to
    /// hold, so a write always fits.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn capacity(&self) -> usize {
        self.ceiling + CHUNK_FRAMES * CHANNELS
    }

    /// Samples to hold now: the base, or the largest call and one chunk over
    /// it where that is more. The chunk is because the ring sits between a
    /// chunk under the target and the target.
    pub(crate) fn target(&self) -> usize {
        let largest = self.largest.load(Ordering::Relaxed);
        ((largest + CHUNK_FRAMES) * CHANNELS)
            .max(self.base)
            .min(self.ceiling)
    }

    /// Once, after the target first left its base: the frames that did it, the
    /// samples now held and the base.
    pub(crate) fn newly_raised(&self) -> Option<(usize, usize, usize)> {
        let target = self.target();
        if target <= self.base || self.told.swap(true, Ordering::Relaxed) {
            return None;
        }
        Some((self.largest.load(Ordering::Relaxed), target, self.base))
    }
}

/// The render-ahead thread's work, one pass at a time.
pub(crate) struct Renderer<S> {
    mixer: Arc<Mutex<Mixer>>,
    ring: S,
    demand: Arc<Demand>,
    spectrum: Arc<Spectrum>,
    sample_rate: u32,
    capacity: usize,
    scratch: Vec<f32>,
    // Off the real-time device callback, which is the reason this can afford to
    // allocate and run a per-band transform at all - see `spectrum`'s own
    // module docs.
    analyzer: Analyzer,
    music: Vec<f32>,
}

impl<S: Sink> Renderer<S> {
    pub(crate) fn new(
        mixer: Arc<Mutex<Mixer>>,
        ring: S,
        demand: Arc<Demand>,
        sample_rate: u32,
        spectrum: Arc<Spectrum>,
    ) -> Self {
        let capacity = ring.capacity();
        Self {
            mixer,
            ring,
            demand,
            spectrum,
            sample_rate,
            capacity,
            scratch: vec![0.0f32; CHUNK_FRAMES * CHANNELS],
            analyzer: Analyzer::new(),
            music: vec![0.0f32; CHUNK_FRAMES],
        }
    }

    /// Fills while another whole chunk still fits under the target. A partial
    /// push would leave the ring's occupancy sawing against the chunk size for
    /// no gain.
    ///
    /// `false` if the mixer's lock is poisoned: a panic somewhere else that
    /// this thread cannot fix, so it stops rather than spinning on a lock that
    /// will never be taken.
    pub(crate) fn pass(&mut self) -> bool {
        let target = self.demand.target();
        while self.capacity - self.ring.slots() + self.scratch.len() <= target
            && self.ring.slots() >= self.scratch.len()
        {
            let Ok(mut mixer) = self.mixer.lock() else {
                return false;
            };
            mixer.render(&mut self.scratch);
            self.music.copy_from_slice(mixer.music_tap());
            drop(mixer);
            // Analysed on exactly what was just rendered, before it leaves for
            // the ring: the freshest samples this thread ever sees.
            let bands = self.analyzer.process(&self.music, self.sample_rate);
            self.spectrum.publish(bands);
            self.spectrum.publish_total(self.analyzer.total());
            self.ring.push(&self.scratch);
        }
        true
    }
}

/// The render-ahead thread, stopped and joined when [`Output`] drops.
///
/// [`Output`]: super::Output
#[derive(Debug)]
pub(crate) struct Ahead {
    stop: Arc<AtomicBool>,
    demand: Arc<Demand>,
    /// Natively the thread, joined on drop. In the browser the loop runs on a
    /// Web Worker (`oag_thread::web`), which the page's thread may not wait
    /// for: dropping only raises `stop`, and the worker ends at its next poll.
    #[cfg(not(target_arch = "wasm32"))]
    handle: Option<std::thread::JoinHandle<()>>,
}

/// Where [`Ahead`] puts what it renders: `rtrb`'s producer natively, the
/// browser worklet's [`super::shared_ring::SharedRing`] on the web.
pub(crate) trait Sink: Send + 'static {
    /// Samples the ring holds when full.
    fn capacity(&self) -> usize;
    /// Samples that still fit.
    fn slots(&self) -> usize;
    /// Writes `samples`, which the caller has checked fit.
    fn push(&mut self, samples: &[f32]);
}

impl Sink for rtrb::Producer<f32> {
    fn capacity(&self) -> usize {
        self.buffer().capacity()
    }

    fn slots(&self) -> usize {
        rtrb::Producer::slots(self)
    }

    fn push(&mut self, samples: &[f32]) {
        let (_, rest) = self.push_partial_slice(samples);
        debug_assert!(rest.is_empty(), "room was checked above");
    }
}

#[cfg(any(test, target_arch = "wasm32"))]
impl Sink for Arc<super::shared_ring::SharedRing> {
    fn capacity(&self) -> usize {
        super::shared_ring::SharedRing::capacity(self)
    }

    fn slots(&self) -> usize {
        super::shared_ring::SharedRing::slots(self)
    }

    fn push(&mut self, samples: &[f32]) {
        let pushed = super::shared_ring::SharedRing::push(self, samples);
        debug_assert_eq!(pushed, samples.len(), "room was checked above");
    }
}

impl Ahead {
    /// Starts rendering `mixer` into `ring`, held at what `demand` asks for.
    ///
    /// **The target, not "full".** The ring is at least one chunk larger than
    /// it so that a write always fits, and occupancy is latency: filling to the
    /// brim would put the delay *above* the number the caller asked for rather
    /// than at it. Stopping a chunk short instead keeps it inside
    /// `(target - CHUNK_FRAMES, target]`, so the depth a caller names is a
    /// ceiling on how late a cue is heard and not a floor.
    pub(crate) fn spawn(
        mixer: Arc<Mutex<Mixer>>,
        ring: impl Sink,
        demand: Arc<Demand>,
        sample_rate: u32,
        spectrum: Arc<Spectrum>,
    ) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let held = Arc::clone(&demand);
        let job = move || {
            let mut renderer = Renderer::new(mixer, ring, held, sample_rate, spectrum);
            while !flag.load(Ordering::Relaxed) && renderer.pass() {
                std::thread::sleep(POLL);
            }
        };
        #[cfg(not(target_arch = "wasm32"))]
        {
            let handle = std::thread::Builder::new()
                .name("oag-audio-render".to_string())
                .spawn(job)
                .expect("spawning the audio render thread");
            Self {
                stop,
                demand,
                handle: Some(handle),
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            // A worker that will not start leaves the ring empty: the worklet
            // plays silence and counts nothing, since it never saw a sample.
            if let Err(why) = oag_thread::web::spawn(job) {
                log::error!("audio: no render worker ({why}); running silent");
            }
            Self { stop, demand }
        }
    }

    pub(crate) fn demand(&self) -> &Demand {
        &self.demand
    }
}

impl Drop for Ahead {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(handle) = self.handle.take() {
            // Joined rather than detached: the thread holds an `Arc` to the
            // mixer, and a run that exits while it is mid-render is a render
            // into a buffer whose owner has gone.
            let _ = handle.join();
        }
    }
}

/// Samples to hold ahead of the device, for a target depth in seconds.
///
/// This is the number [`Ahead::spawn`] holds the ring at, and therefore the
/// ceiling on how late a cue is heard.
pub(crate) fn target_samples(sample_rate: u32, target: Duration) -> usize {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a sample count from a caller-supplied duration"
    )]
    let frames = (sample_rate as f32 * target.as_secs_f32()) as usize;
    // At least a chunk, or the loop above can never write anything.
    (frames * CHANNELS).max(CHUNK_FRAMES * CHANNELS)
}

/// Samples the ring is built with, for a given target.
///
/// One chunk over the target, so a write always fits and the target itself is
/// reachable rather than a chunk short of the brim.
#[cfg(any(test, target_arch = "wasm32"))]
pub(crate) fn ring_capacity(sample_rate: u32, target: Duration) -> usize {
    target_samples(sample_rate, target) + CHUNK_FRAMES * CHANNELS
}

#[cfg(all(test, not(target_arch = "wasm32")))]
impl Renderer<rtrb::Producer<f32>> {
    /// Samples in the ring.
    pub(crate) fn held(&self) -> usize {
        self.capacity - self.ring.slots()
    }
}
