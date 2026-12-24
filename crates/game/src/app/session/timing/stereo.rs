//! The second eye's half of a 3D frame's cost: a set of [`Rings`] of its own, paired with the
//! left eye's (the session's timers) by frame index, so the resolution controller is fed what both
//! eyes of one frame cost and moves one scale for both
//! (`docs/rendering/dynamic-resolution.md`, "Stereo 3D").

use oag_present::{drs, perf};

use super::split::ViewRings;
use super::{Drawn, Kept, Part, Rings};

/// The right eye's readings for the overlay, each chain's own mean beside the left eye's.
#[derive(Debug, Default)]
struct RightCost {
    scene: perf::ChainCost,
    blur: perf::ChainCost,
    bloom: perf::ChainCost,
    upscale: perf::ChainCost,
    upscale_presented: perf::ChainCost,
}

impl RightCost {
    fn record(&mut self, part: Part, frame: u64, seconds: f32) {
        let cost = match part {
            Part::Scene => &mut self.scene,
            Part::Blur => &mut self.blur,
            Part::Bloom => &mut self.bloom,
            Part::Upscale => &mut self.upscale,
            Part::UpscalePresented => &mut self.upscale_presented,
        };
        cost.record(frame, seconds);
    }

    fn idle(&mut self, frame: u64) {
        for cost in [
            &mut self.scene,
            &mut self.blur,
            &mut self.bloom,
            &mut self.upscale,
            &mut self.upscale_presented,
        ] {
            cost.idle(frame);
        }
    }
}

/// The right eye's timers and which frames drew two eyes.
#[derive(Debug)]
pub(crate) struct EyeTiming {
    pub(crate) rings: Rings,
    /// Per frame and not the setting: 3D can be toggled while readings are in flight.
    stereo: Drawn<bool>,
    shown: RightCost,
    /// A split's views, a ring each: `[0]` the left eye's (2D's only), `[1]` the right's.
    pub(crate) views: [ViewRings; 2],
}

impl EyeTiming {
    /// Built on the heap in a frame of its own: `App::open_with`, which holds it, runs on
    /// Android's 2 MiB main thread (`docs/tools/android.md`, "The stack").
    #[inline(never)]
    pub(crate) fn boxed(device: &wgpu::Device, queue: &wgpu::Queue) -> Box<Self> {
        Box::new(Self::new(Rings::new(device, queue)))
    }

    fn new(rings: Rings) -> Self {
        Self {
            rings,
            stereo: Drawn::default(),
            shown: RightCost::default(),
            views: Default::default(),
        }
    }

    /// Takes `frame`'s right-eye slots, ahead of a stereo race's draw.
    pub(crate) fn claim(&mut self, frame: u64) {
        self.stereo.mark(frame, true);
        self.rings.claim(frame);
    }

    pub(crate) fn is_stereo(&self, frame: u64) -> bool {
        self.stereo.get(frame) == Some(true)
    }

    /// The right eye's scene reading of a split frame, its views summed, beside the rest of
    /// its rings' readings.
    pub(crate) fn record_split_scene(&mut self, frame: u64, seconds: f32) {
        self.rings.record_scene(frame, seconds);
        self.shown.record(Part::Scene, frame, seconds);
    }

    /// Whether `frame` drew a split, whose temporal upscaler chains are untimed.
    pub(crate) fn is_split(&self, frame: u64) -> bool {
        self.views[0].is_split(frame)
    }

    /// Keeps the right eye's readings for the overlay.
    pub(crate) fn show(&mut self, readings: &[Kept]) {
        for &(part, frame, seconds) in readings {
            self.shown.record(part, frame, seconds);
        }
    }

    /// Gives back what the right eye's draw did not write into. `drawn` is each eye's stats, or
    /// `None` for a frame whose race drew no eyes; `upscaled` whether its temporal chain ran.
    pub(crate) fn give_back(
        &mut self,
        frame: u64,
        drawn: Option<[perf::SceneStats; 2]>,
        upscaled: bool,
    ) {
        let right = drawn.map_or_else(Default::default, |eyes| eyes[1]);
        // A split's views are timed by `views`, so the right eye's own scene ring is unwritten.
        let whole = drawn.is_some() && !self.is_split(frame);
        self.rings.give_back(frame, &right, whole);
        let shown = &mut self.shown;
        shown.blur.after_frame(frame, true, right.blur_encoded);
        shown.bloom.after_frame(frame, true, right.hd_bloom_encoded);
        shown.upscale.after_frame(frame, true, upscaled);
        shown.upscale_presented.after_frame(frame, true, upscaled);
    }

    /// Forgets the right eye's share of the overlay's rows: a race frame drawn mono, or a load.
    pub(crate) fn idle(&mut self, frame: u64) {
        self.shown.idle(frame);
    }

    /// `left`, the left eye's rows, with the right eye's added to each, so a column of them adds
    /// up beside the labelled passes, which already hold both eyes.
    pub(crate) fn both(&self, left: perf::GpuCost) -> perf::GpuCost {
        let add = |left: Option<f32>, right: &perf::ChainCost| {
            let right = right.stats().map(|stats| stats.mean_ms / 1000.0);
            match (left, right) {
                (Some(left), Some(right)) => Some(left + right),
                (left, right) => left.or(right),
            }
        };
        perf::GpuCost {
            scene: add(left.scene, &self.shown.scene),
            blur: add(left.blur, &self.shown.blur),
            bloom: add(left.bloom, &self.shown.bloom),
            upscale: add(left.upscale, &self.shown.upscale),
            upscale_presented: add(left.upscale_presented, &self.shown.upscale_presented),
            ..left
        }
    }

    /// What `frame` cost beyond the left eye: nothing for a mono frame, and `None` while a stereo
    /// frame's right eye has not come back.
    pub(crate) fn second_eye(
        &self,
        frame: u64,
        has_hd_bloom: bool,
        expects_upscale: bool,
    ) -> Option<drs::Cost> {
        if !self.is_stereo(frame) {
            return Some(drs::Cost {
                scalable: 0.0,
                fixed: 0.0,
                blur: 0.0,
                passes: 0.0,
            });
        }
        self.rings.cost(
            frame,
            has_hd_bloom,
            expects_upscale && !self.is_split(frame),
        )
    }
}

#[cfg(test)]
mod tests;
