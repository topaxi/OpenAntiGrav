//! Turning a [`Draw::Text`] into quads, including the word-wrap `widthlimited="true"` needs.
//! The wrapping itself is [`crate::font::wrap`].

use crate::font::{self, Atlas, wrap_pens};
use crate::frontend::Align;
use crate::prompt::Substitution;

use super::{HudStretch, MODE_ATLAS, MODE_BUTTONS_ATLAS, MODE_FACE_ATLAS, Quad};

mod raster;

/// Which atlas [`Faces::push_text`]/[`Faces::push_wrapped_text`] draw
/// a line of text from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlyphSlot {
    /// [`Faces::atlas`] - a plain [`Draw::Text`], or a [`Draw::FacedText`]
    /// whose `role` does not match [`Faces::face_role`].
    Primary,
    /// [`Faces::face_atlas`] - falls back to [`GlyphSlot::Primary`] when
    /// `None`, the same as every caller before [`GlyphSlot::Buttons`]
    /// existed. See [`Faces::atlas_for`].
    Face,
    /// [`Faces::buttons_atlas`] - **no fallback**. A [`Draw::FacedText`]
    /// asking for this with nothing loaded draws nothing at all, per
    /// [`Faces::buttons_atlas`]'s own doc.
    Buttons,
}

/// A line of text to set: where, how big, in what and aligned how.
#[derive(Debug, Clone, Copy)]
pub struct Line<'a> {
    pub slot: GlyphSlot,
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub color: [f32; 4],
    /// The colour the face's baked outline takes.
    pub border: [f32; 4],
    pub align: Align,
    pub text: &'a str,
}

/// The faces one draw list is set in, and the rules its text is laid out by.
#[derive(Debug, Clone, Copy)]
pub struct Faces<'a> {
    pub atlas: &'a Atlas,
    /// A second face, for the [`Draw::FacedText`] whose role is [`Self::face_role`].
    pub face_atlas: Option<&'a Atlas>,
    pub face_role: Option<&'a str>,
    /// The third: a title's button glyphs.
    pub buttons_atlas: Option<&'a Atlas>,
    /// Which role [`Self::buttons_atlas`] holds.
    pub buttons_role: &'a str,
    pub substitution: &'a Substitution,
    pub hud: HudStretch,
}

impl<'a> Faces<'a> {
    /// The slot a [`Draw::FacedText`] in `role` is drawn from, `None` when it draws nothing: a
    /// `Buttons` draw with the third slot holding another role's face (Pulse's `Title`), where
    /// sampling that face would print the button codepoints as letters. A `Buttons` role always
    /// reads [`Self::buttons_atlas`] and never falls back; every other role falls back to the
    /// primary atlas whether or not it matches [`Self::face_role`].
    ///
    /// [`Draw::FacedText`]: crate::frontend::Draw::FacedText
    pub fn slot_for(&self, role: &str) -> Option<GlyphSlot> {
        let buttons = crate::language::roles::BUTTONS;
        let is_buttons = role.eq_ignore_ascii_case(buttons);
        if is_buttons && !self.buttons_role.eq_ignore_ascii_case(buttons) {
            return None;
        }
        Some(
            if is_buttons
                || (self.buttons_atlas.is_some() && role.eq_ignore_ascii_case(self.buttons_role))
            {
                GlyphSlot::Buttons
            } else if self.face_atlas.is_some()
                && self
                    .face_role
                    .is_some_and(|loaded| loaded.eq_ignore_ascii_case(role))
            {
                GlyphSlot::Face
            } else {
                GlyphSlot::Primary
            },
        )
    }

