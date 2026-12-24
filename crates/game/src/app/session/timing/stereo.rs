//! The second eye's half of a 3D frame's cost: a set of [`Rings`] of its own, paired with the
//! left eye's (the session's timers) by frame index, so the resolution controller is fed what both
//! eyes of one frame cost and moves one scale for both
//! (`docs/rendering/dynamic-resolution.md`, "Stereo 3D").

use oag_present::{drs, perf};

use super::{Drawn, Rings};

/// The right eye's timers and which frames drew two eyes.
#[derive(Debug)]
pub(crate) struct EyeTiming {
    pub(crate) rings: Rings,
    /// Per frame and not the setting: 3D can be toggled while readings are in flight.
    stereo: Drawn<bool>,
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

    /// Gives back what the right eye's draw did not write into. `drawn` is each eye's stats, or
    /// `None` for a frame whose race drew no eyes.
    pub(crate) fn give_back(&mut self, frame: u64, drawn: Option<[perf::SceneStats; 2]>) {
        let right = drawn.map_or_else(Default::default, |eyes| eyes[1]);
        self.rings.give_back(frame, &right, drawn.is_some());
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
        self.rings.cost(frame, has_hd_bloom, expects_upscale)
    }
}

#[cfg(test)]
mod tests;
