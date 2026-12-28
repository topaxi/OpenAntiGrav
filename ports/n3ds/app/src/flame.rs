//! A race's particles, beams, screen washes and each craft's exhaust flare and ribbon: the
//! race's own state and vertices (`n3ds_drive::fx`, `oag_raceplay::craft_fx`), laid once a
//! frame and drawn for each eye.

use std::sync::Arc;

use n3ds_drive::fx::{Effects, Sheet};
use n3ds_drive::trail;
use oag_console_pack as pack;
use oag_core::math::Vec3;
use oag_fx::exhaust::{FlareTexture, Ribbon, TrailHead, TrailLaw};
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

/// A vertex as the GPU reads it, [`pack::PICA_VERTEX`] bytes.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
struct Vertex {
    at: [f32; 3],
    uv: [f32; 2],
    paint: [u8; 4],
}

const _: () = assert!(size_of::<Vertex>() == pack::PICA_VERTEX);

/// A frame's vertices, written where the GPU reads them.
struct Block<'a> {
    room: &'a mut [Vertex],
    used: usize,
}

impl Block<'_> {
    /// As many of `vertices` as whole triangles have room for.
    fn extend(&mut self, vertices: impl Iterator<Item = Vertex>) {
        let room = &mut self.room[self.used..];
        let most = room.len() / 3 * 3;
        for (to, vertex) in room[..most].iter_mut().zip(vertices) {
            *to = vertex;
            self.used += 1;
        }
    }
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
    type Vertex = Vertex;
    type Paint = [u8; 4];

    fn paint(&self, colour: [f32; 4]) -> [u8; 4] {
        paint(colour)
    }

    fn vertex(&self, at: Vec3, [u, v]: [f32; 2], paint: [u8; 4]) -> Self::Vertex {
        Vertex {
            at: at.to_array(),
            uv: [u, 1.0 - v * self.down],
            paint,
        }
    }
}

