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
    pub(super) fn select_eye(&mut self, eye: Option<Side>) {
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

    /// Drops the right eye's trail and exposure, for a frame drawn mono: they stand where 3D
    /// last left them, and the next stereo frame seeds them from the left eye's again.
    pub(super) fn forget_right_eye(&mut self) {
        self.eyes.other = Trail::default();
        self.chain.forget_right_eye();
    }

    pub(super) fn right_eye_may_need_seeding(&self) -> bool {
        self.eyes.stereo && !self.eyes.on_right
    }

    pub(super) fn right_eye_history_is_stale(&self, size: (u32, u32)) -> bool {
        self.eyes
            .other
            .targets
            .as_ref()
            .is_none_or(|targets| targets.size != size)
    }

    /// Takes `targets`, holding a copy of the left eye's, as the right eye's history.
    pub(super) fn set_right_eye_history(&mut self, targets: Targets) {
        self.eyes.other = Trail {
            targets: Some(targets),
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

    /// Tells the backdrop this frame draws one picture, so no eye's history outlives 3D.
    pub(crate) fn forget_stereo_history(&mut self) {
        if let Some(fury) = &mut self.fury {
            fury.forget_right_eye();
        }
    }
}
