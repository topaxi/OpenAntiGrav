//! The disc's HUD on the top screen: `drive/src/painter.rs`'s triangles through citro3d, over
//! the finished picture and at the screen's own depth in both eyes.

use n3ds_drive::field::Field;
use n3ds_drive::painter::{self, Fit, Page, Painter, Vertex, padded};
use n3ds_drive::screens::Overlay;
use oag_console_pack as pack;

use crate::gpu;

/// Vertices a frame's HUD may take.
const MOST: usize = 6 * 2000;
/// Vertices the lock brackets may take: nine pieces at most.
const MOST_SIGHT: usize = 6 * 16;
const _: () = assert!(size_of::<Vertex>() == pack::PICA_VERTEX);

pub struct Hud {
    sheet: gpu::Texture,
    /// The glyph pages, one for each plane a face shares.
    pages: Vec<gpu::Texture>,
    /// The page of each of the four faces.
    fonts: [usize; 4],
    /// One is written while the GPU may still read the other.
    buffers: [gpu::Linear; 2],
    indices: gpu::Linear,
    /// The glow's, for each of `buffers`.
    glow: [gpu::Linear; 2],
    next: usize,
    painter: Painter,
    /// The lock brackets, apart from the rest: drawn at the marked craft's depth.
    sight: Painter,
    sight_buffers: [gpu::Linear; 2],
}

/// `pixels` of `width` by `height`, `size` bytes each, padded to powers of two and laid in
/// 8x8 tiles.
pub(crate) fn picture(
    width: u32,
    height: u32,
    size: usize,
    texels: gpu::Texels,
    pixel: impl Fn(usize) -> [u8; 4],
) -> Option<gpu::Texture> {
    let (wide, high) = padded(width, height);
    let mut tiled = vec![0; (wide * high) as usize * size];
    for y in 0..height as usize {
        for x in 0..width as usize {
            let inside = (0..3).fold(0, |at, bit| {
                at | ((x >> bit) & 1) << (2 * bit) | ((y >> bit) & 1) << (2 * bit + 1)
            });
            let at = (y / 8 * (wide as usize / 8) + x / 8) * 64 + inside;
            tiled[at * size..][..size].copy_from_slice(&pixel(y * width as usize + x)[..size]);
        }
    }
    gpu::Texture::flat(wide as u16, high as u16, texels, &tiled)
}

impl Hud {
    pub fn new(field: &Field) -> Option<Self> {
        let hud = &field.hud;
        let sheet = &hud.sheet;
        let sheet = picture(sheet.width, sheet.height, 4, gpu::Texels::Rgba8, |at| {
            let p = &sheet.rgba[at * 4..][..4];
            [p[3], p[2], p[1], p[0]]
        })?;
        let font = |atlas: &oag_ui::font::Atlas| {
            picture(atlas.width, atlas.height, 2, gpu::Texels::La8, |at| {
                [atlas.coverage[at], atlas.luma[at], 0, 0]
            })
        };
        let (distinct, fonts) = painter::distinct(painter::faces(hud));
        let pages = distinct.into_iter().map(font).collect::<Option<Vec<_>>>()?;
        let empty = vec![0; MOST * pack::PICA_VERTEX];
        let indices: Vec<u8> = (0..MOST as u16).flat_map(u16::to_le_bytes).collect();
        Some(Self {
            sheet,
            pages,
            fonts,
            buffers: [gpu::Linear::copy_of(&empty)?, gpu::Linear::copy_of(&empty)?],
            indices: gpu::Linear::copy_of(&indices)?,
            glow: [
                gpu::Linear::copy_of(&indices)?,
                gpu::Linear::copy_of(&indices)?,
            ],
            next: 0,
            painter: Painter::default(),
            sight: Painter::default(),
            sight_buffers: [
                gpu::Linear::copy_of(&empty[..MOST_SIGHT * pack::PICA_VERTEX])?,
                gpu::Linear::copy_of(&empty[..MOST_SIGHT * pack::PICA_VERTEX])?,
            ],
        })
    }

