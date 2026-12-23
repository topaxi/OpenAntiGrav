//! The renderer's side of its text: which faces it holds, what a draw list put on screen
//! for the pointer, and a line's width. The layout itself is [`oag_ui::quads`].

use oag_ui::quads::GlyphSlot;

use super::*;

/// The renderer's faces, borrowed field by field so the quads stay free to push into.
macro_rules! faces {
    ($renderer:expr) => {
        oag_ui::quads::Faces {
            atlas: &$renderer.atlas,
            face_atlas: $renderer.face_atlas.as_ref(),
            face_role: $renderer.face_role,
            buttons_atlas: $renderer.buttons_atlas.as_ref(),
            buttons_role: $renderer.buttons_role,
            substitution: &$renderer.prompt_substitution,
            hud: $renderer.hud,
        }
    };
}
pub(super) use faces;

impl Renderer {
    /// Sets which substitute glyph the title's button stand-ins draw as; an
    /// empty [`oag_ui::prompt::Substitution`] draws the disc's own.
    pub fn set_prompt_substitution(&mut self, substitution: oag_ui::prompt::Substitution) {
        self.prompt_substitution = substitution;
    }

    /// The hints the last cleared pass and the passes drawn over it put on screen, in the grid
    /// the draw lists are in (before [`Self::inset`] moves them). The pointer reads these a tick
    /// later, so a click lands on what the player saw. See [`oag_ui::hints`].
    #[must_use]
    pub fn hints(&self) -> &[oag_ui::hints::Hint] {
        &self.hints
    }

    /// Reads `list`'s hints into [`Self::hints`]: cleared by a pass that clears the target,
    /// added to by one that draws over it. `clip` is the index of the clipped (scrolling) line.
    pub(super) fn collect_hints(
        &mut self,
        load: &wgpu::LoadOp<wgpu::Color>,
        list: &[Draw],
        clip: Option<usize>,
    ) {
        if matches!(load, wgpu::LoadOp::Clear(_)) {
            self.hints.clear();
        }
        if !self.prompt_substitution.reads_prompts() {
            return;
        }
        let faces = faces!(self);
        let found = oag_ui::hints::scan(list, clip, &self.prompt_substitution, &|role| {
            let slot = match role {
                Some(role) => faces.slot_for(role)?,
                None => GlyphSlot::Primary,
            };
            Some(oag_ui::hints::Face {
                atlas: faces.atlas_for(slot)?,
                buttons: slot == GlyphSlot::Buttons
                    && self
                        .buttons_role
                        .eq_ignore_ascii_case(oag_ui::language::roles::BUTTONS),
                pens: self.hud.pens(),
            })
        });
        self.hints.extend(found);
    }

    /// Rendered width of `text` at scale 1 in the atlas `role` resolves to.
    #[must_use]
    pub(crate) fn text_width(&self, role: Option<&str>, text: &str) -> f32 {
        faces!(self).text_width(role, text)
    }

    /// [`oag_ui::quads::Faces::push_text`] into this renderer's quads.
    #[cfg(test)]
    #[expect(
        clippy::too_many_arguments,
        reason = "a line of text is this many independent properties"
    )]
    pub(super) fn push_text(
        &mut self,
        slot: GlyphSlot,
        x: f32,
        y: f32,
        scale: f32,
        color: [f32; 4],
        border: [f32; 4],
        align: Align,
        text: &str,
        clip: Option<(f32, f32)>,
    ) {
        let line = oag_ui::quads::Line {
            slot,
            x,
            y,
            scale,
            color,
            border,
            align,
            text,
        };
        faces!(self).push_text(&mut self.quads, line, clip);
    }
}
