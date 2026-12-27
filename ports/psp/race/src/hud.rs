//! A few lines of figures over the picture, drawn by the GE in the debug screen's font. A
//! stand-in: these are not the engine's own HUD.

use alloc::vec::Vec;
use core::ffi::c_void;

use psp::sys::{
    self, BlendFactor, BlendOp, GuPrimitive, GuState, MipmapLevel, TextureColorComponent,
    TextureEffect, TextureFilter, TexturePixelFormat, VertexType,
};

/// The font's 256 glyphs, 16 to a row, as a 16-bit texture.
const SIDE: usize = 128;

pub struct Figures {
    texels: Vec<u128>,
}

#[repr(C)]
struct Corner {
    uv: [u16; 2],
    colour: u32,
    at: [i16; 3],
}

impl Figures {
    pub fn new() -> Self {
        let mut texels = vec![0_u128; SIDE * SIDE * 2 / 16];
        let into = texels.as_mut_ptr().cast::<u16>();
        for (at, &bits) in psp::debug::MSX_FONT.iter().take(256 * 8).enumerate() {
            let (glyph, row) = (at / 8, at % 8);
            for column in 0..8 {
                if bits & (0x80 >> column) != 0 {
                    let y = glyph / 16 * 8 + row;
                    // SAFETY: `y` and the column are inside the texture.
                    unsafe { into.add(y * SIDE + glyph % 16 * 8 + column).write(0xffff) };
                }
            }
        }
        crate::texels::into_blocks(&mut texels, SIDE * 2 / 16);
        // SAFETY: the texture's own bytes.
        unsafe {
            sys::sceKernelDcacheWritebackRange(texels.as_ptr().cast(), (SIDE * SIDE * 2) as u32);
        }
        Self { texels }
    }

    /// `text` at (`x`, `y`) with a shadow, `colour` with red in the low byte. Inside a frame.
    pub fn text(&self, x: usize, y: usize, colour: u32, text: &str) {
        let count = text.len() * 4;
        if count == 0 {
            return;
        }
        // SAFETY: state calls inside an open list; the corners are the list's own memory.
        unsafe {
            let Some(into) = crate::gu::memory(count * size_of::<Corner>()) else {
                return;
            };
            let into = into.cast::<Corner>();
            let layers = [(1, 0xff00_0000), (0, colour)];
            for (layer, (by, colour)) in layers.into_iter().enumerate() {
                for (at, byte) in text.bytes().enumerate() {
                    let uv = [u16::from(byte % 16) * 8, u16::from(byte / 16) * 8];
                    let left = (x + at * 8 + by) as i16;
                    let top = (y + by) as i16;
                    let first = (layer * text.len() + at) * 2;
                    into.add(first).write(Corner {
                        uv,
                        colour,
                        at: [left, top, 0],
                    });
                    into.add(first + 1).write(Corner {
                        uv: [uv[0] + 8, uv[1] + 8],
                        colour,
                        at: [left + 8, top + 8, 0],
                    });
                }
            }
            sys::sceGuDisable(GuState::DepthTest);
            sys::sceGuDisable(GuState::CullFace);
            sys::sceGuDisable(GuState::AlphaTest);
            sys::sceGuEnable(GuState::Blend);
            sys::sceGuBlendFunc(
                BlendOp::Add,
                BlendFactor::SrcAlpha,
                BlendFactor::OneMinusSrcAlpha,
                0,
                0,
            );
            sys::sceGuEnable(GuState::Texture2D);
            sys::sceGuTexMode(TexturePixelFormat::Psm4444, 0, 0, 1);
            sys::sceGuTexFunc(TextureEffect::Modulate, TextureColorComponent::Rgba);
            sys::sceGuTexFilter(TextureFilter::Nearest, TextureFilter::Nearest);
            sys::sceGuTexImage(
                MipmapLevel::None,
                SIDE as i32,
                SIDE as i32,
                SIDE as i32,
                self.texels.as_ptr().cast::<c_void>(),
            );
            sys::sceGuTexFlush();
            sys::sceGuDrawArray(
                GuPrimitive::Sprites,
                VertexType::TEXTURE_16BIT
                    | VertexType::COLOR_8888
                    | VertexType::VERTEX_16BIT
                    | VertexType::TRANSFORM_2D,
                count as i32,
                core::ptr::null(),
                into.cast::<c_void>(),
            );
            sys::sceGuEnable(GuState::DepthTest);
        }
    }
}
