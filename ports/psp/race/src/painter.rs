//! The disc's HUD and the race's screens: `n3ds-drive`'s triangles through the GE, drawn
//! in screen space over the finished picture.

use alloc::vec::Vec;
use core::ffi::c_void;

use n3ds_drive::field::Field;
use n3ds_drive::screens::Overlay;
use n3ds_drive::ui::Screen;
use oag_ui::quads::triangles::{Texture, Vertex};
use psp::sys::{
    self, BlendFactor, BlendOp, GuPrimitive, GuState, MipmapLevel, TextureColorComponent,
    TextureEffect, TextureFilter, TexturePixelFormat, VertexType,
};

use crate::gu;

/// The largest side of a texture. A page up to twice as wide is read through two windows.
const MOST: usize = 512;

#[repr(C, align(16))]
#[derive(Clone, Copy)]
struct Block([u8; 16]);

struct Picture {
    /// Texels a row in memory.
    width: usize,
    height: i32,
    format: TexturePixelFormat,
    texels: Vec<Block>,
}

/// `pixels` of `width` by `height`, `size` bytes each, padded to powers of two.
fn picture(
    width: u32,
    height: u32,
    format: TexturePixelFormat,
    size: usize,
    pixel: impl Fn(usize) -> [u8; 4],
) -> Option<Picture> {
    let (wide, high) = (width.next_power_of_two(), height.next_power_of_two());
    if wide as usize > 2 * MOST || high as usize > MOST {
        return None;
    }
    // A row is a multiple of 16 bytes.
    let wide = if wide as usize > MOST {
        width.next_multiple_of(16 / size as u32)
    } else {
        wide.max(16 / size as u32 * 2)
    };
    let mut texels = vec![Block([0; 16]); (wide * high) as usize * size / 16 + 1];
    let into = texels.as_mut_ptr().cast::<u8>();
    for y in 0..height as usize {
        for x in 0..width as usize {
            let value = pixel(y * width as usize + x);
            // SAFETY: inside the `wide` by `high` picture.
            unsafe {
                core::ptr::copy_nonoverlapping(
                    value.as_ptr(),
                    into.add((y * wide as usize + x) * size),
                    size,
                );
            }
        }
    }
    Some(Picture {
        width: wide as usize,
        height: high as i32,
        format,
        texels,
    })
}

