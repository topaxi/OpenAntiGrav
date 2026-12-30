//! Each craft's exhaust flare and ribbon: the race's own `oag_fx` state and vertices
//! (`oag_raceplay::craft_fx`), handed to the GE with the disc's two textures; and the race's
//! particles ([`crate::effects`]), loaded with them.

use alloc::vec::Vec;
use core::ffi::c_void;
use oag_raceplay::craft_glow::Overlay;

use glam::{Mat4, Vec3};
use n3ds_drive::trail;
use oag_fx::exhaust::{Ribbon, TrailHead, TrailLaw};
use oag_raceplay::Race;
use oag_raceplay::craft_fx::{self, ConsoleEffects};
use oag_raceplay::weapon_fx::placed::Camera;
use psp::sys::{
    self, BlendFactor, BlendOp, ClutPixelFormat, GuPrimitive, GuState, GuTexWrapMode, MatrixMode,
    MipmapLevel, TextureColorComponent, TextureEffect, TextureFilter, TextureLevelMode,
    TexturePixelFormat, VertexType,
};

use crate::effects;
use crate::gu;
use crate::scene::Weight;
use crate::video::{Put, Room};

/// A texture on 16 bytes, as the GE reads it.
pub(crate) struct Picture {
    format: TexturePixelFormat,
    width: i32,
    height: i32,
    texels: Vec<u128>,
    /// The RGBA8888 colours the bytes of a `PsmT8` texture name.
    palette: Vec<u128>,
    /// Where copies of the texels and of the palette lie in video memory.
    video: [Option<*const u8>; 2],
}

fn bytes(sixteens: &[u128]) -> &[u8] {
    // SAFETY: the blocks' own bytes.
    unsafe { core::slice::from_raw_parts(sixteens.as_ptr().cast(), sixteens.len() * 16) }
}

/// `bytes` on sixteen bytes, a whole number of `blocks` sixteens.
fn sixteens(bytes: &[u8], blocks: usize) -> Vec<u128> {
    let mut to = vec![0_u128; bytes.len().div_ceil(16).next_multiple_of(blocks)];
    // SAFETY: the blocks hold at least `bytes.len()` bytes.
    unsafe {
        core::ptr::copy_nonoverlapping(bytes.as_ptr(), to.as_mut_ptr().cast(), bytes.len());
    }
    to
}

impl Picture {
    /// RGBA8888 texels, a byte each with a palette where they have at most 256 colours, as the
    /// discs store most: the same picture off a quarter of the bytes.
    pub(crate) fn of(width: u32, height: u32, rgba: &[u8]) -> Self {
        if width >= 16
            && let Some((colours, names)) = crate::texels::indexed(rgba)
        {
            let format = TexturePixelFormat::PsmT8;
            // The chip loads a palette in blocks of eight colours.
            let palette = sixteens(colours.as_flattened(), 2);
            return Self::upload(format, width, height, sixteens(&names, 1), palette);
        }
        let format = TexturePixelFormat::Psm8888;
        Self::upload(format, width, height, sixteens(rgba, 1), Vec::new())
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
        Self::upload(
            TexturePixelFormat::Psm4444,
            width,
            height,
            texels,
            Vec::new(),
        )
    }

    pub(crate) fn height(&self) -> u32 {
        self.height as u32
    }

    fn upload(
        format: TexturePixelFormat,
        width: u32,
        height: u32,
        mut texels: Vec<u128>,
        palette: Vec<u128>,
    ) -> Self {
        let bytes = match format {
            TexturePixelFormat::Psm8888 => 4,
            TexturePixelFormat::PsmT8 => 1,
            _ => 2,
        };
        crate::texels::into_blocks(&mut texels, width as usize * bytes / 16);
        for block in [&texels, &palette] {
            // SAFETY: the texture's own bytes.
            unsafe {
                sys::sceKernelDcacheWritebackRange(block.as_ptr().cast(), block.len() as u32 * 16);
            }
        }
        Self {
            format,
            width: width as i32,
            height: height as i32,
            texels,
            palette,
            video: [None; 2],
        }
    }

