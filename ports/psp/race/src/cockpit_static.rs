//! The static a weapon hit throws over the cockpit view (`oag_fx::cockpit_hit`), drawn as two
//! textured strips over the scene. The run and the view it shows in are the shared camera's.
//!
//! A copy per console: the draw calls are the PSP's GE (sceGu), which neither the other console nor wgpu
//! has. What is drawn and when is shared code (`docs/architecture/console-targets.md`,
//! "Draw code per console").

use core::ffi::c_void;
use core::mem::size_of;

use oag_fx::cockpit_hit::{TEXELS, Vertex};
use oag_raceplay::Race;
use psp::sys::{self, BlendFactor, BlendOp, GuPrimitive, GuState, VertexType};

use crate::flame::{Picture, colour};
use crate::scene::Weight;

#[repr(C)]
struct Corner {
    uv: [f32; 2],
    colour: u32,
    at: [i16; 3],
}

/// The noise, made of the race's own the first time the static shows.
#[derive(Default)]
pub struct Static(Option<Picture>);

impl Static {
    /// Call after what writes depth, before the HUD.
    pub fn draw(&mut self, race: &Race, weight: &mut Weight) {
        let Some(strips) = race.cockpit_hit_strips() else {
            return;
        };
        let Some(noise) = race.cockpit_hit_noise() else {
            return;
        };
        let picture = self
            .0
            .get_or_insert_with(|| Picture::of(noise.width, noise.height, &noise.rgba));
        // SAFETY: inside the frame; the picture outlives the list.
        unsafe {
            sys::sceGuDisable(GuState::DepthTest);
            sys::sceGuDisable(GuState::AlphaTest);
            sys::sceGuEnable(GuState::Blend);
            sys::sceGuBlendFunc(
                BlendOp::Add,
                BlendFactor::SrcAlpha,
                BlendFactor::OneMinusSrcAlpha,
                0,
                0,
            );
            picture.bind();
            for strip in strips.chunks_exact(4) {
                strip_of(strip, weight);
            }
            sys::sceGuEnable(GuState::DepthTest);
        }
    }
}

/// # Safety
///
/// Inside a frame, with the noise bound.
unsafe fn strip_of(strip: &[Vertex], weight: &mut Weight) {
    weight.draws += 1;
    weight.vertices += 4;
    weight.triangles += 2;
    let texels = TEXELS as f32;
    // SAFETY: the block comes from the open list, which outlives the draw.
    unsafe {
        let block = sys::sceGuGetMemory((4 * size_of::<Corner>()) as i32).cast::<Corner>();
        for (i, vertex) in strip.iter().enumerate() {
            let [x, y] = vertex.position;
            block.add(i).write(Corner {
                uv: [vertex.uv[0] * texels, vertex.uv[1] * texels],
                colour: colour(vertex.colour),
                at: [
                    ((x + 1.0) * 240.0) as i16,
                    ((1.0 - y) * 136.0) as i16,
                    0,
                ],
            });
        }
        sys::sceGuDrawArray(
            GuPrimitive::TriangleStrip,
            VertexType::TEXTURE_32BITF
                | VertexType::COLOR_8888
                | VertexType::VERTEX_16BIT
                | VertexType::TRANSFORM_2D,
            4,
            core::ptr::null(),
            block.cast_const().cast::<c_void>(),
        );
    }
}
