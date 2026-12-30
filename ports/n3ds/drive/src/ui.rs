//! A HUD or menu draw list as plain triangles for a port's own GPU, laid out by
//! [`oag_ui::quads`] as the desktop lays it out.

use oag_ui::font::Atlas;
use oag_ui::frontend::Draw;
use oag_ui::prompt::Substitution;
use oag_ui::quads::triangles::{Run, Triangles};
use oag_ui::quads::{Faces, HudStretch, Quad};

/// The triangles of one frame's lists, and which face each run's glyphs are in.
#[derive(Debug, Default)]
pub struct Screen {
    pub triangles: Triangles,
    /// For each of `triangles.runs`, the caller's number of the face its lists were set in.
    pub faces: Vec<usize>,
    quads: Vec<Quad>,
    scratch: Triangles,
}

impl Screen {
    pub fn clear(&mut self) {
        self.triangles.clear();
        self.faces.clear();
    }

    /// Lets go what only laying out needs, for a screen that is kept as it is.
    pub fn settle(&mut self) {
        self.quads = Vec::new();
        self.scratch = Triangles::default();
        self.triangles.vertices.shrink_to_fit();
    }

    /// The quads of the last list added.
    #[must_use]
    pub fn quads(&self) -> &[Quad] {
        &self.quads
    }

    /// Adds `list`, its text set in `atlas` (the face numbered `number`) by `style`'s rules.
    pub fn list(&mut self, list: &[Draw], atlas: &Atlas, number: usize, style: HudStretch) {
        self.list_within(list, atlas, number, style, None);
    }

    /// [`Self::list`] with the text cut to `bounds` (left and right, in grid units).
    pub fn list_within(
        &mut self,
        list: &[Draw],
        atlas: &Atlas,
        number: usize,
        style: HudStretch,
        bounds: Option<(f32, f32)>,
    ) {
        let faces = Faces {
            atlas,
            face_atlas: None,
            face_role: None,
            buttons_atlas: None,
            buttons_role: oag_ui::language::roles::BUTTONS,
            substitution: &Substitution::none(),
            hud: style,
        };
        self.set_within(list, &faces, number, bounds);
    }

    /// Adds `list`, set in `faces` by their rules; a run in [`Texture::Face`] or
    /// [`Texture::Buttons`] is in the list's own second or third face.
    ///
    /// [`Texture::Face`]: oag_ui::quads::triangles::Texture::Face
    /// [`Texture::Buttons`]: oag_ui::quads::triangles::Texture::Buttons
    pub fn set(&mut self, list: &[Draw], faces: &Faces<'_>, number: usize) {
        self.set_within(list, faces, number, None);
    }

    fn set_within(
        &mut self,
        list: &[Draw],
        faces: &Faces<'_>,
        number: usize,
        bounds: Option<(f32, f32)>,
    ) {
        self.quads.clear();
        for draw in list {
            faces.push(&mut self.quads, draw, bounds);
        }
        self.scratch.clear();
        self.scratch.expand(&self.quads);
        let base = self.triangles.vertices.len();
        self.triangles
            .vertices
            .extend_from_slice(&self.scratch.vertices);
        for run in &self.scratch.runs {
            self.triangles.runs.push(Run {
                texture: run.texture,
                additive: run.additive,
                vertices: base + run.vertices.start..base + run.vertices.end,
            });
            self.faces.push(number);
        }
    }
}
