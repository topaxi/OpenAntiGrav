//! The race's HUD and the screens laid over it, as corners in the 3DS's own vertex format,
//! ready for its GPU.

use oag_hud::{Assets, Frame};
use oag_ui::font::Atlas;
use oag_ui::frontend::Draw;
use oag_ui::quads::HudStretch;
use oag_ui::quads::triangles::Texture;

use crate::glow::Mesh;
use crate::screens::Overlay;
use crate::ui::Screen;

/// A vertex as the console's packs have it (`oag_console_pack::PICA_VERTEX`).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Vertex {
    pub at: [f32; 3],
    pub uv: [f32; 2],
    pub color: [u8; 4],
}

/// The layout's grid in the screen's pixels.
#[derive(Debug, Clone, Copy)]
pub struct Fit {
    pub left: f32,
    pub top: f32,
    pub scale: f32,
}

impl Fit {
    /// The whole of `grid` centred in `screen`, its shapes kept.
    #[must_use]
    pub fn of(grid: (f32, f32), screen: (f32, f32)) -> Self {
        let scale = (screen.0 / grid.0).min(screen.1 / grid.1);
        Self {
            left: (screen.0 - grid.0 * scale) / 2.0,
            top: (screen.1 - grid.1 * scale) / 2.0,
            scale,
        }
    }

    fn place(&self, at: [f32; 2]) -> [f32; 3] {
        [
            self.left + at[0] * self.scale,
            self.top + at[1] * self.scale,
            0.0,
        ]
    }
}

/// What a run of triangles is drawn with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Sheet,
    /// A face by its place in [`Painter::lay`]'s list, and the colour of its outline.
    Glyphs(usize, [u8; 4]),
    /// The corners' colours alone.
    Flat,
}

/// Consecutive vertices drawn alike.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Run {
    pub page: Page,
    pub additive: bool,
    pub first: usize,
    pub count: usize,
}

/// The face each list is set in, by its place in [`faces`]: the HUD's sprites and its four
/// texts, then the two of a screen laid over it.
const FACES: [usize; 7] = [0, 0, 1, 2, 3, 2, 0];

/// The HUD's faces in the order [`Page::Glyphs`] numbers them.
#[must_use]
pub fn faces(hud: &Assets) -> [&Atlas; 4] {
    [
        &hud.font,
        &hud.small_font,
        &hud.default_font,
        &hud.skin_font,
    ]
}

/// The sides of the texture a page of `width` by `height` is kept in.
#[must_use]
pub fn padded(width: u32, height: u32) -> (u32, u32) {
    (
        width.next_power_of_two().max(8),
        height.next_power_of_two().max(8),
    )
}

fn bytes_of(color: [f32; 4]) -> [u8; 4] {
    color.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// [`bytes_of`], which costs several calls on this processor, for colours that mostly repeat.
#[derive(Default)]
struct Colors(Option<([f32; 4], [u8; 4])>);

impl Colors {
    fn bytes(&mut self, color: [f32; 4]) -> [u8; 4] {
        match self.0 {
            Some((of, bytes)) if of == color => bytes,
            _ => {
                let bytes = bytes_of(color);
                self.0 = Some((color, bytes));
                bytes
            }
        }
    }
}

/// The triangles written so far.
struct Sheet<'a> {
    fit: Fit,
    into: &'a mut [Vertex],
    used: usize,
    runs: &'a mut Vec<Run>,
}

impl Sheet<'_> {
    /// Room for `count` more vertices, or for the whole triangles that still fit.
    fn take(&mut self, page: Page, additive: bool, count: usize) -> &mut [Vertex] {
        let first = self.used;
        let count = count.min(self.into.len() - first) / 3 * 3;
        self.used += count;
        match self.runs.last_mut() {
            Some(last) if last.page == page && last.additive == additive => last.count += count,
            _ => self.runs.push(Run {
                page,
                additive,
                first,
                count,
            }),
        }
        &mut self.into[first..first + count]
    }
}

