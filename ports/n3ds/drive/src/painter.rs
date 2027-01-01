//! The race's HUD and the screens laid over it, as corners in the 3DS's own vertex format,
//! ready for its GPU.

use std::sync::Arc;

use oag_hud::concave::{Bend, bends};
use oag_hud::{Assets, Frame};
use oag_ui::font::Atlas;
use oag_ui::frontend::Draw;
use oag_ui::quads::triangles::Texture;
use oag_ui::quads::{HudStretch, Quad};

use crate::glow::{self, Mesh};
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

    #[must_use]
    pub fn place(&self, at: [f32; 2]) -> [f32; 3] {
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
    /// A band of a sheet cut for [`lay_menu`], by its place in [`Pictures::cuts`].
    Band(usize),
    /// A face by its place in [`Painter::lay`]'s list, and the colour of its outline.
    Glyphs(usize, [u8; 4]),
    /// The corners' colours alone, by the indices [`Painter::lay`] wrote.
    Glow,
}

/// Consecutive vertices drawn alike; for [`Page::Glow`], indices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Run {
    pub page: Page,
    pub additive: bool,
    pub first: usize,
    pub count: usize,
}

/// The face each list is set in, by its place in [`faces`]: the HUD's sprites and its four
/// texts, then the two of a screen laid over it.
pub const FACES: [usize; 7] = [0, 0, 1, 2, 3, 2, 0];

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

