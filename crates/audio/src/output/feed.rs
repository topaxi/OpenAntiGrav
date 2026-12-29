//! The audio callback's own work: copy the next buffer out of the ring, cover a
//! gap if the ring ran short, and judge whether the call itself came late.
//!
//! Kept apart from [`super::device`] so it runs without a device. No lock, no
//! log and, up to [`Demand::ceiling`], no allocation.

use std::sync::Arc;
use std::time::{Duration, Instant};

use super::Health;
use super::render::Demand;
use crate::mixer::CHANNELS;

/// Frames a starved buffer ramps over, either side of the gap.
///
/// About 1.5 ms at 44.1 kHz. A buffer the ring could not fill used to be
/// zeroed outright, which puts a step discontinuity into the signal wherever
/// the waveform happened to be - and a step is a click, which is far more
/// audible than the millisecond of missing music around it.
pub(super) const DECLICK_FRAMES: usize = 64;

/// The callback's half of the ring.
pub(super) struct Feed {
    ring: rtrb::Consumer<f32>,
    demand: Arc<Demand>,
    health: Arc<Health>,
    scratch: Vec<f32>,
    declick: Declick,
}

impl Feed {
    pub(super) fn new(ring: rtrb::Consumer<f32>, demand: Arc<Demand>, health: Arc<Health>) -> Self {
        // Sized for the largest buffer the ring can ever serve; only a buffer
        // past that grows it, once.
        let scratch = Vec::with_capacity(demand.ceiling());
        Self {
            ring,
            demand,
            health,
            scratch,
            declick: Declick::default(),
        }
    }

    /// The next `frames` of stereo, and how many of them hold audio from the
    /// ring rather than the silence that covers a shortfall.
    pub(super) fn pull(&mut self, frames: usize) -> (&[f32], usize) {
        self.demand.ask(frames);
        let tail = self.declick.tail;
        let recovering = self.declick.recovering;
        self.health.buffer(frames);

        self.scratch.clear();
        self.scratch.resize(frames * CHANNELS, 0.0);
        let short = {
            let (_, unfilled) = self.ring.pop_partial_slice(&mut self.scratch);
            unfilled.len()
        };
        let filled = self.scratch.len() - short;

        if short == 0 {
            if recovering {
                ramp_up(&mut self.scratch);
                self.declick.recovering = false;
            }
            self.declick.tail = last_frame(&self.scratch);
        } else {
            // The ring ran dry: the render thread was starved for longer than
            // the queue was deep, or the device asked for more than it holds.
            // Ramp what did arrive down rather than stopping on it, and leave
            // the rest silent.
            self.health.dropped();
            self.scratch[filled..].fill(0.0);
            if filled >= CHANNELS {
                fade_out(&mut self.scratch[..filled]);
            } else if !recovering {
                // Nothing arrived at all, so there is no signal to ramp -
                // decay from where the previous buffer ended instead, which is
                // the step that would otherwise be uncovered.
                ramp_from(&mut self.scratch, tail);
            }
            self.declick.tail = [0.0; CHANNELS];
            self.declick.recovering = true;
        }

        if !recovering || short == 0 {
            self.health.scan(&self.scratch, tail);
        }
        (&self.scratch, filled / CHANNELS)
    }
}

/// When the previous callback came and how much it took, so the next one can
/// say whether more wall-clock time passed than the device had audio for. This
/// is the measurement that separates "something in this process was late" from
/// "the samples this process produced have a step in them", and the two sound
/// identical from a chair.
#[derive(Debug, Default)]
pub(super) struct Pace {
    previous: Option<(Instant, usize)>,
}

impl Pace {
    /// A callback of `frames` arrived at `now`. Returns the microseconds over,
    /// if it came late.
    ///
    /// The time allowed is one and a half times the playing time of the
    /// **previous** buffer, and where the device names a `burst` (0 where it
    /// does not) never less than two of those: a device may hand one period
    /// over in pieces of any size, on a mixer that ticks at another period
    /// (`docs/tools/android.md`, "Sound on a phone"). Half a period of slack,
    /// not a whole one: at `owed * 2` a callback a full period late, one
    /// PipeWire xrun and exactly the fault that sounds like a skip, counts as
    /// nothing. Half a period is still clear of ordinary jitter.
    pub(super) fn tick(
        &mut self,
        now: Instant,
        frames: usize,
        burst: usize,
        sample_rate: u32,
    ) -> Option<u64> {
        let (at, before) = self.previous.replace((now, frames))?;
        let playing =
            |frames: usize| Duration::from_secs_f64(frames as f64 / f64::from(sample_rate.max(1)));
        let owed = playing(before.max(burst));
        let allowed = (playing(before) * 3 / 2).max(playing(burst) * 2);
        let elapsed = now.saturating_duration_since(at);
        (elapsed > allowed).then(|| (elapsed - owed).as_micros() as u64)
    }
}

/// What the callback remembers from one buffer to the next, so that a starved
/// one is a gap rather than a click. See [`DECLICK_FRAMES`].
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Declick {
    /// The last stereo frame actually emitted, which a gap ramps down from.
    tail: [f32; CHANNELS],
    /// Whether the previous buffer ran short, so this one ramps back in.
    recovering: bool,
}

/// The last stereo frame in a buffer, or silence if there is none.
pub(super) fn last_frame(stereo: &[f32]) -> [f32; CHANNELS] {
    let frames = stereo.len() / CHANNELS;
    if frames == 0 {
        return [0.0; CHANNELS];
    }
    let at = (frames - 1) * CHANNELS;
    [stereo[at], stereo[at + 1]]
}

/// Ramps the end of a short buffer down to zero, so the gap after it does not
/// start with a step.
pub(super) fn fade_out(stereo: &mut [f32]) {
    let frames = stereo.len() / CHANNELS;
    if frames == 0 {
        return;
    }
    let ramp = frames.min(DECLICK_FRAMES);
    for step in 0..ramp {
        let gain = 1.0 - (step + 1) as f32 / ramp as f32;
        let at = (frames - ramp + step) * CHANNELS;
        stereo[at] *= gain;
        stereo[at + 1] *= gain;
    }
}

/// Decays a silent buffer from `tail`, for the gap that begins with a buffer
/// the ring could not fill at all.
pub(super) fn ramp_from(stereo: &mut [f32], tail: [f32; CHANNELS]) {
    let frames = stereo.len() / CHANNELS;
    let ramp = frames.min(DECLICK_FRAMES);
    for frame in 0..ramp {
        let gain = 1.0 - (frame + 1) as f32 / ramp as f32;
        let at = frame * CHANNELS;
        stereo[at] = tail[0] * gain;
        stereo[at + 1] = tail[1] * gain;
    }
}

/// Ramps a buffer up from silence, the other edge of the same gap.
pub(super) fn ramp_up(stereo: &mut [f32]) {
    let frames = stereo.len() / CHANNELS;
    let ramp = frames.min(DECLICK_FRAMES);
    for frame in 0..ramp {
        let gain = (frame + 1) as f32 / ramp as f32;
        let at = frame * CHANNELS;
        stereo[at] *= gain;
        stereo[at + 1] *= gain;
    }
}
