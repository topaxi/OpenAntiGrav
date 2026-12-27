//! The static a weapon hit throws over the cockpit view (`oag_fx::cockpit_hit`), drawn as two
//! textured strips at the screen's plane. The run and the view it shows in are the shared camera's.
//!
//! A copy per console: the draw calls are citro3d, which neither the other console nor wgpu
//! has. What is drawn and when is shared code (`docs/architecture/console-targets.md`,
//! "Draw code per console").

use oag_console_pack as pack;
use oag_fx::cockpit_hit::VERTICES;
use oag_raceplay::Race;

use crate::{flame, gpu};

/// Two triangles to each strip's four vertices.
const INDICES: [u16; 12] = [0, 1, 2, 2, 1, 3, 4, 5, 6, 6, 5, 7];

/// The GPU's clip space is turned a quarter: the screen's up is its `x`. Depth is mid range and
/// untested.
const TURNED: [[f32; 4]; 4] = [
    [0.0, 1.0, 0.0, 0.0],
    [-1.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, -0.5],
    [0.0, 0.0, 0.0, 1.0],
];

#[derive(Default)]
pub struct Static {
    /// The noise, made of the race's own the first time the static shows.
    texture: Option<gpu::Texture>,
    /// Two sets, as the flames keep: the GPU may still read the last picture's.
    buffers: [Option<(gpu::Linear, gpu::Linear)>; 2],
    next: usize,
    shown: bool,
}

impl Static {
    /// Lays the strips of this picture, before the frame begins.
    pub fn lay(&mut self, race: &Race) {
        self.shown = false;
        let (Some(strips), Some(noise)) = (race.cockpit_hit_strips(), race.cockpit_hit_noise())
        else {
            return;
        };
        if self.texture.is_none() {
            self.texture = flame::texture(noise.width, noise.height, &noise.rgba);
        }
        self.next ^= 1;
        let buffers = &mut self.buffers[self.next];
        if buffers.is_none() {
            let indices: Vec<u8> = INDICES.iter().flat_map(|i| i.to_le_bytes()).collect();
            *buffers = gpu::Linear::copy_of(&[0; VERTICES * pack::PICA_VERTEX])
                .zip(gpu::Linear::copy_of(&indices));
        }
        let Some((vertices, _)) = buffers else {
            return;
        };
        vertices.fill(|into: &mut [[u8; pack::PICA_VERTEX]]| {
            for (to, from) in into.iter_mut().zip(strips) {
                let [x, y] = from.position;
                let [u, v] = from.uv;
                for (to, value) in to.chunks_exact_mut(4).zip([x, y, 0.0, u, 1.0 - v]) {
                    to.copy_from_slice(&value.to_le_bytes());
                }
                to[20..].copy_from_slice(&from.colour.map(|c| (c * 255.0 + 0.5) as u8));
            }
            VERTICES
        });
        self.shown = self.texture.is_some();
    }

    /// Over all an eye has drawn so far.
    pub fn draw(&mut self, screen: &mut gpu::Gpu) {
        if !self.shown {
            return;
        }
        let Some((vertices, indices)) = &self.buffers[self.next] else {
            return;
        };
        screen.shift(0.0, 0.0);
        screen.unlit();
        screen.matrix(TURNED);
        screen.over(false);
        screen.texture(self.texture.as_mut());
        screen.draw(vertices, 0, indices, 0, INDICES.len() as u32, None);
    }
}