    /// Copies it into `room`, if that holds it.
    pub(crate) fn into_video(&mut self, room: &mut Room, put: &mut Put) {
        self.video = [&self.texels, &self.palette].map(|part| {
            let bytes = bytes(part);
            let placed = (!bytes.is_empty()).then(|| room.put(bytes)).flatten();
            put.add(bytes.len(), placed.is_some());
            placed
        });
    }

    /// Inside a frame.
    pub(crate) unsafe fn bind(&self) {
        let [texels, palette] = self.video;
        let texels = texels.unwrap_or(self.texels.as_ptr().cast());
        let palette = palette.unwrap_or(self.palette.as_ptr().cast());
        // SAFETY: the caller's; the texels outlive the list.
        unsafe {
            sys::sceGuEnable(GuState::Texture2D);
            if !self.palette.is_empty() {
                sys::sceGuClutMode(ClutPixelFormat::Psm8888, 0, 0xff, 0);
                sys::sceGuClutLoad(self.palette.len() as i32 / 2, palette.cast());
            }
            sys::sceGuTexMode(self.format, 0, 0, 1);
            sys::sceGuTexImage(
                MipmapLevel::None,
                self.width,
                self.height,
                self.width,
                texels.cast::<c_void>(),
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
#[derive(Debug, Clone, Copy)]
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

/// One craft's ribbon, its texture bound: each ring once, and [`trail::STRIP`] over them.
/// A layer too dark for its largest colour to reach one in 255 adds nothing and is left out.
///
/// # Safety
///
/// Inside a frame.
unsafe fn add_ribbon(ribbon: &Ribbon, weight: &mut Weight) {
    // SAFETY: the blocks come from the open list, which outlives the draws.
    unsafe {
        blend(Mix::Plus);
        for layer in ribbon.layers() {
            let bytes = trail::LAYER_CORNERS * size_of::<Point>();
            let Some(block) = gu::memory(bytes) else {
                continue;
            };
            let block = block.cast::<Point>();
            let mut lit = 0;
            let mut to = block;
            let whole = trail::corners(
                ribbon,
                layer,
                |[r, g, b]| {
                    let colour = colour([r, g, b, 1.0]);
                    lit |= colour & 0xff_ffff;
                    colour
                },
                |at, uv, colour| {
                    to.write(Point {
                        uv,
                        colour,
                        at: at.to_array(),
                    });
                    to = to.add(1);
                },
            );
            if !whole || lit == 0 {
                continue;
            }
            let indices = trail::STRIP_INDICES;
            weight.draws += 1;
            weight.vertices += indices as u32;
            sys::sceGuDrawArray(
                GuPrimitive::TriangleStrip,
                POINT | VertexType::INDEX_16BIT,
                indices as i32,
                trail::STRIP.as_ptr().cast(),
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

/// The hull overlays' pictures. Out of line: the load is as long as a branch reaches.
#[inline(never)]
fn overlays(
    archives: &mut oag_assets::Archives,
    title: &oag_title::Title,
    said: &mut Vec<std::string::String>,
) -> [Option<Picture>; 2] {
    craft_fx::hull_overlay_art(archives, title, said)
        .map(|texture| texture.map(|t| Picture::of(t.width, t.height, &t.rgba)))
}

pub struct Flame {
    /// The race's particles, `None` where their sprites did not load.
    effects: Option<effects::Effects>,
    flare: Option<Picture>,
    ribbon: Option<Picture>,
    /// The craft's ribbon being drawn.
    trail: Ribbon,
    /// The hull overlays' textures, in the order of `Overlay::ALL`.
    overlays: [Option<Picture>; 2],
    ps2: bool,
}

impl Flame {
    /// The disc's two textures, and each craft's nozzle off its own hull. What does not
    /// load is not drawn, and `report` says so.
    pub fn load(
        race: &mut Race,
        teams: &[std::string::String],
        (mode, hulls): (oag_race::Mode, &[oag_raceplay::SlotWorn]),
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
            overlays: [None, None],
        };
        let Ok(mut disc) = oag_source::title::open_source(source, Vec::new(), Vec::new()) else {
            return flame;
        };
        let grid = n3ds_drive::fx::Grid { mode, teams, hulls };
        grid.set_nozzles(race, &mut disc.archives, disc.title);
        // The race's own, before the effects' title gate narrows it: the hulls glow by
        // the title's looks.
        let armed = weapons;
        let throws = n3ds_drive::fx::throws_effects(disc.title, weapons);
        let weapons = throws == ConsoleEffects::All;
        let player = race.core.player_slot();
        let flown = teams.get(player).is_some_and(|team| {
            let own = hulls.get(player).and_then(|worn| worn.hull.as_deref());
            let entry = oag_raceplay::hull_entry(disc.title, mode, team, own);
            disc.archives.read_name(&entry).is_ok()
        });
        if flown {
            let art = craft_fx::console_art(
                &mut disc.archives,
                disc.title,
                n3ds_drive::field::TRACK,
                (mode, throws),
                effects::SIDE,
                &mut said,
            );
            let blasts =
                weapons.then(|| effects::Blasts::load(&mut disc.archives, disc.title, &mut said));
            let shields = weapons.then(|| {
                let own = hulls.get(player).and_then(|worn| worn.hull.as_deref());
                effects::Shields::load(&mut disc.archives, disc.title, teams, own, &mut said)
            });
            flame.effects = effects::Effects::new(&art, blasts, shields);
            if weapons
                && let Some(effects) = &mut flame.effects
                && let Some(texture) = craft_fx::leach_beam_art(&mut disc.archives, &mut said)
            {
                effects.set_beam(texture);
            }
            if weapons && let Some(effects) = &mut flame.effects {
                effects.set_cannon(craft_fx::cannon_art(&mut disc.archives, &mut said));
            }
            if flame.effects.is_some() {
                grid.arm(race, &mut disc.archives, disc.title, &art, throws);
            }
            // The load's small buffers, before the race cuts its own.
            drop(art);
            crate::oag_trim_heap();
        }
        if armed {
            flame.overlays = overlays(&mut disc.archives, disc.title, &mut said);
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

    /// Copies the textures into `room`: the exhausts', then the effects'.
    pub fn into_video(&mut self, room: &mut Room) -> Put {
        let mut put = Put::default();
        let overlays = self.overlays.iter_mut();
        for picture in [&mut self.ribbon, &mut self.flare]
            .into_iter()
            .chain(overlays)
            .flatten()
        {
            picture.into_video(room, &mut put);
        }
        if let Some(effects) = &mut self.effects {
            effects.into_video(room, &mut put);
        }
        put
    }

    /// The texture the overlay `which` wears, when it loaded.
    pub fn overlay(&self, which: Overlay) -> Option<&Picture> {
        self.overlays[which as usize].as_ref()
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
    /// picture wherever within the given reach of the point they start. Call after what writes
    /// depth.
    pub fn draw(
        &mut self,
        screen: &mut gu::Gpu,
        race: &Race,
        camera: &Camera,
        seen: impl Fn(usize, Vec3, f32) -> bool,
        has_wreck: impl Fn(usize) -> bool,
        weight: &mut Weight,
    ) {
        let view = &camera.view;
        let right = Vec3::new(view.x_axis.x, view.y_axis.x, view.z_axis.x);
        let up = Vec3::new(view.x_axis.y, view.y_axis.y, view.z_axis.y);
        if let Some(effects) = &mut self.effects {
            effects.draw(screen, race, camera, weight);
        }
        for slot in 0..usize::from(race.core.sim.world.ship_count) {
            // Told off the craft's place, before its matrix is worked out for the nozzle's.
            let craft = race.core.sim.world.ships[slot].physics.body.position;
            if !seen(slot, craft, trail::NOZZLE_REACH) {
                continue;
            }
            let Some(nozzle) = race.nozzle_of(slot) else {
                continue;
            };
            if !seen(slot, nozzle, 0.0) {
                continue;
            }
            let exhaust = race.exhaust_of(slot);
            let dressing = race.craft_dressing(slot, has_wreck(slot));
            if let Some(ribbon) = self.ribbon.as_ref().filter(|_| dressing.ribbon) {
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
            if let Some(flare) = self.flare.as_ref().filter(|_| dressing.flare) {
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
