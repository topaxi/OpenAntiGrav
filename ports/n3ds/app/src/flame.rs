//! A race's particles, beams, screen washes and each craft's exhaust flare and ribbon: the
//! race's own state and vertices (`n3ds_drive::fx`, `oag_raceplay::craft_fx`), laid once a
//! frame and drawn for each eye.

use std::sync::Arc;

use n3ds_drive::fx::{Effects, Sheet};
use oag_console_pack as pack;
use oag_core::math::Vec3;
use oag_fx::exhaust::{FlareTexture, TrailHead, TrailLaw, TrailVertex};
use oag_fx::psys;
use oag_mesh::mesh::GpuVertex;
use oag_raceplay::weapon_fx::placed::{Camera, Corner, Quads};
use oag_raceplay::{Race, cannon_quads};

use crate::gpu;

/// The most quads each list of particles is built to.
const LIST_QUADS: usize = 384;
/// The most quads of particles a picture draws.
const MOST_QUADS: usize = 1024;
/// Vertices a frame's effects may take.
const MOST: usize = 12 * 1024 + MOST_QUADS * 6;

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
    Sheet,
    Beam,
    Bolt,
    Flash,
    /// A colour over the whole screen.
    Wash,
}

struct Run {
    first: usize,
    count: u32,
    which: Which,
    mix: Mix,
}

struct Particles {
    texture: gpu::Texture,
    /// The sheet's side over its rows: the particles' coordinates are of the side.
    down: f32,
}

/// A particle's corner as the GPU reads it, `down` being [`Particles::down`].
#[derive(Debug, Clone, Copy)]
struct SheetCorner {
    down: f32,
}

impl Corner for SheetCorner {
    type Vertex = [u8; pack::PICA_VERTEX];
    type Paint = [u8; 4];

    fn paint(&self, colour: [f32; 4]) -> [u8; 4] {
        paint(colour)
    }

    fn vertex(&self, at: Vec3, [u, v]: [f32; 2], paint: [u8; 4]) -> Self::Vertex {
        laid(at.to_array(), [u, 1.0 - v * self.down], paint)
    }
}

/// A colour's four bytes, without `round`, which is a library call on this processor.
fn paint(colour: [f32; 4]) -> [u8; 4] {
    colour.map(|c| (c * 255.0 + 0.5) as u8)
}

/// One vertex's bytes, laid as one block.
fn laid(at: [f32; 3], uv: [f32; 2], paint: [u8; 4]) -> [u8; pack::PICA_VERTEX] {
    let mut vertex = [0; pack::PICA_VERTEX];
    for (to, value) in vertex
        .chunks_exact_mut(4)
        .zip([at[0], at[1], at[2], uv[0], uv[1]])
    {
        to.copy_from_slice(&value.to_le_bytes());
    }
    vertex[20..].copy_from_slice(&paint);
    vertex
}

pub struct Flame {
    flare: Option<gpu::Texture>,
    ribbon: Option<gpu::Texture>,
    particles: Option<Particles>,
    beam: Option<gpu::Texture>,
    /// The Cannon's bolt and muzzle flash textures, and the quads of this picture's rounds.
    cannon: [Option<gpu::Texture>; 2],
    rounds: [Vec<GpuVertex>; 2],
    spark: Option<Arc<psys::Effect>>,
    psp_strips: bool,
    ps2: bool,
    /// One is written while the GPU may still read the other.
    buffers: [gpu::Linear; 2],
    indices: gpu::Linear,
    next: usize,
    runs: Vec<Run>,
    bytes: Vec<u8>,
    trail: Vec<TrailVertex>,
    /// `None` until there is a sheet for them.
    quads: Option<Quads<SheetCorner>>,
}

/// An RGBA8 picture of power-of-two sides, sampled with wrapping coordinates.
pub(crate) fn texture(width: u32, height: u32, rgba: &[u8]) -> Option<gpu::Texture> {
    let mut texture = clamped_texture(width, height, rgba)?;
    texture.repeat();
    Some(texture)
}

