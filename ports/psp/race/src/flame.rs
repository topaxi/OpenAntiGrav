//! Each craft's exhaust flare and ribbon: the race's own `oag_fx` state and vertices
//! (`oag_raceplay::craft_fx`), handed to the GE with the disc's two textures.

use alloc::vec::Vec;
use core::ffi::c_void;

use glam::{Mat4, Vec3};
use oag_fx::exhaust::{TrailHead, TrailLaw, TrailVertex};
use oag_raceplay::{Race, craft_fx};
use psp::sys::{
    self, BlendFactor, BlendOp, GuPrimitive, GuState, GuTexWrapMode, MatrixMode, MipmapLevel,
    TextureColorComponent, TextureEffect, TextureFilter, TextureLevelMode, TexturePixelFormat,
    VertexType,
};

use crate::gu;
use crate::scene::Weight;

/// A texture on 16 bytes, as the GE reads it.
struct Picture {
    width: i32,
    height: i32,
    texels: Vec<u128>,
}

impl Picture {
    fn of(width: u32, height: u32, rgba: &[u8]) -> Self {
        let mut texels = vec![0_u128; rgba.len().div_ceil(16)];
        // SAFETY: the blocks hold at least `rgba.len()` bytes, and are written back.
        unsafe {
            core::ptr::copy_nonoverlapping(rgba.as_ptr(), texels.as_mut_ptr().cast(), rgba.len());
            sys::sceKernelDcacheWritebackRange(texels.as_ptr().cast(), texels.len() as u32 * 16);
        }
        Self {
            width: width as i32,
            height: height as i32,
            texels,
        }
    }

    /// Inside a frame.
    unsafe fn bind(&self) {
        // SAFETY: the caller's; the texels outlive the list.
        unsafe {
            sys::sceGuEnable(GuState::Texture2D);
            sys::sceGuTexMode(TexturePixelFormat::Psm8888, 0, 0, 0);
            sys::sceGuTexImage(
                MipmapLevel::None,
                self.width,
                self.height,
                self.width,
                self.texels.as_ptr().cast::<c_void>(),
            );
            sys::sceGuTexFunc(TextureEffect::Modulate, TextureColorComponent::Rgba);
            sys::sceGuTexLevelMode(TextureLevelMode::Const, 0.0);
            sys::sceGuTexFilter(TextureFilter::Linear, TextureFilter::Linear);
            sys::sceGuTexWrap(GuTexWrapMode::Repeat, GuTexWrapMode::Repeat);
            sys::sceGuTexScale(1.0, 1.0);
            sys::sceGuTexOffset(0.0, 0.0);
            sys::sceGuTexFlush();
        }
    }
}

#[repr(C)]
struct Point {
    uv: [f32; 2],
    colour: u32,
    at: [f32; 3],
}

