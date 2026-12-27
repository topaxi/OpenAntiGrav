//! Each craft's exhaust flare and ribbon and the person's wall sparks: the race's own state
//! and vertices (`n3ds_drive::fx`, `oag_raceplay::craft_fx`), laid once a frame and drawn
//! for each eye.

use std::sync::Arc;

use n3ds_drive::fx::Effects;
use oag_console_pack as pack;
use oag_core::math::{Mat4, Vec3};
use oag_fx::exhaust::{FlareTexture, TrailHead, TrailLaw, TrailVertex};
use oag_fx::psys::{self, Cull};
use oag_mesh::mesh::GpuVertex;
use oag_raceplay::Race;

use crate::gpu;

/// Vertices a frame's effects may take.
const MOST: usize = 12 * 1024;

/// How a list of triangles is weighted against what is behind it.
#[derive(Clone, Copy, PartialEq)]
enum Mix {
    /// Both whole: the ribbon.
    Plus,
    /// By the fragment's alpha, added.
    Add,
    /// By the fragment's alpha, over.
    Over,
}

#[derive(Clone, Copy)]
enum Which {
    Flare,
    Ribbon,
    Spark,
}

struct Run {
    first: usize,
    count: u32,
    which: Which,
    mix: Mix,
}

struct Spark {
    effect: Arc<psys::Effect>,
    texture: gpu::Texture,
    /// The cut's corner on the sheet and its size, in texels.
    corner: [f32; 2],
    size: [f32; 2],
    /// The sheet's sides.
    side: f32,
}

pub struct Flame {
    flare: Option<gpu::Texture>,
    ribbon: Option<gpu::Texture>,
    spark: Option<Spark>,
    ps2: bool,
    /// One is written while the GPU may still read the other.
    buffers: [gpu::Linear; 2],
    indices: gpu::Linear,
    next: usize,
    runs: Vec<Run>,
    bytes: Vec<u8>,
    trail: Vec<TrailVertex>,
    additive: Vec<GpuVertex>,
    over: Vec<GpuVertex>,
}

/// An RGBA8 picture of power-of-two sides, sampled with wrapping coordinates.
fn texture(width: u32, height: u32, rgba: &[u8]) -> Option<gpu::Texture> {
    if !width.is_power_of_two() || !height.is_power_of_two() || width < 8 || height < 8 {
        return None;
    }
    let (wide, high) = (width as usize, height as usize);
    let mut tiled = vec![0; wide * high * 4];
    for y in 0..high {
        for x in 0..wide {
            let inside = (0..3).fold(0, |at, bit| {
                at | ((x >> bit) & 1) << (2 * bit) | ((y >> bit) & 1) << (2 * bit + 1)
            });
            let at = (y / 8 * (wide / 8) + x / 8) * 64 + inside;
            let p = &rgba[(y * wide + x) * 4..][..4];
            tiled[at * 4..][..4].copy_from_slice(&[p[3], p[2], p[1], p[0]]);
        }
    }
    let mut texture = gpu::Texture::flat(width as u16, height as u16, gpu::Texels::Rgba8, &tiled)?;
    texture.repeat();
    Some(texture)
}

impl Flame {
    pub fn new(effects: &Effects) -> Option<Self> {
        let picture =
            |t: &Option<FlareTexture>| t.as_ref().and_then(|t| texture(t.width, t.height, &t.rgba));
        let spark = effects.spark.as_ref().and_then(|s| {
            Some(Spark {
                effect: Arc::clone(&s.effect),
                texture: texture(s.width, s.height, &s.rgba)?,
                corner: s.corner,
                size: [s.width as f32, s.height as f32],
                side: s.side,
            })
        });
        let empty = vec![0; MOST * pack::PICA_VERTEX];
        let indices: Vec<u8> = (0..MOST as u16).flat_map(u16::to_le_bytes).collect();
        Some(Self {
            flare: picture(&effects.flare),
            ribbon: picture(&effects.ribbon),
            spark,
            ps2: effects.ps2_trail,
            buffers: [gpu::Linear::copy_of(&empty)?, gpu::Linear::copy_of(&empty)?],
            indices: gpu::Linear::copy_of(&indices)?,
            next: 0,
            runs: Vec::new(),
            bytes: Vec::with_capacity(empty.len()),
            trail: Vec::new(),
            additive: Vec::new(),
            over: Vec::new(),
        })
    }

