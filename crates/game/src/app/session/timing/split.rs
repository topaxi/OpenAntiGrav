//! A split screen's views, each timed by a ring of its own: the scene pass of every view of a
//! frame is summed into the frame's scene cost, so the resolution controller is fed what the
//! whole split cost and moves one scale for every view, under one budget
//! (`docs/rendering/dynamic-resolution.md`, "Split screen").

use log::trace;
use oag_gpu::timing::{PassTimer, Reading};
use oag_render::viewport::MAX_VIEWPORTS;

use super::Drawn;
use crate::app::session::Session;
use crate::app::stage::Stage;

/// Which views of a frame have come back, until all of them have.
#[derive(Debug, Default)]
pub(crate) struct Gather {
    frames: std::collections::BTreeMap<u64, Partial>,
}

#[derive(Debug)]
struct Partial {
    views: usize,
    seconds: Vec<f32>,
}

impl Gather {
    /// `frame` draws `views` views.
    pub(crate) fn expect(&mut self, frame: u64, views: usize) {
        self.frames.insert(
            frame,
            Partial {
                views,
                seconds: Vec::with_capacity(views),
            },
        );
    }

    /// One view of `frame` cost `seconds`. Every view's cost, once all of them are in; **never a
    /// part of the frame**, which would read as a cheap one and step the scale up.
    pub(crate) fn add(&mut self, frame: u64, seconds: f32) -> Option<Vec<f32>> {
        let partial = self.frames.get_mut(&frame)?;
        partial.seconds.push(seconds);
        (partial.seconds.len() == partial.views)
            .then(|| self.frames.remove(&frame).map(|partial| partial.seconds))?
    }

    /// Forgets the frames up to and including `frame`, whose missing views will not come.
    pub(crate) fn forget_to(&mut self, frame: u64) {
        self.frames = self.frames.split_off(&(frame + 1));
    }
}

/// A split frame with every part that was owed: its views' sum, and the chains that ran over
/// all of them.
#[derive(Debug)]
pub(crate) struct SplitFrame {
    pub(crate) scene: Reading,
    pub(crate) blur: [Option<Reading>; 1],
    pub(crate) bloom: [Option<Reading>; 1],
}

/// The parts of split frames that have come back, by frame, until all of them have. The views'
/// sum and each chain's reading arrive in whichever drain follows their own rings, so a frame
/// is held rather than paired within one drain.
#[derive(Debug, Default)]
pub(crate) struct Waiting {
    frames: std::collections::BTreeMap<u64, Parts>,
}

#[derive(Debug, Default)]
struct Parts {
    scene: Option<f32>,
    blur: Option<f32>,
    bloom: Option<f32>,
}

/// A chain that runs once over a split's views.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Chain {
    Blur,
    Bloom,
}

impl Waiting {
    pub(crate) fn scene(&mut self, reading: Reading) {
        self.frames.entry(reading.frame).or_default().scene = Some(reading.seconds);
    }

    pub(crate) fn chain(&mut self, chain: Chain, reading: Reading) {
        let parts = self.frames.entry(reading.frame).or_default();
        match chain {
            Chain::Blur => parts.blur = Some(reading.seconds),
            Chain::Bloom => parts.bloom = Some(reading.seconds),
        }
    }

    /// The frames with everything owed, oldest first, out of the store: the views' sum, the
    /// blur where `blurred` says one was encoded and the bloom where the scene has one.
    pub(crate) fn ready(
        &mut self,
        blurred: impl Fn(u64) -> bool,
        has_bloom: bool,
    ) -> Vec<SplitFrame> {
        let done: Vec<u64> = self
            .frames
            .iter()
            .filter(|(frame, parts)| {
                parts.scene.is_some()
                    && (parts.blur.is_some() || !blurred(**frame))
                    && (parts.bloom.is_some() || !has_bloom)
            })
            .map(|(&frame, _)| frame)
            .collect();
        done.into_iter()
            .filter_map(|frame| {
                let parts = self.frames.remove(&frame)?;
                let reading = |seconds| Reading { frame, seconds };
                Some(SplitFrame {
                    scene: reading(parts.scene?),
                    blur: [parts.blur.map(reading)],
                    bloom: [parts.bloom.map(reading)],
                })
            })
            .collect()
    }

    /// Forgets the frames up to and including `frame`.
    pub(crate) fn forget_to(&mut self, frame: u64) {
        self.frames = self.frames.split_off(&(frame + 1));
    }
}