/// The pictures `faces` need, and which of them each face reads: a face a layout does not name
/// shares its planes with another, and is kept once.
#[must_use]
pub fn distinct(faces: [&Atlas; 4]) -> (Vec<&Atlas>, [usize; 4]) {
    let mut kept: Vec<&Atlas> = Vec::with_capacity(faces.len());
    let at = faces.map(|face| {
        let same = |other: &&Atlas| Arc::ptr_eq(&other.coverage, &face.coverage);
        kept.iter().position(same).unwrap_or_else(|| {
            kept.push(face);
            kept.len() - 1
        })
    });
    (kept, at)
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
    /// The warp on the draws being written, `None` for a flat one.
    bend: Option<Bend>,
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

impl Corner {
    /// This corner, `at` in the grid.
    fn vertex(&self, fit: Fit, at: [f32; 2]) -> Vertex {
        Vertex {
            at: fit.place(at),
            uv: self.uv,
            color: self.color,
        }
    }
}

/// A draw as it was last laid out. Most of a HUD is the same from one picture to the next.
struct Kept {
    draw: Draw,
    corners: Vec<Corner>,
    /// How many of `corners` each page has.
    parts: Vec<(Page, bool, usize)>,
    copies: Copies,
}

/// How a draw moved by whole units is made of the one kept, to the bit where a layout from
/// there puts it.
enum Copies {
    /// Every corner is at a simple fraction of a unit, so the move is added to it.
    Moved,
    /// Glyphs at a scale like 0.6 are not: their corners are summed again, from the quad's
    /// place, half its size, and the corner's way from its middle.
    Summed(Vec<[[f32; 3]; 2]>),
    /// Laid out like any other draw.
    Not,
}

impl Copies {
    fn of(corners: &[Corner], quads: &[Quad]) -> Self {
        let simple = |at: [f32; 2]| at.iter().all(|v| whole(v * 64.0));
        if corners.iter().all(|corner| simple(corner.at)) {
            return Self::Moved;
        }
        if corners.len() != 6 * quads.len() {
            return Self::Not;
        }
        // The order a quad's triangles have their corners in: across, down.
        let ways = [
            [0.0, 0.0],
            [1.0, 0.0],
            [0.0, 1.0],
            [0.0, 1.0],
            [1.0, 0.0],
            [1.0, 1.0],
        ];
        let sums = quads.iter().flat_map(|quad| {
            ways.map(|way| {
                [0, 1].map(|axis| {
                    let (size, half) = (quad.rect[2 + axis], quad.rect[2 + axis] * 0.5);
                    [quad.rect[axis], half, way[axis] * size - half]
                })
            })
        });
        let sums: Vec<_> = sums.collect();
        let same = sums.iter().zip(corners).all(|(sum, corner)| {
            simple([sum[0][0], sum[1][0]]) && summed(sum, [0.0; 2]) == corner.at
        });
        if same { Self::Summed(sums) } else { Self::Not }
    }
}

fn summed(sum: &[[f32; 3]; 2], by: [f32; 2]) -> [f32; 2] {
    let [x, y] = sum;
    [x[0] + by[0] + x[1] + x[2], y[0] + by[1] + y[1] + y[2]]
}

fn whole(value: f32) -> bool {
    value as i32 as f32 == value
}

fn place(draw: &Draw) -> Option<[f32; 2]> {
    match draw {
        Draw::Sprite { rect, .. }
        | Draw::RotatedSprite { rect, .. }
        | Draw::GradientSprite { rect, .. } => Some([rect[0], rect[1]]),
        Draw::Text { x, y, .. } => Some([*x, *y]),
        _ => None,
    }
}

/// How far `to` stands from `from`, where only its position differs: a boost draws each
/// widget up to ten times over (`oag_hud::boost_smear`).
#[must_use]
pub fn shifted(from: &Draw, to: &Draw) -> Option<[f32; 2]> {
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
            Draw::RotatedSprite {
                rect,
                uv,
                color,
                rotation,
            },
            Draw::RotatedSprite {
                rect: to,
                uv: to_uv,
                color: to_color,
                rotation: to_rotation,
            },
        ) if rect[2..] == to[2..]
            && uv == to_uv
            && color == to_color
            && rotation == to_rotation =>
        {
            ([rect[0], rect[1]], [to[0], to[1]])
        }
        (
            Draw::GradientSprite {
                rect,
                uv,
                left,
                right,
            },
            Draw::GradientSprite {
                rect: to,
                uv: to_uv,
                left: to_left,
                right: to_right,
            },
        ) if rect[2..] == to[2..] && uv == to_uv && left == to_left && right == to_right => {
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
    Some([to_x - x, to_y - y])
}

/// How far `to` is moved from `from` in whole units, where that is all that differs.
fn moved(from: &Draw, to: &Draw) -> Option<[f32; 2]> {
    if !matches!(from, Draw::Sprite { .. } | Draw::Text { .. }) {
        return None;
    }
    let [x, y] = place(from)?;
    let by = shifted(from, to)?;
    [x, y, by[0], by[1]].into_iter().all(whole).then_some(by)
}

/// Lays the HUD out into the GPU's buffer. One is for one race's HUD ([`Assets`]).
#[derive(Default)]
pub struct Painter {
    screen: Screen,
    /// The draws of each list, the copies a boost adds left out.
    kept: [Vec<Kept>; FACES.len()],
    runs: Vec<Run>,
}

impl Painter {
    /// Lays `frame` and `overlay` over it into `into`, with the glow of `frame` over its
    /// texts, and gives back how many vertices were written. `indices` takes the glow's.
    pub fn lay(
        &mut self,
        hud: &Assets,
        frame: &Frame,
        overlay: Option<&Overlay>,
        fit: Fit,
        into: &mut [Vertex],
        indices: &mut [u16],
    ) -> usize {
        self.runs.clear();
        let mut sheet = Sheet {
            fit,
            bend: None,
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
        // The screens laid over the HUD stay flat.
        let bent = [true, true, true, true, true, false, false];
        for (number, (((list, face), kept), bent)) in lists
            .into_iter()
            .zip(FACES)
            .zip(&mut self.kept)
            .zip(bent)
            .enumerate()
        {
            let warp = frame.bend.filter(|_| bent);
            let mut used = 0;
            for (at, draw) in list.iter().enumerate() {
                // The song line's text is cut to its bar; a moved copy would keep the cut's
                // edges, so it is laid out afresh.
                let cut = bent.then(|| frame.cut_of(number, at)).flatten();
                if let Some(last) = kept[..used].last()
                    && cut.is_none()
                    && !matches!(last.copies, Copies::Not)
                    && let Some(by) = moved(&last.draw, draw)
                {
                    sheet.bend = warp.filter(|_| bends(draw));
                    sheet.write(last, by);
                    continue;
                }
                match kept.get_mut(used) {
                    Some(kept) if kept.draw == *draw => {}
                    Some(kept) => {
                        kept.draw.clone_from(draw);
                        kept.lay(&mut self.screen, hud, face, style, cut);
                    }
                    None => {
                        let mut new = Kept {
                            draw: draw.clone(),
                            corners: Vec::new(),
                            parts: Vec::new(),
                            copies: Copies::Not,
                        };
                        new.lay(&mut self.screen, hud, face, style, cut);
                        kept.push(new);
                    }
                }
                sheet.bend = warp.filter(|_| bends(draw));
                sheet.write(&kept[used], [0.0; 2]);
                used += 1;
            }
            kept.truncate(used);
        }
        let mesh = glow::mesh(frame, &hud.sheet, hud.space.size);
        sheet.glow(&mesh, indices);
        sheet.used
    }

    /// What [`Self::lay`] last wrote, in paint order.
    #[must_use]
    pub fn runs(&self) -> &[Run] {
        &self.runs
    }
}

/// Where a sheet is cut: rows `from..to` a band of at most `most` rows, every cut between two
/// pictures. A band ends with its own last picture, so the gutter below it is in no band.
#[must_use]
pub fn cuts(sheet: &oag_hud::sprite::Sheet, most: u32) -> Vec<(u32, u32)> {
    let mut rows: Vec<(u32, u32)> = sheet
        .entries()
        .iter()
        .map(|(_, placed)| (placed.y, placed.y + placed.height))
        .collect();
    rows.sort_unstable();
    let mut bands = Vec::new();
    let (mut top, mut bottom) = (0, 0);
    for (from, to) in rows {
        if to - top > most && from > top {
            bands.push((top, bottom));
            top = from;
        }
        bottom = bottom.max(to);
    }
    bands.push((top, bottom.max(top + 1)));
    bands
}

/// The highest texture the PICA200 takes. A taller face is folded: its rows from
/// `TALLEST - OVERLAP` down stand in a second column.
pub const TALLEST: u32 = 1024;
/// More than a glyph's height, so one is whole in either column.
pub const OVERLAP: u32 = 64;

/// The texture a face of `width` by `height` takes.
#[must_use]
pub fn folded(width: u32, height: u32) -> (u32, u32) {
    if height > TALLEST {
        padded(2 * width, TALLEST)
    } else {
        padded(width, height)
    }
}

/// The pictures [`lay_menu`]'s vertices read.
pub struct Pictures<'a> {
    /// The sheet's size.
    pub sheet: (u32, u32),
    /// Its bands, rows `from..to`, where it is too tall for one texture ([`cuts`]); empty
    /// where it is whole.
    pub cuts: &'a [(u32, u32)],
    /// A band's own width where its texture is not the sheet's, by its place in `cuts`; a
    /// band past the list's end is as wide as the sheet.
    pub widths: &'a [u32],
    /// Each face's size, by the slots of [`crate::shell`].
    pub faces: [(u32, u32); 3],
}

/// The band of `cuts` a triangle is read from: the last that starts above all of it.
fn band_of(cuts: &[(u32, u32)], triangle: &[oag_ui::quads::triangles::Vertex]) -> usize {
    let highest = triangle.iter().map(|v| v.uv[1]).fold(f32::MAX, f32::min);
    cuts.iter()
        .rposition(|&(from, _)| from as f32 <= highest + 0.5)
        .unwrap_or(0)
}

/// A menu's `list` set in `faces`, laid into `into` as the HUD's is. Gives back how many
/// vertices.
pub fn lay_menu(
    screen: &mut Screen,
    list: &[Draw],
    faces: &oag_ui::quads::Faces<'_>,
    pictures: &Pictures<'_>,
    fit: Fit,
    into: &mut [Vertex],
    runs: &mut Vec<Run>,
) -> usize {
    screen.clear();
    screen.set(list, faces, 0);
    lay_screen(screen, 1.0, pictures, fit, into, runs)
}

/// Puts a fill's `triangle` that is thinner than a pixel on the whole pixel its middle lies
/// in: a rule one unit high is less than a row of this screen, and between two rows' centres
/// it draws nothing.
fn thicken(triangle: &mut [Vertex]) {
    for axis in 0..2 {
        let ends = triangle.iter().map(|vertex| vertex.at[axis]);
        let low = ends.clone().fold(f32::MAX, f32::min);
        let high = ends.clone().fold(f32::MIN, f32::max);
        let upright = ends.clone().all(|at| at == low || at == high);
        if !upright || high <= low || high - low >= 1.0 {
            continue;
        }
        let pixel = f32::midpoint(low, high).floor();
        for vertex in &mut *triangle {
            vertex.at[axis] = pixel + f32::from(u8::from(vertex.at[axis] == high));
        }
    }
}

/// [`lay_menu`] of a `screen` laid out before, `alpha` over all its colours.
pub fn lay_screen(
    screen: &Screen,
    alpha: f32,
    pictures: &Pictures<'_>,
    fit: Fit,
    into: &mut [Vertex],
    runs: &mut Vec<Run>,
) -> usize {
    runs.clear();
    let mut sheet = Sheet {
        fit,
        bend: None,
        into,
        used: 0,
        runs,
    };
    for run in &screen.triangles.runs {
        let slot = match run.texture {
            Texture::Sheet => 0,
            Texture::Atlas => 1,
            Texture::Face => 2,
            Texture::Buttons => 3,
        };
        let (width, height) = [
            pictures.sheet,
            pictures.faces[0],
            pictures.faces[1],
            pictures.faces[2],
        ][slot];
        let on_sheet = slot == 0;
        let banded = on_sheet && !pictures.cuts.is_empty();
        let vertices = &screen.triangles.vertices[run.vertices.clone()];
        let parts = vertices.chunks(if banded { 3 } else { vertices.len().max(1) });
        for part in parts.flat_map(|part| part.chunk_by(|a, b| on_sheet || a.border == b.border)) {
            let mut width = width;
            let (page, top, rows) = if banded {
                let band = band_of(pictures.cuts, part);
                let (from, to) = pictures.cuts[band];
                width = pictures.widths.get(band).copied().unwrap_or(width);
                (Page::Band(band), from as f32, to - from)
            } else if on_sheet {
                (Page::Sheet, 0.0, height)
            } else {
                (
                    Page::Glyphs(slot - 1, bytes_of(part[0].border)),
                    0.0,
                    height,
                )
            };
            let (wide, high) = folded(width, rows);
            let (wide, high) = (wide as f32, high as f32);
            let room = sheet.take(page, run.additive, part.len());
            for (into, from) in room.chunks_mut(6).zip(part.chunks(6)) {
                // A glyph's quad goes whole into the column that has all of it.
                let second = !banded
                    && height > TALLEST
                    && from.iter().any(|vertex| vertex.uv[1] > TALLEST as f32);
                let (right, down) = if second {
                    (width as f32, (TALLEST - OVERLAP) as f32)
                } else {
                    (0.0, 0.0)
                };
                for (into, from) in into.iter_mut().zip(from) {
                    // A plain fill reads the sheet's one white texel: its middle, not the edge.
                    let uv = if on_sheet && from.uv == [0.0; 2] {
                        [0.5; 2]
                    } else {
                        from.uv
                    };
                    let [r, g, b, a] = from.color;
                    *into = Vertex {
                        at: fit.place(from.at),
                        uv: [(uv[0] + right) / wide, 1.0 - (uv[1] - top - down) / high],
                        color: bytes_of([r, g, b, a * alpha]),
                    };
                }
                for (into, from) in into.chunks_exact_mut(3).zip(from.chunks_exact(3)) {
                    // A fill reads one texel at every corner.
                    if from.iter().all(|vertex| vertex.uv == from[0].uv) {
                        thicken(into);
                    }
                }
            }
        }
    }
    sheet.used
}

impl Sheet<'_> {
    /// Writes `mesh` over all, its nodes once each and its triangles as numbers of them.
    fn glow(&mut self, mesh: &Mesh, indices: &mut [u16]) {
        let (wide, high) = (mesh.columns.len(), mesh.rows().len());
        let first = self.used;
        if wide * high == 0 || self.into.len() - first < wide * high {
            return;
        }
        self.used += wide * high;
        let fit = self.fit;
        let into = self.into[first..self.used].chunks_exact_mut(wide);
        for (into, (&y, colors)) in into.zip(mesh.rows()) {
            let y = fit.place([0.0, y])[1];
            for ((into, &x), &color) in into.iter_mut().zip(&mesh.columns).zip(colors) {
                *into = Vertex {
                    at: [fit.place([x, 0.0])[0], y, 0.0],
                    uv: [0.0; 2],
                    color,
                };
            }
        }
        let mut quads = indices.as_chunks_mut::<6>().0.iter_mut();
        let room = quads.len();
        let rows = mesh.rows().zip(mesh.rows().skip(1));
        for (row, ((_, above), (_, below))) in rows.enumerate() {
            let colors = above.array_windows().zip(below.array_windows());
            for (at, (above, below)) in colors.enumerate() {
                if *above == [glow::BLACK; 2] && *below == [glow::BLACK; 2] {
                    continue;
                }
                let Some(into) = quads.next() else { break };
                let a = (first + row * wide + at) as u16;
                let d = a + wide as u16;
                *into = [a, a + 1, d + 1, a, d + 1, d];
            }
        }
        self.runs.push(Run {
            page: Page::Glow,
            additive: true,
            first: 0,
            count: 6 * (room - quads.len()),
        });
    }

    /// Writes `kept` moved by `by`.
    fn write(&mut self, kept: &Kept, by: [f32; 2]) {
        let fit = self.fit;
        let bend = self.bend;
        let bent = |[x, y]: [f32; 2]| [x, y + bend.map_or(0.0, |bend| bend.dy(x, y))];
        let mut done = 0;
        for &(page, additive, count) in &kept.parts {
            let corners = &kept.corners[done..done + count];
            let into = self.take(page, additive, count).iter_mut().zip(corners);
            match &kept.copies {
                Copies::Summed(sums) => {
                    for ((into, corner), sum) in into.zip(&sums[done..]) {
                        *into = corner.vertex(fit, bent(summed(sum, by)));
                    }
                }
                _ => {
                    for (into, corner) in into {
                        let at = [corner.at[0] + by[0], corner.at[1] + by[1]];
                        *into = corner.vertex(fit, bent(at));
                    }
                }
            }
            done += count;
        }
    }
}

