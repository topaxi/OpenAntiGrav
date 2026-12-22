//! The Fury backdrop in stereo 3D. Its trail feeds back and its exposure adapts, so each eye
//! keeps its own of both and each steps once a frame; the right eye's start as copies of the
//! left's, so two equal eyes are equal from the first stereo frame.

use oag_raceplay::stereo::Side;

use super::{FuryBackdrop, Targets};
use crate::render::Renderer;

/// One eye's history: the targets that feed back, which of each pair holds the last frame and
/// the frame drawn.
#[derive(Default)]
struct Trail {
    targets: Option<Targets>,
    last: usize,
    drawn: Option<u32>,
}

/// Which eye the backdrop is drawing, and the other one's [`Trail`].
#[derive(Default)]
pub(super) struct Eyes {
    other: Trail,
    on_right: bool,
    stereo: bool,
}

impl Eyes {
    pub(super) fn on_right(&self) -> bool {
        self.on_right
    }
}

impl FuryBackdrop {
    /// Draws the following frames as `eye` sees them; `None` draws mono, in the left eye's
    /// history.
    fn select_eye(&mut self, eye: Option<Side>) {
        let right = eye == Some(Side::Right);
        self.eyes.stereo = eye.is_some();
        if right != self.eyes.on_right {
            let other = &mut self.eyes.other;
            std::mem::swap(&mut self.targets, &mut other.targets);
            std::mem::swap(&mut self.last, &mut other.last);
            std::mem::swap(&mut self.drawn, &mut other.drawn);
            self.eyes.on_right = right;
        }
    }

    /// Before the left eye steps a frame: a right eye with no history yet, or one of another
    /// size, takes a copy of the left's, and its exposure lane.
    pub(super) fn seed_right_eye(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
    ) {
        if !self.eyes.stereo || self.eyes.on_right {
            return;
        }
        self.chain.prepare_right_eye(device, queue);
        let Some(left) = &self.targets else {
            return;
        };
        if self
            .eyes
            .other
            .targets
            .as_ref()
            .is_some_and(|t| t.size == left.size)
        {
            return;
        }
        let right = self.targets_for(device, left.size);
        for (from, to) in left
            .accumulation
            .iter()
            .chain(&left.half)
            .zip(right.accumulation.iter().chain(&right.half))
        {
            encoder.copy_texture_to_texture(
                from.texture.as_image_copy(),
                to.texture.as_image_copy(),
                from.texture.size(),
            );
        }
        self.eyes.other = Trail {
            targets: Some(right),
            last: self.last,
            drawn: None,
        };
    }
}

impl Renderer {
    /// Which eye the menu's backdrops are drawn for; `None` draws mono.
    pub(crate) fn set_stereo_eye(&mut self, eye: Option<Side>) {
        if let Some(fury) = &mut self.fury {
            fury.select_eye(eye);
        }
    }
}
