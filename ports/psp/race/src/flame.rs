//! Each craft's exhaust flare and ribbon: the race's own `oag_fx` state and vertices
//! (`oag_raceplay::craft_fx`), handed to the GE with the disc's two textures; and the race's
//! particles ([`crate::effects`]), loaded with them.

use alloc::vec::Vec;
use core::ffi::c_void;

use glam::{Mat4, Vec3};
use oag_fx::exhaust::{Ribbon, TRAIL_FINS, TRAIL_SAMPLES, TrailHead, TrailLaw};
use oag_raceplay::{Race, craft_fx};
use psp::sys::{
    self, BlendFactor, BlendOp, GuPrimitive, GuState, GuTexWrapMode, MatrixMode, MipmapLevel,
    TextureColorComponent, TextureEffect, TextureFilter, TextureLevelMode, TexturePixelFormat,
    VertexType,
};

use crate::effects;
use crate::gu;
use crate::scene::Weight;

/// The effects the PSP holds at once, each 33 KB of particle pool: a normal race was seen at
/// 16 and a wreck holds some 20, the desktop's 64 take 2.1 MB (`ports/psp/README.md`,
/// "Memory"). Past it a play recycles another instance and never waits.
const INSTANCES: usize = 40;

/// A texture on 16 bytes, as the GE reads it.
pub(crate) struct Picture {
    format: TexturePixelFormat,
    width: i32,
    height: i32,
    texels: Vec<u128>,
}

impl Picture {
    pub(crate) fn of(width: u32, height: u32, rgba: &[u8]) -> Self {
        let mut texels = vec![0_u128; rgba.len().div_ceil(16)];
        // SAFETY: the blocks hold at least `rgba.len()` bytes.
        unsafe {
            core::ptr::copy_nonoverlapping(rgba.as_ptr(), texels.as_mut_ptr().cast(), rgba.len());
        }
        Self::upload(TexturePixelFormat::Psm8888, width, height, texels)
    }

    /// RGBA8888 texels kept as four bits a channel, half the memory and the bus.
    pub(crate) fn of_4444(width: u32, height: u32, rgba: &[u8]) -> Self {
        // Rows past `rgba`'s are transparent.
        let mut texels = vec![0_u128; (width * height * 2 / 16) as usize];
        for (i, texel) in rgba.chunks_exact(4).enumerate() {
            let nibble = |byte: u8| u16::from(byte >> 4);
            let packed = nibble(texel[0])
                | nibble(texel[1]) << 4
                | nibble(texel[2]) << 8
                | nibble(texel[3]) << 12;
            // SAFETY: the blocks hold two bytes a texel.
            unsafe { texels.as_mut_ptr().cast::<u16>().add(i).write(packed) };
        }
        Self::upload(TexturePixelFormat::Psm4444, width, height, texels)
    }

    pub(crate) fn height(&self) -> u32 {
        self.height as u32
    }

    fn upload(format: TexturePixelFormat, width: u32, height: u32, mut texels: Vec<u128>) -> Self {
        let bytes = if matches!(format, TexturePixelFormat::Psm8888) {
            4
        } else {
            2
        };
        crate::texels::into_blocks(&mut texels, width as usize * bytes / 16);
        // SAFETY: the texture's own bytes.
        unsafe {
            sys::sceKernelDcacheWritebackRange(texels.as_ptr().cast(), texels.len() as u32 * 16);
        }
        Self {
            format,
            width: width as i32,
            height: height as i32,
            texels,
        }
    }