    /// The atlas [`Self::push_text`] and [`Self::push_wrapped_text`] read
    /// glyphs from for `slot`. `None` only for [`GlyphSlot::Buttons`] with
    /// [`Self::buttons_atlas`] still unloaded - every other slot always
    /// answers `Some`, [`GlyphSlot::Face`] by falling back to
    /// [`Self::atlas`] exactly as it did when this was a plain `bool`.
    pub fn atlas_for(&self, slot: GlyphSlot) -> Option<&'a Atlas> {
        match slot {
            GlyphSlot::Primary => Some(self.atlas),
            GlyphSlot::Face => Some(self.face_atlas.unwrap_or(self.atlas)),
            GlyphSlot::Buttons => self.buttons_atlas,
        }
    }

    fn atlas_width(&self, atlas: &Atlas, text: &str, scale: f32) -> f32 {
        if let Some(raster) = self.hud.raster_text {
            raster::width(raster, atlas, text, scale)
        } else if let Some(run) = self
            .hud
            .snapped_pens
            .then(|| font::snapped_run(atlas, text, scale))
        {
            run.end
        } else if self.hud.whole_pixel_text.is_some() && !self.hud.whole_advances {
            font::kerned_ink_width(atlas, text, scale)
        } else if self.hud.pens() == font::Pens::Bearing {
            font::ink_width(atlas, text, scale, true)
        } else if self.hud.whole_advances {
            text.chars()
                .filter_map(|c| atlas.cell(c))
                .map(|cell| self.hud.advance(cell.advance * scale * atlas.texel_scale))
                .sum()
        } else {
            font::measure(atlas, text) * scale
        }
    }

    /// Rendered width of `text` at scale 1 in the atlas `role` resolves to.
    #[must_use]
    pub fn text_width(&self, role: Option<&str>, text: &str) -> f32 {
        let Some(slot) = role.map_or(Some(GlyphSlot::Primary), |r| self.slot_for(r)) else {
            return 0.0;
        };
        let Some(atlas) = self.atlas_for(slot) else {
            return 0.0;
        };
        let scale = self.hud.text_scale(atlas.texel_scale, 1.0);
        self.atlas_width(atlas, text, scale)
    }

    /// One line of text, optionally clipped to a horizontal window (the
    /// marquee's).
    pub fn push_text(
        &self,
        quads: &mut Vec<Quad>,
        line: Line<'_>,
        clip: Option<(f32, f32)>, // a value marquee's window; see `oag_ui_screens::marquee`
    ) {
        let Line {
            slot,
            x,
            y,
            scale,
            color,
            border,
            align,
            text,
        } = line;
        // [`GlyphSlot::Buttons`] with [`Self::buttons_atlas`] still `None` -
        // see [`GlyphSlot`]'s own doc: no fallback, so there is nothing
        // honest to draw. Checked before anything else measures or shapes
        // text against an atlas that is not the one asked for.
        let Some(atlas) = self.atlas_for(slot) else {
            return;
        };
        let swapped = self.substitution.apply(
            text,
            slot == GlyphSlot::Buttons
                && self
                    .buttons_role
                    .eq_ignore_ascii_case(crate::language::roles::BUTTONS),
        );
        let text = swapped.as_ref();
        // `MODE_FACE_ATLAS` only when there is a real face atlas to sample -
        // never for the placeholder [`face::upload_face`] built with no role
        // loaded, which [`Self::atlas_for`] has already fallen back past.
        let mode = match slot {
            GlyphSlot::Primary => MODE_ATLAS,
            GlyphSlot::Face if self.face_atlas.is_some() => MODE_FACE_ATLAS,
            GlyphSlot::Face => MODE_ATLAS,
            GlyphSlot::Buttons => MODE_BUTTONS_ATLAS,
        };
        // `integer` resizes each texel to whole pixels, so the text is laid out
        // at that size and its origin put on a whole pixel; every other mode
        // leaves `scale` and the origin as given.
        let scale = self.hud.text_scale(atlas.texel_scale, scale);
        if let Some(raster) = self.hud.raster_text {
            let line = Line {
                scale,
                text,
                ..line
            };
            raster::push(quads, raster, atlas, line, mode, clip);
            return;
        }
        let snapped_run = self
            .hud
            .snapped_pens
            .then(|| font::snapped_run(atlas, text, scale));
        let bearing_pens = self.hud.pens() == font::Pens::Bearing;
        let width: f32 = if let Some(run) = snapped_run {
            run.end
        } else {
            self.atlas_width(atlas, text, scale)
        };
        let texel = atlas.texel_scale;
        // **A right-aligned HUD string (and, for `HudArt::ink_aligned_text`, a centred one) ends on
        // its last glyph's ink, not on its advance.** Read off
        // the GE lists of the Pulse grid: `0 kmh`, `100%` and `Record` sit 2, 1 and 1 px further
        // right than the advance-aligned pens, the last glyph's trailing bearing (its advance less
        // its cell width) in each, where the record time's last glyph has none and sits where it
        // always did. `docs/ui/hud.md`, "Right-aligned HUD text ends on the ink".
        let ink_end = match align {
            Align::Right => self.hud.whole_advances || self.hud.ink_aligned,
            Align::Centre => self.hud.ink_aligned,
            Align::Left => false,
        };
        let trailing = if ink_end {
            text.chars()
                .next_back()
                .and_then(|c| atlas.cell(c))
                .map_or(0.0, |cell| {
                    let advance = self.hud.advance(cell.advance * scale * texel);
                    (advance - cell.width as f32 * scale * texel).max(0.0)
                })
        } else {
            0.0
        };
        let mut pen = self.hud.snap(match align {
            Align::Left => x,
            Align::Centre => x - (width - trailing) / 2.0,
            // Pure's right-aligned text ends its last glyph's quad on `x`, not its pen
            // (`docs/ui/menus-original.md`, "Pure's right-aligned text ends on its ink").
            Align::Right if snapped_run.is_some() => x - snapped_run.map_or(0.0, |r| r.ink_right),
            Align::Right => x - width + trailing,
        });
        if self.hud.snapped_pens && align == Align::Centre {
            // Pure's centred text starts at `x` less half its own measure, left unrounded for the
            // first glyph's step to round (`crate::font::snapped_centre_pen`).
            pen = self
                .hud
                .snap(font::snapped_centre_pen(atlas, text, scale, x));
        } else if self.hud.snapped_pens {
            // The glyph quads start at whole pixels from a whole pen, so a line measures the same
            // wherever it is placed (`crate::font::snapped_run` counts from 0).
            pen = pen.ceil();
        }
        // Pure's HUD rounds the line's top up before it draws (`HudArt::ceiled_pens`).
        let ceiled = self.hud.ceiled_pens;
        let y = self.hud.snap(if ceiled { y.ceil() } else { y });
        // A bearing pen counts from the text's own origin, `origin`: its first glyph's ink starts
        // there (`font::ink_width` measures from it) and the ink edges step up to whole units from
        // there, so a string at a fractional position (a centred line, a scrolling ticker) moves as
        // one piece. At the whole positions a disc widget authors this is the absolute step.
        let mut origin = 0.0;
        if bearing_pens {
            let first = text.chars().find_map(|c| atlas.cell(c));
            let back = first.map_or(0.0, |cell| cell.bearing * scale * texel);
            // Pure's HUD rounds the absolute pen up (`q = ceil(pen + b*s)` from `x - b0*s`),
            // where Pulse's front end counts its steps from the string's own origin.
            if ceiled {
                pen -= back;
            } else {
                origin = pen;
                pen = -back;
            }
        }

        let whole_pixel = self
            .hud
            .whole_pixel_text
            .filter(|_| !self.hud.snapped_pens && !bearing_pens && !self.hud.whole_advances);
        let truncated = whole_pixel.is_some();
        let mut y = y;
        if let Some(top_texels) = whole_pixel {
            let first = text.chars().find_map(|c| atlas.cell(c));
            let unit = scale * texel;
            let extent = font::kerned_ink_width(atlas, text, scale);
            let origin = match align {
                Align::Left => x,
                Align::Centre => x - extent / 2.0,
                Align::Right => x - extent,
            };
            pen = (origin - first.map_or(0.0, |cell| cell.bearing) * unit).trunc();
            y = (y - f32::from(top_texels) * unit).trunc();
        }

        let mut previous: Option<char> = None;
        for ch in text.chars() {
            let Some(cell) = atlas.cell(ch) else {
                continue;
            };
            // Size and advance come from the cell rather than a constant: the
            // disc's fonts are proportional, and the built-in set fills the
            // same fields in with its fixed 5x7 box. The quad itself is the
            // box grown by the face's authored `borderExtendPixels`.
            let half_unit = self.hud.half_unit_glyphs && !self.hud.whole_advances;
            let bare = crate::font::Cell { extend: 0, ..cell };
            // The original's pen steps up to a whole unit before each glyph is drawn
            // ([`crate::font::pen_step`]): the quad sits at the snapped ink edge, not the pen.
            let (ink_left, next) = if truncated {
                let unit = scale * texel;
                let kern = previous.map_or(0.0, |before| atlas.kern(before, ch)) * unit;
                previous = Some(ch);
                (
                    pen + kern + cell.bearing * unit,
                    pen + kern + cell.advance * unit,
                )
            } else if self.hud.snapped_pens {
                font::pen_step(&cell, scale * texel, pen, true)
            } else if bearing_pens {
                let (ink_left, next) = font::pen_step(&cell, scale * texel, pen, true);
                (origin + ink_left, next)
            } else {
                (pen, pen + self.hud.advance(cell.advance * scale * texel))
            };
            let snapped = self.hud.snapped_pens;
            let (mut rect, mut uv) = atlas.glyph_quad(
                if half_unit || snapped { &bare } else { &cell },
                ink_left,
                y,
                scale,
            );
            if snapped && self.hud.unsnapped_quads {
                rect[0] = pen.ceil();
            } else if snapped {
                // A PSP sprite: whole pixels from the pen, the texture started half a texel early.
                let quad = font::snapped_quad(&cell, scale * texel, pen);
                (rect[0], rect[2], rect[3]) = (quad.left, quad.width, quad.height);
                // Both axes start half a texel early and span the original's `texels + 1`; a glyph
                // at the atlas edge has no texel before it and keeps its far edge.
                for (at, span) in [(0, quad.u_span), (1, quad.v_span)] {
                    let start = uv[at] - font::SNAPPED_UV_SHIFT;
                    uv[at] = start.max(0.0);
                    uv[at + 2] = start + span - uv[at];
                }
            }
            if ceiled {
                // The rect is the cell grown by the face's pad; its uv grows half a texel more
                // (`u0 - pad - 0.5` to `u1 + pad + 0.5`), unlike the rect.
                uv[0] -= 0.5;
                uv[1] -= 0.5;
                uv[2] += 1.0;
                uv[3] += 1.0;
            }
            if self.hud.whole_advances || half_unit || self.hud.one_pass {
                // The PSP's glyph rect is the box grown half a pixel each side with the uv grown
                // half a texel to match (`225.5..249.5` for the box `226..249` in a GE list of
                // the Pulse grid, every glyph of every string), in its pixel-centre convention.
                for quad in [&mut rect, &mut uv] {
                    quad[0] -= 0.5;
                    quad[1] -= 0.5;
                    quad[2] += 1.0;
                    quad[3] += 1.0;
                }
            }
            if !clipped(&mut rect, &mut uv, clip) {
                pen = next;
                continue;
            }
            quads.push(Quad {
                rect,
                uv,
                color,
                border: if self.hud.one_pass {
                    rim_in(color)
                } else {
                    border
                },
                mode,
                rotation: 0.0,
                chamfer: [0.0, 0.0],
                tile: [0.0, 0.0],
                warp: [0.0; 4],
            });
            pen = next;
        }
    }

    /// A [`Draw::Text`] or [`Draw::FacedText`] whose `wrap_width` is set:
    /// `text` split into lines by [`crate::font::wrap`], each drawn
    /// exactly as one call to [`Self::push_text`] would, stacked downward
    /// from `y` by the chosen atlas's own line height at `scale` - the same
    /// quantity a real font's `.fnt` carries and menu rows already step by.
    /// `clip` is the same horizontal window [`Self::push_text`] takes, applied to every
    /// line: the track-description panel's width wipe cuts a paragraph mid-glyph.
    ///
    /// [`Draw::Text`]: crate::frontend::Draw::Text
    /// [`Draw::FacedText`]: crate::frontend::Draw::FacedText
    pub fn push_wrapped_text(
        &self,
        quads: &mut Vec<Quad>,
        paragraph: Line<'_>,
        width: f32,
        clip: Option<(f32, f32)>,
    ) {
        let Line {
            slot,
            x,
            y,
            scale,
            color,
            border,
            align,
            text,
        } = paragraph;
        // [`GlyphSlot::Buttons`] with nothing loaded - see [`Self::push_text`]'s
        // own doc; no caller wraps buttons-atlas text today, but the guard
        // costs nothing to keep honest.
        let Some(atlas) = self.atlas_for(slot) else {
            return;
        };
        let scale = self.hud.text_scale(atlas.texel_scale, scale);
        let line_height = atlas.line_height * scale;
        for (index, line) in wrap_pens(atlas, text, scale, width, self.hud.pens())
            .into_iter()
            .enumerate()
        {
            self.push_text(
                quads,
                Line {
                    slot,
                    x,
                    y: y + index as f32 * line_height,
                    scale,
                    color,
                    border,
                    align,
                    text: &line,
                },
                clip,
            );
        }
    }
}

