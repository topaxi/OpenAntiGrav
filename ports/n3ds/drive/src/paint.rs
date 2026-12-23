//! A HUD or menu draw list as triangles, for a port's own GPU: plain data, no graphics API.
//!
//! **A second, smaller copy of the quad building in `oag-game`'s UI renderer**, which is CPU
//! code inside a `wgpu` crate. It does what Pulse's own screens ask: fills, sprites, and text
//! on whole-pixel pens (`HudArt::raster`). Glow stamps, video, backdrops, the chamfer, the
//! HUD's warp and the other titles' pen laws are left out.

use oag_ui::font::Atlas;
use oag_ui::frontend::{Align, Draw};

/// Which texture a batch samples.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Source {
    /// Vertex colour alone.
    Solid,
    /// The draw list's sprite sheet.
    Sheet,
    /// A glyph atlas, by the caller's number.
    Font(usize),
}

/// A corner: position in the layout's own units, texture coordinate in texels of its source.
#[derive(Debug, Clone, Copy)]
pub struct Point {
    pub at: [f32; 2],
    pub uv: [f32; 2],
    pub color: [f32; 4],
}

/// Triangles that share a texture and a blend, in paint order.
#[derive(Debug)]
pub struct Batch {
    pub source: Source,
    pub additive: bool,
    /// A glyph atlas's outline colour.
    pub border: [f32; 4],
    pub points: Vec<Point>,
}

/// Collects draw lists into batches, keeping their order.
#[derive(Debug, Default)]
pub struct Painter {
    pub batches: Vec<Batch>,
}

impl Painter {
    pub fn clear(&mut self) {
        self.batches.clear();
    }

    /// `list`, its text set in `font` (the atlas numbered `number`).
    pub fn list(&mut self, list: &[Draw], font: &Atlas, number: usize) {
        for draw in list {
            self.draw(draw, font, number);
        }
    }

    fn push(&mut self, source: Source, additive: bool, border: [f32; 4], points: &[Point]) {
        match self.batches.last_mut() {
            Some(last)
                if last.source == source && last.additive == additive && last.border == border =>
            {
                last.points.extend_from_slice(points);
            }
            _ => self.batches.push(Batch {
                source,
                additive,
                border,
                points: points.to_vec(),
            }),
        }
    }

    /// Two triangles over `rect` and `uv` (`[x, y, width, height]`), turned `rotation`
    /// radians clockwise about the middle; the colour runs from `left` to `right`.
    #[allow(clippy::too_many_arguments)]
    fn quad(
        &mut self,
        source: Source,
        additive: bool,
        border: [f32; 4],
        rect: [f32; 4],
        uv: [f32; 4],
        [left, right]: [[f32; 4]; 2],
        rotation: f32,
    ) {
        let [x, y, w, h] = rect;
        let [u, v, uw, vh] = uv;
        let middle = [x + w / 2.0, y + h / 2.0];
        let (sin, cos) = oag_core::math::sin_cos(rotation);
        let corner = |i: f32, j: f32| {
            let (dx, dy) = ((i - 0.5) * w, (j - 0.5) * h);
            Point {
                at: [
                    middle[0] + dx * cos - dy * sin,
                    middle[1] + dx * sin + dy * cos,
                ],
                uv: [u + i * uw, v + j * vh],
                color: if i == 0.0 { left } else { right },
            }
        };
        let [a, b, c, d] = [
            corner(0.0, 0.0),
            corner(1.0, 0.0),
            corner(0.0, 1.0),
            corner(1.0, 1.0),
        ];
        self.push(source, additive, border, &[a, b, c, c, b, d]);
    }