impl Kept {
    fn lay(
        &mut self,
        screen: &mut Screen,
        hud: &Assets,
        face: usize,
        style: HudStretch,
        cut: Option<(f32, f32)>,
    ) {
        let atlas = faces(hud)[face];
        screen.clear();
        screen.list_within(core::slice::from_ref(&self.draw), atlas, face, style, cut);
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
        self.copies = Copies::of(&self.corners, screen.quads());
    }
}

#[cfg(test)]
mod tests {
    use super::{Atlas, Draw, Fit, Pictures, Screen, Vertex, distinct, lay_menu};

    #[test]
    fn a_face_that_is_a_clone_of_another_is_kept_once() {
        let face = Atlas::build();
        let (copy, other) = (face.clone(), Atlas::build());
        let (kept, at) = distinct([&face, &copy, &other, &face]);
        assert_eq!(kept.len(), 2);
        assert_eq!(at, [0, 0, 1, 0]);
    }

    /// Where a white fill of `rect` on the PSP's grid lands on the 3DS's screen:
    /// left, top, right and bottom.
    fn laid(rect: [f32; 4]) -> [f32; 4] {
        let atlas = Atlas::build();
        let faces = oag_ui::quads::Faces {
            atlas: &atlas,
            face_atlas: None,
            face_role: None,
            buttons_atlas: None,
            buttons_role: "",
            substitution: &oag_ui::prompt::Substitution::default(),
            hud: oag_ui::quads::HudStretch::default(),
        };
        let pictures = Pictures {
            sheet: (64, 64),
            cuts: &[],
            widths: &[],
            faces: [(atlas.width, atlas.height); 3],
        };
        let list = [Draw::GradientFill {
            rect,
            left: [1.0; 4],
            right: [1.0; 4],
        }];
        let mut into = [Vertex::default(); 6];
        let fit = Fit::of((480.0, 272.0), (400.0, 240.0));
        let used = lay_menu(
            &mut Screen::default(),
            &list,
            &faces,
            &pictures,
            fit,
            &mut into,
            &mut Vec::new(),
        );
        assert_eq!(used, 6);
        let end = |axis: usize, pick: fn(f32, f32) -> f32| {
            into.iter().map(|v| v.at[axis]).reduce(pick).expect("six")
        };
        [
            end(0, f32::min),
            end(1, f32::min),
            end(0, f32::max),
            end(1, f32::max),
        ]
    }

    #[test]
    fn a_line_one_unit_high_takes_a_whole_row_of_pixels_wherever_it_stands() {
        for y in 0..272 {
            let [left, top, right, bottom] = laid([50.0, y as f32, 190.0, 1.0]);
            assert!(right - left > 158.0, "its length is its own");
            assert_eq!(bottom - top, 1.0, "at {y}");
            assert_eq!(top.fract(), 0.0, "at {y}");
        }
        let [_, top, _, bottom] = laid([50.0, 33.0, 190.0, 4.0]);
        assert!((bottom - top - 4.0 * 400.0 / 480.0).abs() < 0.001);
    }
}
