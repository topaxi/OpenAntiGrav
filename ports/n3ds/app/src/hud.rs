//! The disc's HUD on the top screen: `drive/src/ui.rs`'s triangles through citro3d, over
//! the finished picture and at the screen's own depth in both eyes.

use n3ds_drive::field::Field;
use n3ds_drive::screens::Overlay;
use n3ds_drive::ui::Screen;
use oag_console_pack as pack;
use oag_ui::quads::triangles::Texture;

use crate::gpu;

/// Vertices a frame's HUD may take.
const MOST: usize = 6 * 2000;

struct Picture {
    texture: gpu::Texture,
    width: f32,
    height: f32,
}

struct Run {
    first: usize,
    count: u32,
    texture: Texture,
    face: usize,
    additive: bool,
    border: u32,
    /// Vertex colour alone: the glow over the HUD.
    flat: bool,
}

pub struct Hud {
    sheet: Picture,
    fonts: [Picture; 4],
    /// One is written while the GPU may still read the other.
    buffers: [gpu::Linear; 2],
    indices: gpu::Linear,
    next: usize,
    screen: Screen,
    runs: Vec<Run>,
    bytes: Vec<u8>,
}

/// `pixels` of `width` by `height`, `size` bytes each, padded to powers of two and laid in
/// 8x8 tiles.
fn picture(
    width: u32,
    height: u32,
    size: usize,
    texels: gpu::Texels,
    pixel: impl Fn(usize) -> [u8; 4],
) -> Option<Picture> {
    let (wide, high) = (
        width.next_power_of_two().max(8),
        height.next_power_of_two().max(8),
    );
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
    Some(Picture {
        texture: gpu::Texture::flat(wide as u16, high as u16, texels, &tiled)?,
        width: wide as f32,
        height: high as f32,
    })
}

fn bytes_of(color: [f32; 4]) -> [u8; 4] {
    color.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8)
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
        let empty = vec![0; MOST * pack::PICA_VERTEX];
        let indices: Vec<u8> = (0..MOST as u16).flat_map(u16::to_le_bytes).collect();
        Some(Self {
            sheet,
            fonts: [
                font(&hud.font)?,
                font(&hud.small_font)?,
                font(&hud.default_font)?,
                font(&hud.skin_font)?,
            ],
            buffers: [gpu::Linear::copy_of(&empty)?, gpu::Linear::copy_of(&empty)?],
            indices: gpu::Linear::copy_of(&indices)?,
            next: 0,
            screen: Screen::default(),
            runs: Vec::new(),
            bytes: Vec::with_capacity(empty.len()),
        })
    }

    /// Lays this frame's HUD out. Call once a frame, before drawing either eye. `bare` is
    /// the overlay alone, as under the menu.
    pub fn lay(&mut self, field: &Field, overlay: Option<&Overlay>, bare: bool) {
        self.screen.clear();
        self.runs.clear();
        self.bytes.clear();
        // The result table stands in for the HUD.
        let glow = (!bare && field.race.core.results().is_none())
            .then(|| field.paint_hud(&field.readout(), &mut self.screen))
            .flatten()
            .unwrap_or_default();
        if let Some(overlay) = overlay {
            field.paint_over(overlay, &mut self.screen);
        }
        // The layout's grid fitted into the screen, its shapes kept.
        let (grid_wide, grid_high) = field.hud.space.size;
        let scale = (400.0 / grid_wide).min(240.0 / grid_high);
        let (left, top) = (
            (400.0 - grid_wide * scale) / 2.0,
            (240.0 - grid_high * scale) / 2.0,
        );
        let mut first = 0;
        let triangles = &self.screen.triangles;
        for (run, &face) in triangles.runs.iter().zip(&self.screen.faces) {
            let picture = match run.texture {
                Texture::Sheet => &self.sheet,
                _ => &self.fonts[face],
            };
            let vertices = &triangles.vertices[run.vertices.clone()];
            // The outline colour is one per draw: a change of it starts another.
            for part in vertices.chunk_by(|a, b| a.border == b.border) {
                let count = part.len().min(MOST - first) / 3 * 3;
                for vertex in &part[..count] {
                    let at = [left + vertex.at[0] * scale, top + vertex.at[1] * scale, 0.0];
                    let uv = [
                        vertex.uv[0] / picture.width,
                        1.0 - vertex.uv[1] / picture.height,
                    ];
                    for value in at.iter().chain(&uv) {
                        self.bytes.extend_from_slice(&value.to_le_bytes());
                    }
                    self.bytes.extend(bytes_of(vertex.color));
                }
                self.runs.push(Run {
                    first,
                    count: count as u32,
                    texture: run.texture,
                    face,
                    additive: run.additive,
                    border: u32::from_le_bytes(bytes_of(part[0].border)),
                    flat: false,
                });
                first += count;
            }
        }
        let count = glow.len().min(MOST - first) / 3 * 3;
        for corner in &glow[..count] {
            let at = [
                left + corner.at[0] * scale,
                top + corner.at[1] * scale,
                0.0,
                0.0,
                0.0,
            ];
            for value in &at {
                self.bytes.extend_from_slice(&value.to_le_bytes());
            }
            let [r, g, b] = corner.color;
            self.bytes.extend([r, g, b, 0xff]);
        }
        self.runs.push(Run {
            first,
            count: count as u32,
            texture: Texture::Sheet,
            face: 0,
            additive: true,
            border: 0,
            flat: true,
        });
        self.next = 1 - self.next;
        self.buffers[self.next].write(&self.bytes);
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
        for run in &self.runs {
            if run.count == 0 {
                continue;
            }
            screen.over(run.additive);
            match run.texture {
                _ if run.flat => screen.texture(None),
                Texture::Sheet => screen.texture(Some(&mut self.sheet.texture)),
                _ => screen.glyphs(&mut self.fonts[run.face].texture, run.border),
            }
            screen.draw(
                &self.buffers[self.next],
                run.first * pack::PICA_VERTEX,
                &self.indices,
                0,
                run.count,
                None,
            );
        }
    }
}
