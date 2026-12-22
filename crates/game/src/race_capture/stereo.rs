//! A race capture in stereo 3D (`crate::stereo`): the frame is drawn as two eyes, each eye gets
//! the HUD at the same place and is written as `<shot>-left.png` and `<shot>-right.png`, and the
//! eyes laid into the output are the shot itself.
//!
//! The capture loop takes the left eye as its first shot and the right eye as its second.

use crate::stereo::{Eyes, Stereo};
use oag_present::perf::SceneStats;
use oag_raceplay::{Encoding, Gpu, Race, Scene, ViewSettings, WindowEffects};
use std::cell::{Cell, RefCell};

/// A stereo capture's eyes, and what the left shot drew for the right shot that draws nothing
/// new.
pub(super) struct Shots {
    eyes: RefCell<Eyes>,
    stats: Cell<SceneStats>,
}

impl Shots {
    pub(super) fn new(stereo: Stereo) -> Self {
        Self {
            eyes: RefCell::new(Eyes::new(stereo)),
            stats: Cell::new(SceneStats::default()),
        }
    }

    /// Both eyes of the frame at the first shot, the left into `left`; both eyes' sum after.
    pub(super) fn render(
        &self,
        shot: usize,
        (scene, race): (&Scene, &Race),
        left: Gpu<'_>,
        viewport: (f32, f32, f32, f32),
        (settings, motion_blur): (ViewSettings<'_>, oag_display::display::MotionBlur),
    ) -> SceneStats {
        if shot == 0 {
            let effects = WindowEffects {
                motion_blur,
                ..Default::default()
            };
            let stats =
                self.eyes
                    .borrow_mut()
                    .render((scene, race), left, viewport, (settings, effects));
            self.stats.set(stats);
        }
        self.stats.get()
    }

    /// The right eye's target and view, for the second shot.
    pub(super) fn right(&self) -> oag_post::anaglyph::Eye {
        self.eyes
            .borrow()
            .right()
            .cloned()
            .expect("drawn at the first shot")
    }

    /// Where shot `shot`'s eye is written: `<stem>-left` or `<stem>-right` beside `path`.
    pub(super) fn eye_path(path: &std::path::Path, shot: usize) -> std::path::PathBuf {
        let stem = path
            .file_stem()
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
        let eye = if shot == 0 { "left" } else { "right" };
        let name = match path.extension() {
            Some(extension) => format!("{stem}-{eye}.{}", extension.to_string_lossy()),
            None => format!("{stem}-{eye}"),
        };
        path.with_file_name(name)
    }

    /// The eyes, each with its HUD, laid into the left eye's target (`left`'s view) and read
    /// back.
    pub(super) fn lay(
        &self,
        left: Gpu<'_>,
        left_target: &wgpu::Texture,
        (width, height): (u32, u32),
    ) -> anyhow::Result<Vec<u8>> {
        let mut encoder = left.device.create_command_encoder(&Default::default());
        self.eyes.borrow().lay(Encoding {
            gpu: left,
            encoder: &mut encoder,
        });
        crate::capture::read_back(left.device, left.queue, encoder, left_target, width, height)
    }
}
