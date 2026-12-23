//! A race capture in stereo 3D (`crate::stereo`): the frame is drawn as two eyes, each eye gets
//! the HUD at the same place and is written as `<shot>-left.png` and `<shot>-right.png`, and the
//! eyes laid into the output are the shot itself.
//!
//! The capture loop takes the left eye as its first shot and the right eye as its second.

use crate::stereo::{Eyes, RightEye, Stereo};
use oag_post::anaglyph::Anaglyph;
use oag_present::perf::SceneStats;
use oag_raceplay::stereo::{Eye, Side};
use oag_raceplay::{Gpu, Race, Scene, ViewSettings, WindowEffects};
use std::cell::{Cell, RefCell};

/// A stereo capture's eyes, and what the left shot drew for the right shot that draws nothing
/// new.
pub(super) struct Shots {
    eyes: Eyes,
    anaglyph: RefCell<Option<Anaglyph>>,
    stats: Cell<SceneStats>,
}

impl Shots {
    pub(super) fn new(stereo: Stereo) -> Self {
        Self {
            eyes: Eyes::new(stereo),
            anaglyph: RefCell::new(None),
            stats: Cell::new(SceneStats::default()),
        }
    }

    /// How the eyes lie apart and what they are laid into.
    pub(super) fn stereo(&self) -> Stereo {
        self.eyes.stereo
    }

    /// The right eye's target, the twin of `left`'s.
    pub(super) fn right_eye(&self, left: Gpu<'_>) -> wgpu::TextureView {
        let mut anaglyph = self.anaglyph.borrow_mut();
        anaglyph
            .get_or_insert_with(|| Anaglyph::new(left.device, left.view.texture().format()))
            .right_eye(left.device, left.view.texture())
            .clone()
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
            let right = self.right_eye(left);
            let right = RightEye {
                view: &right,
                effects: WindowEffects {
                    motion_blur,
                    ..Default::default()
                },
                drawn: &mut None,
                resolve: None,
            };
            let stats = self
                .eyes
                .render((scene, race), left, right, viewport, (settings, effects));
            self.stats.set(stats);
        }
        self.stats.get()
    }

    /// Aims the HUD's sights at shot `shot`'s eye and returns the right eye's target and view,
    /// for the second shot.
    pub(super) fn begin_shot(
        eyes: Option<&Self>,
        shot: usize,
        race: &Race,
    ) -> Option<oag_post::anaglyph::Eye> {
        let shots = eyes?;
        let side = Side::BOTH[shot];
        race.view_state().set_hud_eye(Some(Eye {
            side,
            pair: shots.eyes.stereo.pair,
        }));
        (side == Side::Right).then(|| {
            shots
                .anaglyph
                .borrow()
                .as_ref()
                .and_then(Anaglyph::right)
                .cloned()
                .expect("drawn at the first shot")
        })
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
        if let Some(anaglyph) = self.anaglyph.borrow_mut().as_mut()
            && let Some((_, right)) = anaglyph.right().cloned()
        {
            anaglyph.lay(
                left.device,
                &mut encoder,
                &right,
                (left_target, left.view),
                (width, height),
                false,
            );
        }
        crate::capture::read_back(left.device, left.queue, encoder, left_target, width, height)
    }
}