/// [`texture`] whose coordinates stop at its edges.
fn clamped_texture(width: u32, height: u32, rgba: &[u8]) -> Option<gpu::Texture> {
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
    gpu::Texture::flat(width as u16, height as u16, gpu::Texels::Rgba8, &tiled)
}

/// The sheet tiled, or `None` where the GPU has no room for it.
fn particles(sheet: &Sheet) -> Option<Particles> {
    let (wide, high) = (sheet.side as usize, sheet.height as usize);
    let mut tiled = vec![0; wide * high * 2];
    for y in 0..high {
        for x in 0..wide {
            let inside = (0..3).fold(0, |at, bit| {
                at | ((x >> bit) & 1) << (2 * bit) | ((y >> bit) & 1) << (2 * bit + 1)
            });
            let at = (y / 8 * (wide / 8) + x / 8) * 64 + inside;
            tiled[at * 2..][..2].copy_from_slice(&sheet.texels[y * wide + x].to_le_bytes());
        }
    }
    let texture = gpu::Texture::flat(wide as u16, high as u16, gpu::Texels::Rgba4, &tiled)?;
    Some(Particles {
        texture,
        down: sheet.side as f32 / sheet.height as f32,
    })
}

impl Flame {
    pub fn new(effects: &Effects) -> Option<Self> {
        let picture =
            |t: &Option<FlareTexture>| t.as_ref().and_then(|t| texture(t.width, t.height, &t.rgba));
        let empty = vec![0; MOST * pack::PICA_VERTEX];
        let indices: Vec<u8> = (0..MOST as u16).flat_map(u16::to_le_bytes).collect();
        let particles = effects.sheet.as_ref().and_then(particles);
        let quads = particles
            .as_ref()
            .map(|p| Quads::with_room(SheetCorner { down: p.down }, LIST_QUADS));
        Some(Self {
            flare: picture(&effects.flare),
            ribbon: picture(&effects.ribbon),
            particles,
            beam: picture(&effects.beam),
            cannon: effects.cannon.each_ref().map(|t| {
                t.as_ref()
                    .and_then(|t| clamped_texture(t.width, t.height, &t.rgba))
            }),
            rounds: [Vec::new(), Vec::new()],
            spark: effects.spark.clone(),
            psp_strips: effects.psp_strips,
            ps2: effects.ps2_trail,
            buffers: [gpu::Linear::copy_of(&empty)?, gpu::Linear::copy_of(&empty)?],
            indices: gpu::Linear::copy_of(&indices)?,
            next: 0,
            runs: Vec::new(),
            bytes: Vec::with_capacity(empty.len()),
            trail: Vec::new(),
            quads,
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
            self.bytes
                .extend_from_slice(&laid(at, [u, 1.0 - v], paint(colour)));
        }
        self.ran(first, which, mix);
    }

    /// The vertices laid since `first` as one run.
    fn ran(&mut self, first: usize, which: Which, mix: Mix) {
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

    /// The particles in sight of `camera`, as far as [`MOST_QUADS`] last.
    fn lay_particles(&mut self, race: &Race, camera: &Camera) {
        let Some(mut quads) = self.quads.take() else {
            return;
        };
        let spark = self.spark.as_deref();
        quads.lay(race, camera, spark, (LIST_QUADS, self.psp_strips));
        let mut room = MOST_QUADS;
        for list in quads.lists() {
            let mix = if list.added { Mix::Add } else { Mix::Over };
            let first = self.bytes.len() / pack::PICA_VERTEX;
            let vertices = list.within(&mut room);
            let taken = vertices.len().min((MOST - first) / 3 * 3);
            self.bytes
                .extend_from_slice(vertices[..taken].as_flattened());
            self.ran(first, Which::Sheet, mix);
        }
        self.quads = Some(quads);
    }

    /// The LeachBeams' ribbons, one strip, as triangles (`LeachBeam_SubmitStrip`'s blend adds).
    fn lay_beam(&mut self, race: &Race, camera: &Camera) {
        if self.beam.is_none() {
            return;
        }
        let strip = race.leach_ribbon_vertices(camera.right(), camera.up());
        let points = strip
            .windows(3)
            .flatten()
            .map(|v| (v.position, v.texcoord, v.colour));
        self.run(Which::Beam, Mix::Add, points);
    }

    /// Each Cannon round's bolt streak, then the muzzle flashes, added to what is drawn.
    fn lay_cannon(&mut self, race: &Race, camera: &Camera) {
        let mut rounds = std::mem::take(&mut self.rounds);
        let [bolt, flash] = &mut rounds;
        bolt.clear();
        flash.clear();
        let sees = cannon_quads::in_view(camera.cone());
        race.port_cannon_quads(camera.right(), camera.up(), sees, bolt, flash);
        for (at, (which, list)) in [(Which::Bolt, bolt), (Which::Flash, flash)]
            .into_iter()
            .enumerate()
        {
            if self.cannon[at].is_some() {
                let points = list.iter().map(|v| (v.position, v.texcoord, v.colour));
                self.run(which, Mix::Add, points);
            }
        }
        self.rounds = rounds;
    }

    /// The screen wash of this picture, two triangles over the whole of it.
    fn lay_wash(&mut self, race: &Race) {
        let Some(colour) = race.screen_flash_colour() else {
            return;
        };
        // In the screen's own coordinates, at a depth inside the GPU's range, and past its
        // edges: each eye moves what it draws sideways.
        let corners = [
            [-2.0, -2.0],
            [2.0, -2.0],
            [2.0, 2.0],
            [-2.0, -2.0],
            [2.0, 2.0],
            [-2.0, 2.0],
        ];
        let points = corners
            .iter()
            .map(|&[x, y]| ([x, y, -0.5], [0.0, 0.0], colour));
        self.run(Which::Wash, Mix::Add, points);
    }

    /// Lays this frame's triangles: the particles and beams, the ribbon and flare of each
    /// craft in `seen`, and the screen wash. Call once a frame, before drawing either eye.
    pub fn lay(
        &mut self,
        race: &Race,
        camera: &Camera,
        seen: &[usize],
        has_wreck: impl Fn(usize) -> bool,
    ) {
        self.bytes.clear();
        self.runs.clear();
        let (right, up) = (camera.right(), camera.up());
        self.lay_particles(race, camera);
        self.lay_beam(race, camera);
        self.lay_cannon(race, camera);
        for &slot in seen {
            let Some(nozzle) = race.nozzle_of(slot) else {
                continue;
            };
            let exhaust = race.exhaust_of(slot);
            let dressing = race.craft_dressing(slot, has_wreck(slot));
            if dressing.ribbon && self.ribbon.is_some() {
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
            if dressing.flare && self.flare.is_some() {
                let quad = exhaust.vertices(nozzle, right, up);
                self.run(
                    Which::Flare,
                    Mix::Add,
                    quad.iter().map(|v| (v.position, v.texcoord, v.colour)),
                );
            }
        }
        self.lay_wash(race);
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
            if matches!(run.which, Which::Wash) {
                // Last, so no run after it needs the race's matrix back.
                screen.matrix([
                    [1.0, 0.0, 0.0, 0.0],
                    [0.0, 1.0, 0.0, 0.0],
                    [0.0, 0.0, 1.0, 0.0],
                    [0.0, 0.0, 0.0, 1.0],
                ]);
                screen.over(true);
                screen.texture(None);
                screen.draw(
                    &self.buffers[self.next],
                    0,
                    &self.indices,
                    run.first * 2,
                    run.count,
                    None,
                );
                continue;
            }
            let texture = match run.which {
                Which::Flare => self.flare.as_mut(),
                Which::Ribbon => self.ribbon.as_mut(),
                Which::Sheet => self.particles.as_mut().map(|p| &mut p.texture),
                Which::Beam => self.beam.as_mut(),
                Which::Bolt => self.cannon[0].as_mut(),
                Which::Flash => self.cannon[1].as_mut(),
                Which::Wash => None,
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