/// A colour's four bytes, without `round`, which is a library call on this processor.
fn paint(colour: [f32; 4]) -> [u8; 4] {
    colour.map(|c| (c * 255.0 + 0.5) as u8)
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
    /// `None` only while it is being written.
    buffers: [Option<gpu::Linear>; 2],
    indices: gpu::Linear,
    /// [`trail::TRIANGLES`], for every craft's ribbon.
    ribbon_indices: gpu::Linear,
    next: usize,
    runs: Vec<Run>,
    /// The craft's ribbon being laid.
    trail: Ribbon,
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
        let ribbon_indices: Vec<u8> = trail::TRIANGLES
            .iter()
            .flat_map(|index| index.to_le_bytes())
            .collect();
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
            buffers: [
                Some(gpu::Linear::copy_of(&empty)?),
                Some(gpu::Linear::copy_of(&empty)?),
            ],
            indices: gpu::Linear::copy_of(&indices)?,
            ribbon_indices: gpu::Linear::copy_of(&ribbon_indices)?,
            next: 0,
            runs: Vec::new(),
            trail: Ribbon::default(),
            quads,
        })
    }

    /// Adds triangles of `(position, texture coordinate with the top row at 0, colour)`.
    fn run(
        &mut self,
        block: &mut Block,
        which: Which,
        mix: Mix,
        points: impl Iterator<Item = ([f32; 3], [f32; 2], [f32; 4])>,
    ) {
        let first = block.used;
        block.extend(points.map(|(at, [u, v], colour)| Vertex {
            at,
            uv: [u, 1.0 - v],
            paint: paint(colour),
        }));
        self.ran(block, first, which, mix);
    }

    /// The vertices laid since `first` as one run.
    fn ran(&mut self, block: &Block, first: usize, which: Which, mix: Mix) {
        let count = block.used - first;
        if count > 0 {
            self.runs.push(Run {
                first,
                count: count as u32,
                which,
                mix,
            });
        }
    }

    /// A craft's ribbon, [`Self::trail`]: each corner once, for [`Self::ribbon_indices`].
    fn lay_ribbon(&mut self, block: &mut Block) {
        let first = block.used;
        let layers = self.trail.layers();
        let corners = layers.len() * trail::LAYER_CORNERS;
        let Some(room) = block.room[first..].get_mut(..corners) else {
            return;
        };
        let mut room = room.iter_mut();
        for layer in layers {
            let whole = trail::corners(
                &self.trail,
                layer,
                |[r, g, b]| paint([r, g, b, 1.0]),
                |at, [u, v], paint| {
                    if let Some(to) = room.next() {
                        *to = Vertex {
                            at: at.to_array(),
                            uv: [u, 1.0 - v],
                            paint,
                        };
                    }
                },
            );
            if !whole {
                return;
            }
        }
        block.used += corners;
        self.runs.push(Run {
            first,
            count: (corners / trail::LAYER_CORNERS * trail::LAYER_INDICES) as u32,
            which: Which::Ribbon,
            mix: Mix::Plus,
        });
    }

    /// The particles in sight of `camera`, as far as [`MOST_QUADS`] last.
    fn lay_particles(&mut self, block: &mut Block, race: &Race, camera: &Camera) {
        let Some(mut quads) = self.quads.take() else {
            return;
        };
        let spark = self.spark.as_deref();
        quads.lay(race, camera, spark, (LIST_QUADS, self.psp_strips));
        let mut room = MOST_QUADS;
        for list in quads.lists() {
            let mix = if list.added { Mix::Add } else { Mix::Over };
            let first = block.used;
            block.extend(list.within(&mut room).iter().copied());
            self.ran(block, first, Which::Sheet, mix);
        }
        self.quads = Some(quads);
    }

    /// The LeachBeams' ribbons, one strip, as triangles (`LeachBeam_SubmitStrip`'s blend adds).
    fn lay_beam(&mut self, block: &mut Block, race: &Race, camera: &Camera) {
        if self.beam.is_none() {
            return;
        }
        let strip = race.leach_ribbon_vertices(camera.right(), camera.up());
        let points = strip
            .windows(3)
            .flatten()
            .map(|v| (v.position, v.texcoord, v.colour));
        self.run(block, Which::Beam, Mix::Add, points);
    }

    /// Each Cannon round's bolt streak, then the muzzle flashes, added to what is drawn.
    fn lay_cannon(&mut self, block: &mut Block, race: &Race, camera: &Camera) {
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
                self.run(block, which, Mix::Add, points);
            }
        }
        self.rounds = rounds;
    }

    /// The screen wash of this picture, two triangles over the whole of it.
    fn lay_wash(&mut self, block: &mut Block, race: &Race) {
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
        self.run(block, Which::Wash, Mix::Add, points);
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
        self.runs.clear();
        self.next = 1 - self.next;
        let Some(mut buffer) = self.buffers[self.next].take() else {
            return;
        };
        buffer.fill(|room| {
            let mut block = Block { room, used: 0 };
            self.lay_into(&mut block, race, camera, seen, has_wreck);
            block.used
        });
        self.buffers[self.next] = Some(buffer);
    }

    fn lay_into(
        &mut self,
        block: &mut Block,
        race: &Race,
        camera: &Camera,
        seen: &[usize],
        has_wreck: impl Fn(usize) -> bool,
    ) {
        let (right, up) = (camera.right(), camera.up());
        self.lay_particles(block, race, camera);
        self.lay_beam(block, race, camera);
        self.lay_cannon(block, race, camera);
        for &slot in seen {
            let Some(nozzle) = race.nozzle_of(slot) else {
                continue;
            };
            let exhaust = race.exhaust_of(slot);
            let dressing = race.craft_dressing(slot, has_wreck(slot));
            if dressing.ribbon && self.ribbon.is_some() {
                let head = TrailHead {
                    position: nozzle,
                    alpha: 1.0,
                };
                let law = TrailLaw::for_ps2(self.ps2);
                if exhaust.ribbon_into(&mut self.trail, Some(head), right, up, law) {
                    self.lay_ribbon(block);
                }
            }
            if dressing.flare && self.flare.is_some() {
                let quad = exhaust.vertices(nozzle, right, up);
                self.run(
                    block,
                    Which::Flare,
                    Mix::Add,
                    quad.iter().map(|v| (v.position, v.texcoord, v.colour)),
                );
            }
        }
        self.lay_wash(block, race);
    }

    /// The draws and triangles one eye takes, as laid.
    pub fn weight(&self) -> (usize, u32) {
        let triangles = self.runs.iter().map(|run| run.count / 3).sum();
        (self.runs.len(), triangles)
    }

    /// Over everything that writes depth: depth tested, not written. `rows` is the eye's
    /// matrix for world space.
    pub fn draw(&mut self, screen: &mut gpu::Gpu, rows: [[f32; 4]; 4]) {
        let Some(vertices) = self.buffers[self.next]
            .as_ref()
            .filter(|_| !self.runs.is_empty())
        else {
            return;
        };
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
                screen.draw(vertices, 0, &self.indices, run.first * 2, run.count, None);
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
            // A ribbon's indices count from its own first corner.
            let (from, indices, at) = match run.which {
                Which::Ribbon => (run.first * pack::PICA_VERTEX, &self.ribbon_indices, 0),
                _ => (0, &self.indices, run.first * 2),
            };
            screen.draw(vertices, from, indices, at, run.count, None);
        }
    }
}