    fn draw(&mut self, draw: &Draw, font: &Atlas, number: usize) {
        const NONE: [f32; 4] = [0.0; 4];
        match draw {
            Draw::Fill { rect, color } | Draw::ChamferedFill { rect, color, .. } => {
                self.quad(Source::Solid, false, NONE, *rect, NONE, [*color; 2], 0.0);
            }
            Draw::GradientFill { rect, left, right } => {
                self.quad(
                    Source::Solid,
                    false,
                    NONE,
                    *rect,
                    NONE,
                    [*left, *right],
                    0.0,
                );
            }
            Draw::GradientSprite {
                rect,
                uv,
                left,
                right,
            } => self.quad(Source::Sheet, false, NONE, *rect, *uv, [*left, *right], 0.0),
            Draw::Sprite { rect, uv, color } => {
                self.quad(Source::Sheet, false, NONE, *rect, *uv, [*color; 2], 0.0);
            }
            Draw::RotatedSprite {
                rect,
                uv,
                color,
                rotation,
            } => self.quad(
                Source::Sheet,
                false,
                NONE,
                *rect,
                *uv,
                [*color; 2],
                *rotation,
            ),
            Draw::BlendedSprite {
                rect,
                uv,
                color,
                rotation,
                blend,
            } => self.quad(
                Source::Sheet,
                matches!(blend, Some(oag_vex::vex::BlendClass::Additive)),
                NONE,
                *rect,
                *uv,
                [*color; 2],
                *rotation,
            ),
            Draw::TiledSprite {
                rect,
                uv,
                repeat,
                color,
            } => {
                // The tile is a patch inside the sheet, so each repeat is its own quad.
                let (across, down) = (repeat[0].max(1.0), repeat[1].max(1.0));
                let [x, y, w, h] = *rect;
                for row in 0..down.ceil() as u32 {
                    for column in 0..across.ceil() as u32 {
                        let (i, j) = (column as f32, row as f32);
                        let (wide, high) = ((across - i).min(1.0), (down - j).min(1.0));
                        let part = [
                            x + i * w / across,
                            y + j * h / down,
                            wide * w / across,
                            high * h / down,
                        ];
                        let texels = [uv[0], uv[1], uv[2] * wide, uv[3] * high];
                        self.quad(Source::Sheet, false, NONE, part, texels, [*color; 2], 0.0);
                    }
                }
            }
            Draw::Triangles(triangles) => {
                let points: Vec<Point> = triangles
                    .iter()
                    .flatten()
                    .map(|c| Point {
                        at: c.at,
                        uv: c.uv,
                        color: [c.color[0], c.color[1], c.color[2], 1.0],
                    })
                    .collect();
                self.push(Source::Sheet, false, NONE, &points);
            }
            Draw::SolidTriangles { triangles, color } => {
                let points: Vec<Point> = triangles
                    .iter()
                    .flatten()
                    .map(|&at| Point {
                        at,
                        uv: [0.0; 2],
                        color: *color,
                    })
                    .collect();
                self.push(Source::Solid, false, NONE, &points);
            }
            Draw::Text {
                x,
                y,
                scale,
                color,
                border,
                align,
                text,
                ..
            }
            | Draw::FacedText {
                x,
                y,
                scale,
                color,
                border,
                align,
                text,
                ..
            } => {
                let border = border.unwrap_or(NONE);
                self.text(
                    font,
                    number,
                    [*x, *y],
                    *scale,
                    [*color, border],
                    *align,
                    text,
                );
            }
            Draw::Stretched { x_scale, text } => {
                let from = self.batches.len();
                let held = self.batches.last().map_or(0, |b| b.points.len());
                self.draw(text, font, number);
                let anchor = anchor_of(text).0;
                self.moved(from, held, |at| {
                    [anchor + (at[0] - anchor) * x_scale, at[1]]
                });
            }
            Draw::Magnified {
                factor,
                offset,
                text,
            } => {
                let from = self.batches.len();
                let held = self.batches.last().map_or(0, |b| b.points.len());
                self.draw(text, font, number);
                self.moved(from, held, |at| {
                    [at[0] * factor + offset.0, at[1] * factor + offset.1]
                });
            }
            _ => {}
        }
    }

    /// Moves the points added since there were `from` batches, the last holding `held`.
    fn moved(&mut self, from: usize, held: usize, law: impl Fn([f32; 2]) -> [f32; 2]) {
        for (i, batch) in self.batches.iter_mut().enumerate() {
            let first = match i + 1 {
                n if n < from => continue,
                n if n == from => held,
                _ => 0,
            };
            for point in batch.points.iter_mut().skip(first) {
                point.at = law(point.at);
            }
        }
    }

    /// One line on whole-pixel pens, as `oag-game`'s `push_text` lays a `raster` HUD out.
    #[allow(clippy::too_many_arguments)]
    fn text(
        &mut self,
        font: &Atlas,
        number: usize,
        [x, y]: [f32; 2],
        scale: f32,
        [color, border]: [[f32; 4]; 2],
        align: Align,
        text: &str,
    ) {
        let texel = font.texel_scale;
        let step = |cell: &oag_ui::font::Cell| (cell.advance * scale * texel).round();
        let cells = || text.chars().filter_map(|c| font.cell(c));
        let width: f32 = cells().map(|c| step(&c)).sum();
        // Right-aligned text ends on its last glyph's ink (`docs/ui/hud.md`).
        let trailing = if align == Align::Right {
            text.chars()
                .next_back()
                .and_then(|c| font.cell(c))
                .map_or(0.0, |c| {
                    (step(&c) - c.width as f32 * scale * texel).max(0.0)
                })
        } else {
            0.0
        };
        let mut pen = match align {
            Align::Left => x,
            Align::Centre => x - width / 2.0,
            Align::Right => x - width + trailing,
        };
        for cell in cells() {
            let (mut rect, mut uv) = font.glyph_quad(&cell, pen, y, scale);
            // The box grown half a pixel each side, its texels half a texel to match.
            for quad in [&mut rect, &mut uv] {
                quad[0] -= 0.5;
                quad[1] -= 0.5;
                quad[2] += 1.0;
                quad[3] += 1.0;
            }
            self.quad(
                Source::Font(number),
                false,
                border,
                rect,
                uv,
                [color; 2],
                0.0,
            );
            pen += step(&cell);
        }
    }
}

fn anchor_of(draw: &Draw) -> (f32, f32) {
    match draw {
        Draw::Text { x, y, .. } | Draw::FacedText { x, y, .. } => (*x, *y),
        _ => (0.0, 0.0),
    }
}