    /// Inside a frame.
    pub(crate) unsafe fn bind(&self) {
        // SAFETY: the caller's; the texels outlive the list.
        unsafe {
            sys::sceGuEnable(GuState::Texture2D);
            sys::sceGuTexMode(self.format, 0, 0, 1);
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
pub(crate) struct Point {
    pub(crate) uv: [f32; 2],
    pub(crate) colour: u32,
    pub(crate) at: [f32; 3],
}

pub(crate) fn colour(c: [f32; 4]) -> u32 {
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
    // SAFETY: the caller's; the fill writes `count` points.
    unsafe {
        add_with(mix, count, |block| {
            for (i, point) in points.take(count).enumerate() {
                block.add(i).write(point);
            }
        });
    }
}

/// [`add`] with the `count` points written straight into the list by `fill`.
///
/// # Safety
///
/// As [`add`]; `fill` writes every one of the `count` points it is handed.
pub(crate) unsafe fn add_with(mix: Mix, count: usize, fill: impl FnOnce(*mut Point)) {
    // SAFETY: the caller's.
    unsafe { add_as(GuPrimitive::Triangles, mix, count, fill) }
}

/// [`add_with`] for another primitive.
///
/// # Safety
///
/// As [`add_with`].
pub(crate) unsafe fn add_as(
    primitive: GuPrimitive,
    mix: Mix,
    count: usize,
    fill: impl FnOnce(*mut Point),
) {
    if count == 0 {
        return;
    }
    // SAFETY: the block comes from the open list, which outlives the draw.
    unsafe {
        let Some(block) = gu::memory(count * size_of::<Point>()) else {
            return;
        };
        fill(block.cast::<Point>());
        blend(mix);
        sys::sceGuDrawArray(
            primitive,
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
pub(crate) enum Mix {
    /// Both whole: the exhaust ribbon.
    Plus,
    /// By the fragment's alpha, added.
    Add,
    /// By the fragment's alpha, over.
    Over,
}

pub struct Flame {
    /// The race's particles, `None` where their sprites did not load.
    effects: Option<effects::Effects>,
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
        weapons: bool,
        source: &str,
        report: &mut crate::report::Report,
    ) -> Self {
        let mut said = Vec::new();
        let mut flame = Self {
            effects: None,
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
        // Pulse's alone: Pure's effects leave its large circuits under the memory a race
        // needs (`ports/psp/README.md`, "Memory"), so its races show the wall sparks.
        let weapons = weapons && disc.title.name == oag_pulse::TITLE.name;
        let player = race.core.player_slot();
        let hull = entry(disc.title, player).and_then(|entry| disc.archives.read_name(&entry).ok());
        if let Some(hull) = hull {
            let art = craft_fx::console_art(
                &mut disc.archives,
                disc.title,
                n3ds_drive::field::TRACK,
                (mode, weapons),
                effects::SIDE,
                &mut said,
            );
            let blasts =
                weapons.then(|| effects::Blasts::load(&mut disc.archives, disc.title, &mut said));
            let shields = weapons.then(|| {
                let own = hulls.get(player).and_then(Option::as_deref);
                effects::Shields::load(&mut disc.archives, disc.title, teams, own, &mut said)
            });
            flame.effects = effects::Effects::new(&art, blasts, shields);
            if weapons
                && let Some(effects) = &mut flame.effects
                && let Some(texture) = craft_fx::leach_beam_art(&mut disc.archives, &mut said)
            {
                effects.set_beam(texture);
            }
            if flame.effects.is_some() {
                let locators = oag_mesh::locators::collision_fx_locators(&hull);
                race.set_collision_sparks(art.spark.clone(), locators);
                if weapons {
                    race.set_weapon_effects(disc.title, &art.library, INSTANCES);
                    race.set_screen_flash(disc.title, disc.archives.layout.platform);
                    let anchors: Vec<_> = (0..teams.len())
                        .map(|slot| {
                            entry(disc.title, slot)
                                .and_then(|entry| disc.archives.read_name(&entry).ok())
                                .map(|hull| oag_mesh::locators::collision_fx_locators(&hull))
                                .unwrap_or_default()
                        })
                        .collect();
                    // The hit and contact sparks' gates, and the cue each raises.
                    race.set_hull_locators(
                        disc.title,
                        anchors
                            .iter()
                            .map(|slot| slot.iter().map(|anchor| anchor.position).collect())
                            .collect(),
                    );
                    race.set_effect_anchors(disc.title, anchors);
                    let wrecks = (0..teams.len())
                        .map(|slot| {
                            let entry =
                                n3ds_drive::field::wreck_entry(disc.title, mode, &teams[slot]);
                            disc.archives
                                .read_name(&entry)
                                .map(|wreck| oag_mesh::locators::collision_fx_locators(&wreck))
                                .unwrap_or_default()
                        })
                        .collect();
                    race.set_wreck_locators(disc.title, wrecks);
                    let platform = disc.archives.layout.platform;
                    let palette = disc.title.looks.shield_palette.on(platform);
                    race.set_shields(oag_raceplay::weapon_fx::shield::palette_of(palette), &[]);
                }
            }
            // The load's small buffers, before the race cuts its own.
            drop(art);
            crate::oag_trim_heap();
        }
        let art = craft_fx::exhaust_art(&mut disc.archives, disc.title, &mut said);
        let picture = |t: oag_fx::exhaust::FlareTexture| Picture::of(t.width, t.height, &t.rgba);
        flame.flare = art.flare.map(picture);
        flame.ribbon = art.ribbon.map(picture);
        flame.ps2 = art.ps2_trail;
        for line in said {
            report.say(line);
        }
        flame
    }

    /// The textures that loaded.
    pub fn loaded(&self) -> (bool, bool, bool) {
        (
            self.flare.is_some(),
            self.ribbon.is_some(),
            self.effects.is_some(),
        )
    }

    /// The race's particles and every craft's exhaust, but those `seen` says are out of the
    /// picture. Call after what writes depth.
    pub fn draw(
        &mut self,
        screen: &mut gu::Gpu,
        race: &Race,
        camera: &effects::Camera,
        seen: impl Fn(usize, Vec3) -> bool,
        weight: &mut Weight,
    ) {
        let view = &camera.view;
        let right = Vec3::new(view.x_axis.x, view.y_axis.x, view.z_axis.x);
        let up = Vec3::new(view.x_axis.y, view.y_axis.y, view.z_axis.y);
        if let Some(effects) = &mut self.effects {
            effects.draw(screen, race, camera, weight);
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
        if let Some(colour) = race.screen_flash_colour() {
            // SAFETY: inside the frame.
            unsafe { wash(colour, weight) };
        }
    }
}

/// `colour` over the whole screen, added by its alpha, as `ScreenFlash` draws it.
///
/// # Safety
///
/// Inside a frame.
unsafe fn wash(rgba: [f32; 4], weight: &mut Weight) {
    #[repr(C)]
    struct Corner {
        colour: u32,
        at: [i16; 3],
    }
    let colour = colour(rgba);
    weight.draws += 1;
    weight.vertices += 2;
    // SAFETY: the block comes from the open list, which outlives the draw.
    unsafe {
        let block = sys::sceGuGetMemory((2 * size_of::<Corner>()) as i32).cast::<Corner>();
        block.write(Corner {
            colour,
            at: [0, 0, 0],
        });
        block.add(1).write(Corner {
            colour,
            at: [480, 272, 0],
        });
        sys::sceGuDisable(GuState::DepthTest);
        sys::sceGuDisable(GuState::AlphaTest);
        sys::sceGuDisable(GuState::Texture2D);
        sys::sceGuEnable(GuState::Blend);
        sys::sceGuBlendFunc(
            BlendOp::Add,
            BlendFactor::SrcAlpha,
            BlendFactor::Fix,
            0,
            0xff_ffff,
        );
        sys::sceGuDrawArray(
            GuPrimitive::Sprites,
            VertexType::COLOR_8888 | VertexType::VERTEX_16BIT | VertexType::TRANSFORM_2D,
            2,
            core::ptr::null(),
            block.cast_const().cast(),
        );
        sys::sceGuEnable(GuState::Texture2D);
        sys::sceGuEnable(GuState::DepthTest);
    }
}