/// The border of a text drawn in one pass in `color`: the face's black rim at the text's alpha.
fn rim_in(color: [f32; 4]) -> [f32; 4] {
    [0.0, 0.0, 0.0, color[3]]
}

/// Cuts a glyph's `rect` and its `uv` together to the window `clip`, so a half-visible glyph
/// samples half its own ink rather than stretching the rest. `false` when none of it is inside.
pub(super) fn clipped(rect: &mut [f32; 4], uv: &mut [f32; 4], clip: Option<(f32, f32)>) -> bool {
    let Some((left, right)) = clip else {
        return true;
    };
    let (glyph_left, glyph_right) = (rect[0], rect[0] + rect[2]);
    if glyph_right <= left || glyph_left >= right {
        return false;
    }
    let (cl, cr) = (glyph_left.max(left), glyph_right.min(right));
    let (from, to) = ((cl - glyph_left) / rect[2], (cr - glyph_left) / rect[2]);
    uv[0] += from * uv[2];
    uv[2] *= to - from;
    rect[0] = cl;
    rect[2] = cr - cl;
    true
}

/// Takes `quads` to `quad * factor + offset`: the transform of a
/// [`crate::frontend::Draw::Magnified`] text, laid out at rest.
pub fn magnify_quads(quads: &mut [Quad], factor: f32, offset: (f32, f32)) {
    for quad in quads {
        let [x, y, w, h] = quad.rect;
        quad.rect = [
            x * factor + offset.0,
            y * factor + offset.1,
            w * factor,
            h * factor,
        ];
    }
}

