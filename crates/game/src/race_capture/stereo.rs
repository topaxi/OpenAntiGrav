//! A race capture in stereo 3D (`crate::stereo`): the frame is drawn as two eyes
//! (`oag_raceplay::Scene::render_stereo`), each eye gets the HUD at the same place and is
//! written as `<shot>-left.png` and `<shot>-right.png`, and the eyes laid into the output
//! (`oag_post::anaglyph`) are the shot itself.
//!
//! The capture loop takes the left eye as its first shot and the right eye as its second;
//! the right eye's target is the capture target's twin.

use oag_present::perf::SceneStats;
use oag_raceplay::{Gpu, Race, Scene, ViewSettings, WindowEffects};

/// The right eye's target and the stereo frame's output pass.
pub(super) struct Eyes {
    pub(super) stereo: crate::stereo::Stereo,
    pub(super) right_target: wgpu::Texture,
    pub(super) right_view: wgpu::TextureView,
    anaglyph: oag_post::anaglyph::Anaglyph,
    /// What the left shot drew, both eyes' sum, for the right shot that draws nothing new.
    stats: std::cell::Cell<SceneStats>,
}

impl Eyes {
    /// The eyes of `stereo`, the right one drawn into `right_target`, laid out in `left`'s
    /// format.
    pub(super) fn new(
        stereo: crate::stereo::Stereo,
        right_target: wgpu::Texture,
        left: Gpu<'_>,
    ) -> Self {
        let right_view = right_target.create_view(&Default::default());
        Self {
            stereo,
            right_target,
            right_view,
            anaglyph: oag_post::anaglyph::Anaglyph::new(left.device, left.view.texture().format()),
            stats: std::cell::Cell::new(SceneStats::default()),
        }
    }

    /// Both eyes of the frame, at the first shot; the second shot reads what the first drew.
    pub(super) fn render(
        &self,
        shot: usize,
        (scene, race): (&Scene, &Race),
        left: Gpu<'_>,
        viewport: (f32, f32, f32, f32),
        (settings, motion_blur): (ViewSettings<'_>, oag_display::display::MotionBlur),
    ) -> SceneStats {
        if shot == 0 {
            let right = Gpu {
                view: &self.right_view,
                ..left
            };
            self.stats.set(scene.render_stereo(
                [left, right],
                race,
                viewport,
                (
                    settings,
                    WindowEffects {
                        motion_blur,
                        ..Default::default()
                    },
                ),
                self.stereo.pair,
                |_, _| {},
            ));
        }
        self.stats.get()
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

    /// The eyes, each with its HUD, laid into the left eye's target and read back.
    pub(super) fn lay(
        &self,
        left: Gpu<'_>,
        left_target: &wgpu::Texture,
        (width, height): (u32, u32),
    ) -> anyhow::Result<Vec<u8>> {
        let mut encoder = left.device.create_command_encoder(&Default::default());
        self.anaglyph.lay(
            left.device,
            &mut encoder,
            &self.right_view,
            left.view,
            (width, height),
        );
        crate::capture::read_back(left.device, left.queue, encoder, left_target, width, height)
    }
}