/// A corner before it is placed on the screen.
#[derive(Clone, Copy)]
struct Corner {
    /// In the layout's grid, where a draw's copies are moved by whole units.
    at: [f32; 2],
    uv: [f32; 2],
    color: [u8; 4],
}

/// A draw as it was last laid out. Most of a HUD is the same from one picture to the next.
struct Kept {
    draw: Draw,
    corners: Vec<Corner>,
    /// How many of `corners` each page has.
    parts: Vec<(Page, bool, usize)>,
    /// Every corner is at a simple fraction of a unit, so moved by whole units it is exactly
    /// where a layout from there puts it. Text at a scale like 0.6 is not.
    exact: bool,
}

fn whole(value: f32) -> bool {
    value as i32 as f32 == value
}

/// How far `to` is moved from `from`, where that is all that differs: a boost draws each
/// widget up to ten times over (`oag_hud::boost_smear`).
fn moved(from: &Draw, to: &Draw) -> Option<[f32; 2]> {
    let ([x, y], [to_x, to_y]) = match (from, to) {
        (
            Draw::Sprite { rect, uv, color },
            Draw::Sprite {
                rect: to,
                uv: to_uv,
                color: to_color,
            },
        ) if rect[2..] == to[2..] && uv == to_uv && color == to_color => {
            ([rect[0], rect[1]], [to[0], to[1]])
        }
        (
            Draw::Text {
                x,
                y,
                scale,
                color,
                border,
                align,
                text,
                wrap_width,
            },
            Draw::Text {
                x: to_x,
                y: to_y,
                scale: to_scale,
                color: to_color,
                border: to_border,
                align: to_align,
                text: to_text,
                wrap_width: to_wrap,
            },
        ) if (scale, color, border, align, wrap_width)
            == (to_scale, to_color, to_border, to_align, to_wrap)
            && text == to_text =>
        {
            ([*x, *y], [*to_x, *to_y])
        }
        _ => return None,
    };
    let by = [to_x - x, to_y - y];
    [x, y, by[0], by[1]].into_iter().all(whole).then_some(by)
}

/// Lays the HUD out into the GPU's buffer. One is for one race's HUD ([`Assets`]).
#[derive(Default)]
pub struct Painter {
    screen: Screen,
    /// The draws of each list, the copies a boost adds left out where they are exact.
    kept: [Vec<Kept>; FACES.len()],
    runs: Vec<Run>,
}

impl Painter {
    /// Lays `frame` and `overlay` over it into `into`, with the glow of `frame` over its
    /// texts, and gives back how many vertices were written.
    pub fn lay(
        &mut self,
        hud: &Assets,
        frame: &Frame,
        overlay: Option<&Overlay>,
        fit: Fit,
        into: &mut [Vertex],
    ) -> usize {
        self.runs.clear();
        let mut sheet = Sheet {
            fit,
            into,
            used: 0,
            runs: &mut self.runs,
        };
        let mut style = HudStretch::default();
        style.take_hud_text(hud.art);
        let (rows, large): (&[Draw], &[Draw]) =
            overlay.map_or((&[], &[]), |over| (&over.rows, &over.large));
        let lists = [
            &frame.sprites,
            &frame.hud_text,
            &frame.small_text,
            &frame.default_text,
            &frame.skin_text,
            rows,
            large,
        ];
        for ((list, face), kept) in lists.into_iter().zip(FACES).zip(&mut self.kept) {
            let mut used = 0;
            for draw in list {
                if let Some(last) = kept[..used].last().filter(|last| last.exact)
                    && let Some(by) = moved(&last.draw, draw)
                {
                    sheet.write(last, by);
                    continue;
                }
                match kept.get_mut(used) {
                    Some(kept) if kept.draw == *draw => {}
                    Some(kept) => {
                        kept.draw.clone_from(draw);
                        kept.lay(&mut self.screen, hud, face, style);
                    }
                    None => {
                        let mut new = Kept {
                            draw: draw.clone(),
                            corners: Vec::new(),
                            parts: Vec::new(),
                            exact: false,
                        };
                        new.lay(&mut self.screen, hud, face, style);
                        kept.push(new);
                    }
                }
                sheet.write(&kept[used], [0.0; 2]);
                used += 1;
            }
            kept.truncate(used);
        }
        sheet.glow(&crate::glow::mesh(frame, &hud.sheet, hud.space.size));
        sheet.used
    }