    /// Adds triangles of `(position, texture coordinate with the top row at 0, colour)`.
    fn run(
        &mut self,
        which: Which,
        mix: Mix,
        points: impl Iterator<Item = ([f32; 3], [f32; 2], [f32; 4])>,
    ) {
        let first = self.bytes.len() / pack::PICA_VERTEX;
        for (at, [u, v], colour) in points.take((MOST - first) / 3 * 3) {
            // Laid as one block, and the colour without `round`, which is a library call
            // on this processor.
            let mut vertex = [0; pack::PICA_VERTEX];
            for (to, value) in vertex
                .chunks_exact_mut(4)
                .zip([at[0], at[1], at[2], u, 1.0 - v])
            {
                to.copy_from_slice(&value.to_le_bytes());
            }
            vertex[20..].copy_from_slice(&colour.map(|c| (c * 255.0 + 0.5) as u8));
            self.bytes.extend_from_slice(&vertex);
        }
        let count = self.bytes.len() / pack::PICA_VERTEX - first;
        if count > 0 {
            self.runs.push(Run {
                first,
                count: count as u32,
                which,
                mix,
            });
        }
    }

    /// Lays this frame's triangles: the sparks, and the ribbon and flare of each craft in
    /// `seen`. Call once a frame, before drawing either eye.
    pub fn lay(&mut self, race: &Race, view: &Mat4, seen: &[usize]) {
        self.bytes.clear();
        self.runs.clear();
        let right = Vec3::new(view.x_axis.x, view.y_axis.x, view.z_axis.x);
        let up = Vec3::new(view.x_axis.y, view.y_axis.y, view.z_axis.y);
        if let Some(spark) = &self.spark {
            self.additive.clear();
            self.over.clear();
            race.sparks().extend_vertices(
                &mut self.additive,
                &mut self.over,
                &spark.effect,
                right,
                up,
                Cull::default(),
            );
            let (side, corner, size) = (spark.side, spark.corner, spark.size);
            let cut = |v: &GpuVertex| {
                let uv = [0, 1].map(|a| (v.texcoord[a] * side - corner[a]) / size[a]);
                (v.position, uv, v.colour)
            };
            let additive = std::mem::take(&mut self.additive);
            let over = std::mem::take(&mut self.over);
            self.run(Which::Spark, Mix::Add, additive.iter().map(cut));
            self.run(Which::Spark, Mix::Over, over.iter().map(cut));
            (self.additive, self.over) = (additive, over);
        }
        for &slot in seen {
            let Some(nozzle) = race.nozzle_of(slot) else {
                continue;
            };
            let exhaust = race.exhaust_of(slot);
            if self.ribbon.is_some() {
                let mut trail = std::mem::take(&mut self.trail);
                trail.clear();
                let head = TrailHead {
                    position: nozzle,
                    alpha: 1.0,
                };
                let law = TrailLaw::for_ps2(self.ps2);
                exhaust.extend_trail_vertices(&mut trail, Some(head), right, up, law);
                self.run(
                    Which::Ribbon,
                    Mix::Plus,
                    trail.iter().map(|v| (v.position, v.texcoord, v.colour)),
                );
                self.trail = trail;
            }
            if self.flare.is_some() {
                let quad = exhaust.vertices(nozzle, right, up);
                self.run(
                    Which::Flare,
                    Mix::Add,
                    quad.iter().map(|v| (v.position, v.texcoord, v.colour)),
                );
            }
        }
        self.next = 1 - self.next;
        self.buffers[self.next].write(&self.bytes);
    }

    /// The draws and triangles one eye takes, as laid.
    pub fn weight(&self) -> (usize, u32) {
        let triangles = self.runs.iter().map(|run| run.count / 3).sum();
        (self.runs.len(), triangles)
    }

    /// Over everything that writes depth: depth tested, not written. `rows` is the eye's
    /// matrix for world space.
    pub fn draw(&mut self, screen: &mut gpu::Gpu, rows: [[f32; 4]; 4]) {
        if self.runs.is_empty() {
            return;
        }
        screen.matrix(rows);
        screen.unlit();
        for run in &self.runs {
            let texture = match run.which {
                Which::Flare => self.flare.as_mut(),
                Which::Ribbon => self.ribbon.as_mut(),
                Which::Spark => self.spark.as_mut().map(|s| &mut s.texture),
            };
            let material = pack::Material {
                surface: pack::Surface::Lit,
                blend: if run.mix == Mix::Over {
                    pack::Blend::Alpha
                } else {
                    pack::Blend::Additive
                },
                alpha_ref: 0.0,
                glow: 0.0,
            };
            screen.material(&material, false, false);
            if run.mix == Mix::Plus {
                screen.add_whole();
            }
            screen.texture(texture);
            screen.draw(
                &self.buffers[self.next],
                0,
                &self.indices,
                run.first * 2,
                run.count,
                None,
            );
        }
    }
}