    /// Lays this frame's HUD out. Call once a frame, before drawing either eye. `bare` is
    /// the overlay alone, as under the menu.
    pub fn lay(&mut self, field: &Field, overlay: Option<&Overlay>, bare: bool) {
        // The result table stands in for the HUD.
        let (frame, sight) = (!bare && field.race.core.results().is_none())
            .then(|| field.hud_frame_and_sight())
            .flatten()
            .unwrap_or_default();
        let fit = Fit::of(field.hud.space.size, (400.0, 240.0));
        self.next = 1 - self.next;
        let painter = &mut self.painter;
        self.glow[self.next].fill(|indices: &mut [u16]| {
            self.buffers[self.next].fill(|into: &mut [Vertex]| {
                painter.lay(&field.hud, &frame, overlay, fit, into, indices)
            });
            let glow = painter.runs().last().filter(|run| run.page == Page::Glow);
            glow.map_or(0, |run| run.count)
        });
        let sight = oag_hud::Frame {
            sprites: sight,
            ..Default::default()
        };
        self.sight_buffers[self.next].fill(|into: &mut [Vertex]| {
            self.sight.lay(&field.hud, &sight, None, fit, into, &mut [])
        });
    }

    /// The lock brackets, `depth` in front of the camera: the eye's shift as it stands moves
    /// them, so the same words draw both eyes. Call before anything sets the shift anew.
    pub fn draw_sight(&mut self, screen: &mut gpu::Gpu, depth: f32) {
        if self.sight.runs().is_empty() {
            return;
        }
        // The screen's matrix, every row times the depth: the same place, and the eye's
        // shift is per_w times it plus the rest.
        screen.matrix([
            [0.0, -depth / 120.0, 0.0, depth],
            [-depth / 200.0, 0.0, 0.0, depth],
            [0.0, 0.0, 0.0, -0.5 * depth],
            [0.0, 0.0, 0.0, depth],
        ]);
        for run in self.sight.runs() {
            if run.count == 0 || run.page != Page::Sheet {
                continue;
            }
            screen.over(run.additive);
            screen.texture(Some(&mut self.sheet));
            let first = run.first * pack::PICA_VERTEX;
            let vertices = &self.sight_buffers[self.next];
            screen.draw(vertices, first, &self.indices, 0, run.count as u32, None);
        }
    }

    /// Over everything an eye has drawn.
    pub fn draw(&mut self, screen: &mut gpu::Gpu) {
        // Screen pixels, from the top left, into the turned clip space.
        // At the screen's own depth: nothing of an eye's.
        screen.shift(0.0, 0.0);
        screen.matrix([
            [0.0, -1.0 / 120.0, 0.0, 1.0],
            [-1.0 / 200.0, 0.0, 0.0, 1.0],
            [0.0, 0.0, 0.0, -0.5],
            [0.0, 0.0, 0.0, 1.0],
        ]);
        for run in self.painter.runs() {
            if run.count == 0 {
                continue;
            }
            screen.over(run.additive);
            match run.page {
                Page::Glow => screen.texture(None),
                // The HUD's sheet is not cut.
                Page::Band(_) => continue,
                Page::Sheet => screen.texture(Some(&mut self.sheet)),
                Page::Glyphs(face, border) => {
                    screen.glyphs(
                        &mut self.pages[self.fonts[face]],
                        u32::from_le_bytes(border),
                    );
                }
            }
            let (first, indices) = match run.page {
                Page::Glow => (0, &self.glow[self.next]),
                _ => (run.first, &self.indices),
            };
            let first = first * pack::PICA_VERTEX;
            let vertices = &self.buffers[self.next];
            screen.draw(vertices, first, indices, 0, run.count as u32, None);
        }
    }
}