/// One eye's view rings: the left eye's in 2D.
#[derive(Debug, Default)]
pub(crate) struct ViewRings {
    /// One ring a view, built on the first split frame.
    rings: Vec<Option<PassTimer>>,
    gather: Gather,
    /// The left eye's split frames waiting for their chains.
    pub(crate) waiting: Waiting,
    /// Which frames drew a split, per frame: the split's temporal upscaler chains carry no
    /// timestamps, so no upscale reading is owed for one.
    split: Drawn<bool>,
}

impl ViewRings {
    /// Takes a slot on the first `views` rings for `frame`, or on none when any ring is full.
    pub(crate) fn claim(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frame: u64,
        views: usize,
    ) {
        self.split.mark(frame, true);
        if self.rings.is_empty() {
            self.rings = (0..MAX_VIEWPORTS)
                .map(|_| PassTimer::new(device, queue))
                .collect();
        }
        let views = views.min(self.rings.len());
        // Every ring is begun, so a full one is seen whichever it is.
        let claimed = self.rings[..views]
            .iter_mut()
            .filter_map(|ring| {
                let ring = ring.as_mut()?;
                ring.begin(frame);
                ring.writes()?;
                Some(())
            })
            .count()
            == views;
        if claimed {
            self.gather.expect(frame, views);
        } else {
            self.abandon_unresolved();
        }
    }

    /// Whether `frame` drew a split.
    pub(crate) fn is_split(&self, frame: u64) -> bool {
        self.split.get(frame) == Some(true)
    }

    /// The rings a split's draw takes, a view each: a ring with no claim hands its view none.
    pub(crate) fn timers(&mut self) -> &mut [Option<PassTimer>] {
        &mut self.rings
    }

    /// Gives back every claim the draw did not resolve (a race with no scene).
    pub(crate) fn abandon_unresolved(&mut self) {
        for ring in self.rings.iter_mut().flatten() {
            ring.abandon();
        }
    }

    /// The frames whose every view has come back, oldest first, each as its scene reading: the
    /// views' summed seconds. `eye` names them in the trace line a test reads.
    pub(crate) fn drain(
        &mut self,
        device: &wgpu::Device,
        stall_frame: u64,
        eye: &str,
    ) -> Vec<Reading> {
        let mut whole = Vec::new();
        let mut readings = [None; PassTimer::SLOTS];
        for ring in self.rings.iter_mut().flatten() {
            ring.drain(device, &mut readings);
            for reading in readings.iter().flatten() {
                if reading.frame <= stall_frame || reading.seconds <= 0.0 {
                    continue;
                }
                if let Some(views) = self.gather.add(reading.frame, reading.seconds) {
                    let listed: Vec<String> =
                        views.iter().map(|s| format!("{:.3}", s * 1000.0)).collect();
                    trace!(
                        "dynamic resolution, split: frame {} {eye} views {} ms",
                        reading.frame,
                        listed.join(" ")
                    );
                    whole.push(Reading {
                        frame: reading.frame,
                        seconds: views.iter().sum(),
                    });
                }
            }
        }
        whole.sort_by_key(|reading| reading.frame);
        whole
    }

    pub(crate) fn forget_to(&mut self, frame: u64) {
        self.gather.forget_to(frame);
        self.waiting.forget_to(frame);
    }
}

impl Session {
    /// How many views the race on screen draws through the split path this frame, or `None`
    /// for one camera: a split of one window (2D or each eye of a 3D one). A window of
    /// several seats among several windows is not timed, and 3D has one window.
    pub(crate) fn split_drawn(&self, stereo: bool) -> Option<usize> {
        let race = match self.stack.top() {
            Stage::Race(stage) => &stage.race,
            _ => &self.stack.paused_race()?.race,
        };
        let split = if race.windowed() && !stereo {
            race.windows().len() == 1 && race.window_drawn(0).len() > 1
        } else {
            race.view_state().viewport_count() > 1
        };
        split.then(|| race.views_drawn())
    }
}

impl Session {
    /// The left eye's split frames that now have everything owed, out of this drain's readings
    /// and the ones before it.
    pub(crate) fn split_frames(
        &mut self,
        views: Vec<Reading>,
        blur: &[Option<Reading>],
        bloom: &[Option<Reading>],
        has_bloom: bool,
    ) -> Vec<SplitFrame> {
        let left = &mut self.eye_timing.views[0];
        for reading in views {
            left.waiting.scene(reading);
        }
        for (chain, readings) in [(Chain::Blur, blur), (Chain::Bloom, bloom)] {
            for &reading in readings.iter().flatten() {
                if reading.frame > self.stall_frame
                    && reading.seconds > 0.0
                    && left.is_split(reading.frame)
                {
                    left.waiting.chain(chain, reading);
                }
            }
        }
        let drawn = self.blur_drawn;
        left.waiting.ready(|frame| drawn.drawn(frame), has_bloom)
    }
}

#[cfg(test)]
mod tests;