/// A glyph page: the body mask as grey, the silhouette as alpha.
fn glyphs(atlas: &oag_ui::font::Atlas) -> Option<Picture> {
    picture(
        atlas.width,
        atlas.height,
        TexturePixelFormat::Psm4444,
        2,
        |at| {
            let grey = u16::from(atlas.luma[at] >> 4);
            let alpha = u16::from(atlas.coverage[at] >> 4);
            let value = grey | grey << 4 | grey << 8 | alpha << 12;
            let [a, b] = value.to_le_bytes();
            [a, b, 0, 0]
        },
    )
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Corner {
    uv: [f32; 2],
    color: u32,
    at: [f32; 3],
}

fn packed(color: [f32; 4]) -> u32 {
    u32::from_le_bytes(color.map(|c| (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8))
}

pub struct Painter {
    sheet: Picture,
    fonts: [Picture; 4],
    screen: Screen,
}

impl Painter {
    #[inline(never)]
    pub fn new(field: &Field) -> Result<Self, std::string::String> {
        let hud = &field.hud;
        let big = |w, h| format!("a HUD page of {w} by {h} does not fit two windows of {MOST}");
        let sheet = &hud.sheet;
        let sheet = picture(
            sheet.width,
            sheet.height,
            TexturePixelFormat::Psm8888,
            4,
            |at| {
                let p = &sheet.rgba[at * 4..][..4];
                [p[0], p[1], p[2], p[3]]
            },
        )
        .ok_or_else(|| big(sheet.width, sheet.height))?;
        let font = |atlas: &oag_ui::font::Atlas| {
            glyphs(atlas).ok_or_else(|| big(atlas.width, atlas.height))
        };
        let fonts = [
            font(&hud.font)?,
            font(&hud.small_font)?,
            font(&hud.default_font)?,
            font(&hud.skin_font)?,
        ];
        Ok(Self {
            sheet,
            fonts,
            screen: Screen::default(),
        })
    }

    /// The pages' bytes.
    pub fn bytes(&self) -> usize {
        core::iter::once(&self.sheet)
            .chain(&self.fonts)
            .map(|p| p.texels.len() * 16)
            .sum()
    }

    /// The HUD, where `shown`, and `overlay` over it, into the frame being built.
    #[inline(never)]
    /// Returns the vertices handed to the GE.
    pub fn draw(&mut self, field: &Field, shown: bool, overlay: Option<&Overlay>) -> u32 {
        self.screen.clear();
        if shown {
            field.paint_hud(&field.readout(), &mut self.screen);
        }
        if let Some(overlay) = overlay {
            field.paint_over(overlay, &mut self.screen);
        }
        // The layout's grid fitted into the screen, its shapes kept.
        let (wide, high) = field.hud.space.size;
        let scale = (gu::WIDTH as f32 / wide).min(gu::HEIGHT as f32 / high);
        let offset = [
            (gu::WIDTH as f32 - wide * scale) / 2.0,
            (gu::HEIGHT as f32 - high * scale) / 2.0,
        ];
        // SAFETY: state calls inside an open list; the vertices are the list's own memory
        // and the pages were written back.
        unsafe {
            sys::sceGuDisable(GuState::DepthTest);
            sys::sceGuDisable(GuState::CullFace);
            sys::sceGuDisable(GuState::AlphaTest);
            sys::sceGuEnable(GuState::Blend);
            sys::sceGuEnable(GuState::Texture2D);
            let triangles = &self.screen.triangles;
            for (run, &face) in triangles.runs.iter().zip(&self.screen.faces) {
                let sheet = run.texture == Texture::Sheet;
                let page = if sheet {
                    &self.sheet
                } else {
                    &self.fonts[face]
                };
                sys::sceGuTexMode(page.format, 0, 0, 0);
                sys::sceGuTexFilter(TextureFilter::Linear, TextureFilter::Linear);
                sys::sceGuBlendFunc(
                    BlendOp::Add,
                    BlendFactor::SrcAlpha,
                    if run.additive {
                        BlendFactor::Fix
                    } else {
                        BlendFactor::OneMinusSrcAlpha
                    },
                    0,
                    0xff_ffff,
                );
                let vertices = &triangles.vertices[run.vertices.clone()];
                let size = if sheet { 4 } else { 2 };
                let second = |v: &Vertex| page.width > MOST && v.uv[0] > MOST as f32;
                // A glyph's two colours are the draw's own, and so is the window of the
                // page it is read through: a change of any starts another.
                for part in vertices.chunk_by(|a, b| {
                    second(a) == second(b)
                        && (sheet || (a.color == b.color && a.border == b.border))
                }) {
                    let Some(first) = part.first() else { continue };
                    // A glyph's first corner is its left one, so past the line it is all past it.
                    let from = if second(first) { MOST } else { 0 };
                    sys::sceGuTexImage(
                        MipmapLevel::None,
                        (page.width - from).min(MOST).next_power_of_two() as i32,
                        page.height,
                        page.width as i32,
                        page.texels.as_ptr().cast::<u8>().add(from * size).cast(),
                    );
                    sys::sceGuTexFlush();
                    if sheet {
                        sys::sceGuTexFunc(TextureEffect::Modulate, TextureColorComponent::Rgba);
                    } else {
                        sys::sceGuTexEnvColor(packed(first.color));
                        sys::sceGuTexFunc(TextureEffect::Blend, TextureColorComponent::Rgba);
                    }
                    submit(part, |v| Corner {
                        uv: [v.uv[0] - from as f32, v.uv[1]],
                        color: packed(if sheet {
                            v.color
                        } else {
                            [v.border[0], v.border[1], v.border[2], v.color[3]]
                        }),
                        at: [
                            offset[0] + v.at[0] * scale,
                            offset[1] + v.at[1] * scale,
                            0.0,
                        ],
                    });
                }
            }
            sys::sceGuEnable(GuState::DepthTest);
        }
        self.screen.triangles.vertices.len() as u32
    }
}

/// # Safety
///
/// Inside an open list.
unsafe fn submit(vertices: &[Vertex], corner: impl Fn(&Vertex) -> Corner) {
    // SAFETY: the block holds as many corners as are written.
    unsafe {
        let into =
            sys::sceGuGetMemory((vertices.len() * size_of::<Corner>()) as i32).cast::<Corner>();
        for (i, v) in vertices.iter().enumerate() {
            into.add(i).write(corner(v));
        }
        sys::sceGuDrawArray(
            GuPrimitive::Triangles,
            VertexType::TEXTURE_32BITF
                | VertexType::COLOR_8888
                | VertexType::VERTEX_32BITF
                | VertexType::TRANSFORM_2D,
            vertices.len() as i32,
            core::ptr::null(),
            into.cast::<c_void>(),
        );
    }
}
