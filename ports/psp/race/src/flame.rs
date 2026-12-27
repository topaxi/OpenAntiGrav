//! Each craft's exhaust flare and ribbon: the race's own `oag_fx` state and vertices
//! (`oag_raceplay::craft_fx`), handed to the GE with the disc's two textures.

use alloc::vec::Vec;
use core::ffi::c_void;

use glam::{Mat4, Vec3};
use oag_fx::exhaust::{Ribbon, TRAIL_FINS, TRAIL_SAMPLES, TrailHead, TrailLaw};
use oag_fx::psys::sprite::SHEET_SIZE;
use oag_fx::psys::{self, Cull};
use oag_mesh::mesh::GpuVertex;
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
        // SAFETY: the blocks hold at least `rgba.len()` bytes.
        unsafe {
            core::ptr::copy_nonoverlapping(rgba.as_ptr(), texels.as_mut_ptr().cast(), rgba.len());
        }
        crate::texels::into_blocks(&mut texels, width as usize * 4 / 16);
        // SAFETY: the texture's own bytes.
        unsafe {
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
            sys::sceGuTexMode(TexturePixelFormat::Psm8888, 0, 0, 1);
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
unsafe fn add(mix: Mix, points: impl ExactSizeIterator<Item = Point>) {
    let count = points.len().min(65_535);
    if count == 0 {
        return;
    }
    // SAFETY: the block comes from the open list, which outlives the draw.
    unsafe {
        let Some(block) = gu::memory(count * size_of::<Point>()) else {
            return;
        };
        let block = block.cast::<Point>();
        for (i, point) in points.take(count).enumerate() {
            block.add(i).write(point);
        }
        blend(mix);
        sys::sceGuDrawArray(
            GuPrimitive::Triangles,
            POINT,
            count as i32,
            core::ptr::null(),
            block.cast_const().cast(),
        );
        sys::sceGuDepthMask(0);
    }
}

/// How the GE reads a [`Point`].
const POINT: VertexType = VertexType::from_bits_truncate(
    VertexType::TEXTURE_32BITF.bits()
        | VertexType::COLOR_8888.bits()
        | VertexType::VERTEX_32BITF.bits()
        | VertexType::TRANSFORM_3D.bits(),
);

/// Inside a frame: the state of a draw in world space that writes no depth.
unsafe fn blend(mix: Mix) {
    // SAFETY: the caller's.
    unsafe {
        sys::sceGuDisable(GuState::AlphaTest);
        sys::sceGuDisable(GuState::CullFace);
        sys::sceGuEnable(GuState::Blend);
        let (from, to, fixed) = match mix {
            Mix::Plus => (BlendFactor::Fix, BlendFactor::Fix, 0xff_ffff),
            Mix::Add => (BlendFactor::SrcAlpha, BlendFactor::Fix, 0),
            Mix::Over => (BlendFactor::SrcAlpha, BlendFactor::OneMinusSrcAlpha, 0),
        };
        sys::sceGuBlendFunc(BlendOp::Add, from, to, fixed, 0xff_ffff);
        sys::sceGuDepthMask(1);
        sys::sceGuSetMatrix(MatrixMode::Model, &gu::matrix(Mat4::IDENTITY));
    }
}

/// The most rings of a layer: the samples, and one more between two ticks.
const RINGS: usize = TRAIL_SAMPLES + 1;
/// The points of a ring, whose last is its first at the texture's other end.
const AROUND: usize = TRAIL_FINS + 1;
const PER_SEGMENT: usize = TRAIL_FINS * 6;

/// A layer's triangles over its rings, in the engine's order.
static SEGMENTS: [u16; (RINGS - 1) * PER_SEGMENT] = {
    let mut indices = [0; (RINGS - 1) * PER_SEGMENT];
    let mut at = 0;
    while at < indices.len() {
        let (segment, corner) = (at / PER_SEGMENT, at % PER_SEGMENT);
        let a = (segment * AROUND + corner / 6) as u16;
        let b = a + AROUND as u16;
        indices[at] = [a, a + 1, b, a + 1, b + 1, b][corner % 6];
        at += 1;
    }
    indices
};

/// One craft's ribbon, its texture bound: each ring once, and [`SEGMENTS`] over them. A layer
/// too dark for its largest colour to reach one in 255 adds nothing and is left out.
///
/// # Safety
///
/// Inside a frame.
unsafe fn add_ribbon(ribbon: &Ribbon, weight: &mut Weight) {
    // SAFETY: the blocks come from the open list, which outlives the draws.
    unsafe {
        blend(Mix::Plus);
        for layer in ribbon.layers() {
            let rings = ribbon.rings(layer);
            let count = rings.len().min(RINGS);
            let bytes = count * AROUND * size_of::<Point>();
            let Some(block) = gu::memory(bytes) else {
                continue;
            };
            let block = block.cast::<Point>();
            let mut lit = 0;
            for (i, ring) in rings.take(count).enumerate() {
                let [r, g, b] = ring.colour;
                let colour = colour([r, g, b, 1.0]);
                lit |= colour & 0xff_ffff;
                for (j, (v, side)) in ring.v.iter().zip(ring.rim).enumerate() {
                    block.add(i * AROUND + j).write(Point {
                        uv: [ring.u, *v],
                        colour,
                        at: side.to_array(),
                    });
                }
            }
            if lit == 0 {
                continue;
            }
            let indices = (count - 1) * PER_SEGMENT;
            weight.draws += 1;
            weight.vertices += indices as u32;
            sys::sceGuDrawArray(
                GuPrimitive::Triangles,
                POINT | VertexType::INDEX_16BIT,
                indices as i32,
                SEGMENTS.as_ptr().cast(),
                block.cast_const().cast(),
            );
        }
        sys::sceGuDepthMask(0);
    }
}

/// How a list of triangles is weighted against what is behind it.
#[derive(Clone, Copy)]
enum Mix {
    /// Both whole: the exhaust ribbon.
    Plus,
    /// By the fragment's alpha, added.
    Add,
    /// By the fragment's alpha, over.
    Over,
}

/// The title's collision spark: its sprites cut out of the effects' 4096 wide sheet, which
/// the GE cannot bind.
struct Spark {
    effect: std::sync::Arc<psys::Effect>,
    sprites: Picture,
    /// The cut's corner on the sheet and its size, in texels.
    corner: [f32; 2],
    size: [f32; 2],
    additive: Vec<GpuVertex>,
    over: Vec<GpuVertex>,
}

impl Spark {
    fn cut(art: &craft_fx::SparkArt) -> Option<Self> {
        let effect = art.spark.clone()?;
        let sheet = art.library.sheet().pixels()?;
        let side = SHEET_SIZE as f32;
        let (mut low, mut high) = ([side; 2], [0.0_f32; 2]);
        for [u0, v0, u1, v1] in effect.emitters.iter().filter_map(|e| e.sheet_rect) {
            low = [low[0].min(u0 * side), low[1].min(v0 * side)];
            high = [high[0].max(u1 * side), high[1].max(v1 * side)];
        }
        let (x, y) = (low[0] as usize, low[1] as usize);
        let width = (high[0] as usize)
            .checked_sub(x)?
            .max(8)
            .next_power_of_two();
        let height = (high[1] as usize)
            .checked_sub(y)?
            .max(8)
            .next_power_of_two();
        if width > 512 || height > 512 {
            return None;
        }
        let row = SHEET_SIZE as usize * 4;
        let mut rgba = vec![0; width * height * 4];
        for line in 0..height {
            let from = (y + line) * row + x * 4;
            let most = (width * 4).min(row - x * 4);
            if let Some(texels) = sheet.get(from..from + most) {
                rgba[line * width * 4..][..most].copy_from_slice(texels);
            }
        }
        Some(Self {
            effect,
            sprites: Picture::of(width as u32, height as u32, &rgba),
            corner: [x as f32, y as f32],
            size: [width as f32, height as f32],
            additive: Vec::new(),
            over: Vec::new(),
        })
    }

    fn draw(&mut self, race: &Race, right: Vec3, up: Vec3, weight: &mut Weight) {
        self.additive.clear();
        self.over.clear();
        race.sparks().extend_vertices(
            &mut self.additive,
            &mut self.over,
            &self.effect,
            right,
            up,
            Cull::default(),
        );
        let side = SHEET_SIZE as f32;
        let (corner, size) = (self.corner, self.size);
        for (list, mix) in [(&self.additive, Mix::Add), (&self.over, Mix::Over)] {
            if list.is_empty() {
                continue;
            }
            weight.draws += 1;
            weight.vertices += list.len() as u32;
            // SAFETY: inside the frame.
            unsafe {
                self.sprites.bind();
                add(
                    mix,
                    list.iter().map(|v| Point {
                        uv: [0, 1].map(|a| (v.texcoord[a] * side - corner[a]) / size[a]),
                        colour: colour(v.colour),
                        at: v.position,
                    }),
                );
            }
        }
    }
}

pub struct Flame {
    spark: Option<Spark>,
    flare: Option<Picture>,
    ribbon: Option<Picture>,
    /// The craft's ribbon being drawn.
    trail: Ribbon,
    ps2: bool,
}

impl Flame {
    /// The disc's two textures, and each craft's nozzle off its own hull. What does not
    /// load is not drawn, and `report` says so.
    pub fn load(
        race: &mut Race,
        teams: &[std::string::String],
        (mode, hulls): (oag_race::Mode, &[Option<std::string::String>]),
        source: &str,
    ) -> Self {
        let mut report = Vec::new();
        let mut flame = Self {
            spark: None,
            flare: None,
            ribbon: None,
            trail: Ribbon::default(),
            ps2: false,
        };
        let Ok(mut disc) = oag_source::title::open_source(source, Vec::new(), Vec::new()) else {
            return flame;
        };
        let entry = |title, slot: usize| {
            let own = hulls.get(slot).and_then(Option::as_deref);
            teams
                .get(slot)
                .map(|team| n3ds_drive::field::hull_entry(title, mode, team, own))
        };
        for slot in 0..teams.len() {
            let nozzle = entry(disc.title, slot)
                .and_then(|entry| disc.archives.read_name(&entry).ok())
                .and_then(|hull| oag_mesh::locators::engine_flare(&hull))
                .map(|(position, _)| position);
            race.set_nozzle(slot, nozzle);
        }
        let player = race.core.player_slot();
        let hull = entry(disc.title, player).and_then(|entry| disc.archives.read_name(&entry).ok());
        if let Some(hull) = hull {
            let art = craft_fx::collision_spark_art(
                &mut disc.archives,
                disc.title,
                n3ds_drive::field::TRACK,
                &mut report,
            );
            flame.spark = Spark::cut(&art);
            if flame.spark.is_some() {
                let locators = oag_mesh::locators::collision_fx_locators(&hull);
                race.set_collision_sparks(art.spark.clone(), locators);
            }
        }
        let art = craft_fx::exhaust_art(&mut disc.archives, disc.title, &mut report);
        let picture = |t: oag_fx::exhaust::FlareTexture| Picture::of(t.width, t.height, &t.rgba);
        flame.flare = art.flare.map(picture);
        flame.ribbon = art.ribbon.map(picture);
        flame.ps2 = art.ps2_trail;
        flame
    }

    /// The textures that loaded.
    pub fn loaded(&self) -> (bool, bool, bool) {
        (
            self.flare.is_some(),
            self.ribbon.is_some(),
            self.spark.is_some(),
        )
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
        if let Some(spark) = &mut self.spark {
            spark.draw(race, right, up, weight);
        }
        for slot in 0..usize::from(race.core.sim.world.ship_count) {
            let Some(nozzle) = race.nozzle_of(slot) else {
                continue;
            };
            if !seen(slot, nozzle) {
                continue;
            }
            let exhaust = race.exhaust_of(slot);
            if let Some(ribbon) = &self.ribbon {
                let head = TrailHead {
                    position: nozzle,
                    alpha: 1.0,
                };
                let law = TrailLaw::for_ps2(self.ps2);
                if exhaust.ribbon_into(&mut self.trail, Some(head), right, up, law) {
                    // SAFETY: inside the frame.
                    unsafe {
                        ribbon.bind();
                        add_ribbon(&self.trail, weight);
                    }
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
                        Mix::Add,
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