    /// What [`Self::lay`] last wrote, in paint order.
    #[must_use]
    pub fn runs(&self) -> &[Run] {
        &self.runs
    }
}

impl Sheet<'_> {
    /// Writes `mesh` over all.
    fn glow(&mut self, mesh: &Mesh) {
        let fit = self.fit;
        let columns: Vec<f32> = mesh
            .columns
            .iter()
            .map(|&x| fit.place([x, 0.0])[0])
            .collect();
        let rows: Vec<f32> = mesh.rows.iter().map(|&y| fit.place([0.0, y])[1]).collect();
        // The most it can come to; what is black is given back.
        let quads = columns.len().saturating_sub(1) * rows.len().saturating_sub(1);
        let into = self.take(Page::Flat, true, 6 * quads);
        let mut into = into.as_chunks_mut::<3>().0.iter_mut();
        mesh.quads(|corners| {
            let [a, b, c, d] = corners.map(|(column, row, [r, g, b])| Vertex {
                at: [columns[column], rows[row], 0.0],
                uv: [0.0; 2],
                color: [r, g, b, 0xff],
            });
            for triangle in [[a, b, c], [a, c, d]] {
                if let Some(into) = into.next() {
                    *into = triangle;
                }
            }
        });
        let unused = 3 * into.len();
        self.used -= unused;
        if let Some(run) = self.runs.last_mut() {
            run.count -= unused;
        }
    }

    /// Writes `kept` moved by `by`.
    fn write(&mut self, kept: &Kept, by: [f32; 2]) {
        let fit = self.fit;
        let mut corners = &kept.corners[..];
        for &(page, additive, count) in &kept.parts {
            let (part, rest) = corners.split_at(count);
            corners = rest;
            for (into, corner) in self.take(page, additive, count).iter_mut().zip(part) {
                *into = Vertex {
                    at: fit.place([corner.at[0] + by[0], corner.at[1] + by[1]]),
                    uv: corner.uv,
                    color: corner.color,
                };
            }
        }
    }
}

impl Kept {
    fn lay(&mut self, screen: &mut Screen, hud: &Assets, face: usize, style: HudStretch) {
        let atlas = faces(hud)[face];
        screen.clear();
        screen.list(core::slice::from_ref(&self.draw), atlas, face, style);
        self.corners.clear();
        self.parts.clear();
        let (mut colors, mut borders) = (Colors::default(), Colors::default());
        for run in &screen.triangles.runs {
            let on_sheet = run.texture == Texture::Sheet;
            let (wide, high) = if on_sheet {
                padded(hud.sheet.width, hud.sheet.height)
            } else {
                padded(atlas.width, atlas.height)
            };
            let (wide, high) = (wide as f32, high as f32);
            let vertices = &screen.triangles.vertices[run.vertices.clone()];
            // The outline colour is one per draw: a change of it starts another.
            for part in vertices.chunk_by(|a, b| on_sheet || a.border == b.border) {
                let page = if on_sheet {
                    Page::Sheet
                } else {
                    Page::Glyphs(face, borders.bytes(part[0].border))
                };
                self.parts.push((page, run.additive, part.len()));
                self.corners.extend(part.iter().map(|vertex| Corner {
                    at: vertex.at,
                    uv: [vertex.uv[0] / wide, 1.0 - vertex.uv[1] / high],
                    color: colors.bytes(vertex.color),
                }));
            }
        }
        let simple = |corner: &Corner| corner.at.iter().all(|v| whole(v * 64.0));
        self.exact = self.corners.iter().all(simple);
    }
}
