//! One draw of a list into its quads.

use crate::frontend::Draw;

use super::{
    Faces, GlyphSlot, Line, MODE_ATLAS, MODE_GRADIENT, MODE_SPRITE, MODE_SPRITE_ADDITIVE,
    MODE_SPRITE_GRADIENT, Quad, magnify_quads, stretch_quads,
};

/// What a glyph's baked outline is drawn in when nothing supplies a colour: fully transparent,
/// so the outline drops out and only the body draws.
const TRANSPARENT: [f32; 4] = [0.0, 0.0, 0.0, 0.0];

/// The draw inside a [`Draw::Magnified`] or [`Draw::Stretched`] wrapper, or `draw` itself.
#[must_use]
pub fn unwrapped(draw: &Draw) -> &Draw {
    let draw = match draw {
        Draw::Magnified { text, .. } => text.as_ref(),
        other => other,
    };
    match draw {
        Draw::Stretched { text, .. } => text.as_ref(),
        other => other,
    }
}

impl Faces<'_> {
    /// Pushes the quads of `draw`, its text cut to `bounds` (left and right, in grid units).
    ///
    /// A draw that is not quads (a video, a backdrop, a glow stamp) pushes none: it is the
    /// renderer's. `false` where `draw` asks for a face this title does not have.
    pub fn push(&self, quads: &mut Vec<Quad>, draw: &Draw, bounds: Option<(f32, f32)>) -> bool {
        // A page in transition lays its text out at rest, then scales the quads.
        let (laid, magnify) = match draw {
            Draw::Magnified {
                factor,
                offset,
                text,
            } => (text.as_ref(), Some((*factor, *offset))),
            other => (other, None),
        };
        // A stretched text is laid out as its text, then its quads are scaled about its anchor.
        let (laid, stretch) = match laid {
            Draw::Stretched { x_scale, text } => (text.as_ref(), Some(*x_scale)),
            other => (other, None),
        };
        let before = quads.len();
        if !self.push_bare(quads, laid, bounds) {
            return false;
        }
        if let (Some(k), Draw::Text { x, .. }) = (stretch, laid) {
            stretch_quads(&mut quads[before..], *x, k);
        }
        if let Some((factor, offset)) = magnify {
            magnify_quads(&mut quads[before..], factor, offset);
        }
        true
    }

    fn push_bare(&self, quads: &mut Vec<Quad>, draw: &Draw, bounds: Option<(f32, f32)>) -> bool {
        match draw {
            Draw::Fill { rect, color } => self.push_solid(quads, *rect, *color, [0.0, 0.0]),
            Draw::ChamferedFill {
                rect,
                chamfer,
                color,
            } => self.push_solid(quads, *rect, *color, *chamfer),
            Draw::GradientFill { rect, left, right } => {
                self.push_gradient(quads, *rect, *left, *right)
            }
            Draw::GradientSprite {
                rect,
                uv,
                left,
                right,
            } => quads.push(Quad {
                rect: *rect,
                uv: *uv,
                color: *left,
                border: *right,
                mode: MODE_SPRITE_GRADIENT,
                rotation: 0.0,
                chamfer: [0.0, 0.0],
                tile: [0.0, 0.0],
                warp: [0.0; 4],
            }),
            Draw::Sprite { rect, uv, color } => {
                let quad = Quad {
                    rect: *rect,
                    uv: *uv,
                    color: *color,
                    // A sprite is sampled as RGBA and never mixed, so this is
                    // inert here. It still has to be a real value.
                    border: *color,
                    mode: MODE_SPRITE,
                    rotation: 0.0,
                    chamfer: [0.0, 0.0],
                    tile: [0.0, 0.0],
                    warp: [0.0; 4],
                };
                quads.push(quad);
            }
            Draw::Triangles(triangles) => {
                quads.extend(triangles.iter().map(Quad::triangle));
            }
            Draw::SolidTriangles { triangles, color } => {
                let solid = [
                    self.atlas.solid.x as f32 + 0.5,
                    self.atlas.solid.y as f32 + 0.5,
                ];
                quads.extend(
                    triangles
                        .iter()
                        .map(|corners| Quad::solid_triangle(corners, *color, solid)),
                );
            }
            Draw::TiledSprite {
                rect,
                uv,
                repeat,
                color,
            } => quads.push(Quad {
                rect: *rect,
                uv: *uv,
                color: *color,
                border: *color,
                mode: MODE_SPRITE,
                rotation: 0.0,
                chamfer: [0.0, 0.0],
                tile: *repeat,
                warp: [0.0; 4],
            }),
            Draw::RotatedSprite {
                rect,
                uv,
                color,
                rotation,
            } => quads.push(Quad {
                rect: *rect,
                uv: *uv,
                color: *color,
                border: *color,
                mode: MODE_SPRITE,
                rotation: *rotation,
                chamfer: [0.0, 0.0],
                tile: [0.0, 0.0],
                warp: [0.0; 4],
            }),
            Draw::BlendedSprite {
                rect,
                uv,
                color,
                rotation,
                blend,
            } => quads.push(Quad {
                rect: *rect,
                uv: *uv,
                color: *color,
                border: *color,
                // **The model's own class, mapped and not chosen.**
                // `Additive` is the one this pipeline expresses as
                // something other than an over-blend; `AlphaOver` *is* the
                // over-blend, and the `0x400` class has no equivalent for a
                // 2D overlay quad and is declared by nothing measured
                // reaching here, so it draws as it did rather than being
                // invented an equation.
                mode: match blend {
                    Some(oag_vex::vex::BlendClass::Additive) => MODE_SPRITE_ADDITIVE,
                    _ => MODE_SPRITE,
                },
                rotation: *rotation,
                chamfer: [0.0, 0.0],
                tile: [0.0, 0.0],
                warp: [0.0; 4],
            }),
            Draw::Text {
                x,
                y,
                scale,
                color,
                border,
                align,
                text,
                wrap_width,
            } => {
                // Transparent is a no-op for the menu/built-in fonts' constant mask, and the
                // picked default for the HUD fonts. See `docs/ui/hud.md` for the fuller
                // reasoning and open question.
                let line = Line {
                    slot: GlyphSlot::Primary,
                    x: *x,
                    y: *y,
                    scale: *scale,
                    color: *color,
                    border: border.unwrap_or(TRANSPARENT),
                    align: *align,
                    text,
                };
                self.push_line(quads, line, *wrap_width, bounds);
            }
            Draw::FacedText {
                role,
                x,
                y,
                scale,
                color,
                border,
                align,
                text,
                wrap_width,
            } => {
                // A `"buttons"` role reads the buttons atlas and never falls back
                // ([`GlyphSlot::Buttons`]); every other role falls back to the primary atlas.
                // A `Buttons` draw with the third slot holding another role's face (Pulse's
                // `Title`) draws nothing: sampling that face would print the button
                // codepoints as letters.
                let Some(slot) = self.slot_for(role) else {
                    return false;
                };
                let line = Line {
                    slot,
                    x: *x,
                    y: *y,
                    scale: *scale,
                    color: *color,
                    border: border.unwrap_or(TRANSPARENT),
                    align: *align,
                    text,
                };
                self.push_line(quads, line, *wrap_width, bounds);
            }
            // Unwrapped above, or the renderer's own.
            Draw::Stretched { .. }
            | Draw::Magnified { .. }
            | Draw::GlowStamp { .. }
            | Draw::GlowTexel
            | Draw::GlowText { .. }
            | Draw::FuryBackdrop(_)
            | Draw::SceneBackdrop(_)
            | Draw::Video { .. } => {}
        }
        true
    }

    fn push_line(
        &self,
        quads: &mut Vec<Quad>,
        line: Line<'_>,
        wrap_width: Option<f32>,
        bounds: Option<(f32, f32)>,
    ) {
        match wrap_width {
            Some(width) => self.push_wrapped_text(quads, line, width, bounds),
            None => self.push_text(quads, line, bounds),
        }
    }

    pub fn push_solid(
        &self,
        quads: &mut Vec<Quad>,
        rect: [f32; 4],
        color: [f32; 4],
        chamfer: [f32; 2],
    ) {
        let solid = self.atlas.solid;
        quads.push(Quad {
            rect,
            // A single texel, sampled with nearest filtering, so the whole quad
            // reads full coverage.
            uv: [solid.x as f32 + 0.5, solid.y as f32 + 0.5, 0.0, 0.0],
            color,
            // A fill samples the solid patch, whose mask is all body, so the mix
            // is a no-op and this only has to be a real value. Its alpha is zero: an
            // outlined font's second pass draws `border.a` over the body, and a fill has
            // no outline (a translucent one would read `2a - a^2`).
            border: [color[0], color[1], color[2], 0.0],
            mode: MODE_ATLAS,
            rotation: 0.0,
            chamfer,
            tile: [0.0, 0.0],
            warp: [0.0; 4],
        });
    }

    /// [`Self::push_solid`] with a second colour: `left` at the quad's left
    /// edge, `right` at its right, and `ui.wesl` interpolating between.
    pub fn push_gradient(
        &self,
        quads: &mut Vec<Quad>,
        rect: [f32; 4],
        left: [f32; 4],
        right: [f32; 4],
    ) {
        let solid = self.atlas.solid;
        quads.push(Quad {
            rect,
            uv: [solid.x as f32 + 0.5, solid.y as f32 + 0.5, 0.0, 0.0],
            color: left,
            border: right,
            mode: MODE_GRADIENT,
            rotation: 0.0,
            chamfer: [0.0, 0.0],
            tile: [0.0, 0.0],
            warp: [0.0; 4],
        });
    }
}