fn colour(c: [f32; 4]) -> u32 {
    u32::from_le_bytes(c.map(|c| (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8))
}

/// Triangles in the open list's own memory, added to what is drawn: depth tested, not
/// written.
///
/// # Safety
///
/// Inside a frame, with a texture bound; `source` is how the colour is weighted.
unsafe fn add(source: Option<BlendFactor>, points: impl ExactSizeIterator<Item = Point>) {
    let count = points.len().min(65_535);
    if count == 0 {
        return;
    }
    // SAFETY: the block comes from the open list, which outlives the draw.
    unsafe {
        let block = sys::sceGuGetMemory((count * size_of::<Point>()) as i32).cast::<Point>();
        for (i, point) in points.take(count).enumerate() {
            block.add(i).write(point);
        }
        sys::sceGuDisable(GuState::AlphaTest);
        sys::sceGuDisable(GuState::CullFace);
        sys::sceGuEnable(GuState::Blend);
        match source {
            Some(factor) => sys::sceGuBlendFunc(BlendOp::Add, factor, BlendFactor::Fix, 0, 0xff_ffff),
            None => sys::sceGuBlendFunc(
                BlendOp::Add,
                BlendFactor::Fix,
                BlendFactor::Fix,
                0xff_ffff,
                0xff_ffff,
            ),
        }
        sys::sceGuDepthMask(1);
        sys::sceGuSetMatrix(MatrixMode::Model, &gu::matrix(Mat4::IDENTITY));
        sys::sceGuDrawArray(
            GuPrimitive::Triangles,
            VertexType::TEXTURE_32BITF
                | VertexType::COLOR_8888
                | VertexType::VERTEX_32BITF
                | VertexType::TRANSFORM_3D,
            count as i32,
            core::ptr::null(),
            block.cast_const().cast(),
        );
        sys::sceGuDepthMask(0);
    }
}

pub struct Flame {
    flare: Option<Picture>,
    ribbon: Option<Picture>,
    ps2: bool,
    trail: Vec<TrailVertex>,
}

impl Flame {
    /// The disc's two textures, and each craft's nozzle off its own hull. What does not
    /// load is not drawn, and `report` says so.
    pub fn load(race: &mut Race, teams: &[std::string::String], source: &str) -> Self {
        let mut report = Vec::new();
        let mut flame = Self {
            flare: None,
            ribbon: None,
            ps2: false,
            trail: Vec::new(),
        };
        let Ok(mut disc) = oag_source::title::open_source(source, Vec::new(), Vec::new()) else {
            return flame;
        };
        for (slot, team) in teams.iter().enumerate() {
            let nozzle = disc
                .archives
                .read_name(&format!(r"Data\Ships\{team}\Ship.vex"))
                .ok()
                .and_then(|hull| oag_mesh::locators::engine_flare(&hull))
                .map(|(position, _)| position);
            race.set_nozzle(slot, nozzle);
        }
        let art = craft_fx::exhaust_art(&mut disc.archives, disc.title, &mut report);
        let picture =
            |t: oag_fx::exhaust::FlareTexture| Picture::of(t.width, t.height, &t.rgba);
        flame.flare = art.flare.map(picture);
        flame.ribbon = art.ribbon.map(picture);
        flame.ps2 = art.ps2_trail;
        flame
    }

    /// The textures that loaded.
    pub fn loaded(&self) -> (bool, bool) {
        (self.flare.is_some(), self.ribbon.is_some())
    }

    /// Every craft's, but those `seen` says are out of the picture. Call after what writes
    /// depth.
    pub fn draw(
        &mut self,
        race: &Race,
        view: &Mat4,
        seen: impl Fn(usize, Vec3) -> bool,
        weight: &mut Weight,
    ) {
        let right = Vec3::new(view.x_axis.x, view.y_axis.x, view.z_axis.x);
        let up = Vec3::new(view.x_axis.y, view.y_axis.y, view.z_axis.y);
        for slot in 0..usize::from(race.core.sim.world.ship_count) {
            let Some(nozzle) = race.nozzle_of(slot) else {
                continue;
            };
            if !seen(slot, nozzle) {
                continue;
            }
            let exhaust = race.exhaust_of(slot);
            if let Some(ribbon) = &self.ribbon {
                self.trail.clear();
                let head = TrailHead {
                    position: nozzle,
                    alpha: 1.0,
                };
                let law = TrailLaw::for_ps2(self.ps2);
                exhaust.extend_trail_vertices(&mut self.trail, Some(head), right, up, law);
                weight.draws += u32::from(!self.trail.is_empty());
                weight.vertices += self.trail.len() as u32;
                // SAFETY: inside the frame.
                unsafe {
                    ribbon.bind();
                    add(
                        None,
                        self.trail.iter().map(|v| Point {
                            uv: v.texcoord,
                            colour: colour(v.colour),
                            at: v.position,
                        }),
                    );
                }
            }
            if let Some(flare) = &self.flare {
                let quad = exhaust.vertices(nozzle, right, up);
                weight.draws += 1;
                weight.vertices += quad.len() as u32;
                // SAFETY: inside the frame.
                unsafe {
                    flare.bind();
                    add(
                        Some(BlendFactor::SrcAlpha),
                        quad.iter().map(|v| Point {
                            uv: v.texcoord,
                            colour: colour(v.colour),
                            at: v.position,
                        }),
                    );
                }
            }
        }
    }
}