/// Scales `quads` horizontally by `x_scale` about `anchor`: the second axis of a
/// [`crate::frontend::Draw::Stretched`] text, whose own layout used the vertical scale.
pub fn stretch_quads(quads: &mut [Quad], anchor: f32, x_scale: f32) {
    for quad in quads {
        quad.rect[0] = anchor + (quad.rect[0] - anchor) * x_scale;
        quad.rect[2] *= x_scale;
    }
}

#[cfg(test)]
mod unsnapped_quad_tests {
    use oag_texture::fnt::{Font, Glyph};

    use crate::font::Atlas;
    use crate::frontend::{Align, Draw};
    use crate::prompt::Substitution;
    use crate::quads::{Faces, HudStretch, Quad};

    /// An "I" two texels wide, set at 0.8 units a texel from x 10.3.
    fn lay(hud: HudStretch) -> Vec<Quad> {
        let font = Font {
            kerning: Vec::new(),
            line_height: 8,
            unknown: 0,
            width: 8,
            height: 8,
            palette: vec![[255, 255, 255, 255]; 16],
            indices: vec![1; 64],
            glyphs: vec![Glyph {
                codepoint: u16::from(b'I'),
                width: 2,
                height: 4,
                u0: 0,
                u1: 2,
                v0: 0,
                v1: 4,
                advance: 3,
                bearing: 0,
            }],
        };
        let atlas = Atlas::from_font(&font);
        let faces = Faces {
            atlas: &atlas,
            face_atlas: None,
            face_role: None,
            buttons_atlas: None,
            buttons_role: crate::language::roles::BUTTONS,
            substitution: &Substitution::none(),
            hud,
        };
        let line = Draw::Text {
            x: 10.3,
            y: 20.0,
            scale: 0.8,
            color: [1.0; 4],
            border: None,
            align: Align::Left,
            text: "II".into(),
            wrap_width: None,
        };
        let mut quads = Vec::new();
        faces.push(&mut quads, &line, None);
        quads
    }

    #[test]
    fn the_flag_keeps_a_thin_glyphs_width_on_the_snapped_pen() {
        let snapped = HudStretch {
            snapped_pens: true,
            ..HudStretch::default()
        };
        let sprite = lay(snapped);
        let kept = lay(HudStretch {
            unsnapped_quads: true,
            ..snapped
        });
        let across = |quads: &[Quad]| {
            quads
                .iter()
                .map(|quad| (quad.rect[0], quad.rect[2]))
                .collect::<Vec<_>>()
        };
        // The pen steps 11, 14: a whole unit, then three texels stepped up.
        assert_eq!(across(&sprite), [(11.0, 1.0), (14.0, 1.0)]);
        assert_eq!(across(&kept), [(11.0, 1.6), (14.0, 1.6)]);
    }

    #[test]
    fn the_flag_changes_nothing_without_snapped_pens() {
        let plain = lay(HudStretch::default());
        let flagged = lay(HudStretch {
            unsnapped_quads: true,
            ..HudStretch::default()
        });
        assert_eq!(
            bytemuck::cast_slice::<Quad, u8>(&plain),
            bytemuck::cast_slice::<Quad, u8>(&flagged)
        );
    }
}
