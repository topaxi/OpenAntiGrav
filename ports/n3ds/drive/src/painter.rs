//! The race's HUD and the screens laid over it, as corners in the 3DS's own vertex format,
//! ready for its GPU.

use oag_hud::{Assets, Frame};
use oag_ui::font::Atlas;
use oag_ui::frontend::Draw;
use oag_ui::quads::HudStretch;
use oag_ui::quads::triangles::Texture;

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

/// Lays the HUD out into the GPU's buffer.
#[derive(Default)]
pub struct Painter {
    screen: Screen,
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
        for (list, face) in lists.into_iter().zip(FACES) {
            list_into(&mut self.screen, hud, list, face, style, &mut sheet);
        }
        let glow = crate::glow::mesh(frame, &hud.sheet, hud.space.size);
        for (into, corner) in sheet
            .take(Page::Flat, true, glow.len())
            .iter_mut()
            .zip(&glow)
        {
            let [r, g, b] = corner.color;
            *into = Vertex {
                at: fit.place(corner.at),
                uv: [0.0; 2],
                color: [r, g, b, 0xff],
            };
        }
        sheet.used
    }

    /// What [`Self::lay`] last wrote, in paint order.
    #[must_use]
    pub fn runs(&self) -> &[Run] {
        &self.runs
    }
}

fn list_into(
    screen: &mut Screen,
    hud: &Assets,
    list: &[Draw],
    face: usize,
    style: HudStretch,
    sheet: &mut Sheet<'_>,
) {
    let atlas = faces(hud)[face];
    screen.clear();
    screen.list(list, atlas, face, style);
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
            let fit = sheet.fit;
            for (into, vertex) in sheet
                .take(page, run.additive, part.len())
                .iter_mut()
                .zip(part)
            {
                *into = Vertex {
                    at: fit.place(vertex.at),
                    uv: [vertex.uv[0] / wide, 1.0 - vertex.uv[1] / high],
                    color: colors.bytes(vertex.color),
                };
            }
        }
    }
}
