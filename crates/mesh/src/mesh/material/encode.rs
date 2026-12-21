//! The shader-row encoding of a [`Material`]: the one place that writes a glow-table row's
//! float program codes and rate-lane codes, and reads them back.
//!
//! `mesh.wesl` and `shade.wesl` find a surface's program by the row's `program` lanes and its
//! `rate` lane (`mesh::PROGRAM_*` and the `*_RATE` codes). Loaders describe a surface as a
//! [`Material`] and call [`row`]; they ask a laid row what it is through [`is_program`] and its
//! siblings. Nothing else in this crate builds an [`Emissive`] of HD's or Pulse's, which
//! `scripts/check-material-encoding.py` holds.

pub use super::programs::ALPHA_EMISSIVE_SPECULAR_MAP;
use super::programs::{
    PROGRAM_BILLBOARD, PROGRAM_BOMB_TINT, PROGRAM_BULLET_GAUGE, PROGRAM_BW_GLASS,
    PROGRAM_CANNON_BOLT, PROGRAM_CAP_SCROLL, PROGRAM_CHEVRON, PROGRAM_CROWD, PROGRAM_CROWD_BUSTLE,
    PROGRAM_ELECTRICITY, PROGRAM_ELECTRICITY_AUDIO, PROGRAM_EMISSIVE_ADD,
    PROGRAM_EMISSIVE_ALPHA_MASK, PROGRAM_HULL_CHARGE_1, PROGRAM_HULL_CHARGE_2, PROGRAM_ICE_GLASS,
    PROGRAM_LAYER_OPACITY, PROGRAM_LIGHTMAPPED_ADD, PROGRAM_LIGHTMAPPED_KEYED,
    PROGRAM_LIGHTMAPPED_SCROLL, PROGRAM_MINE_RIM, PROGRAM_OMEGA_GLASS_FRESNEL, PROGRAM_OMEGA_ROCK,
    PROGRAM_OMEGA_SNOW, PROGRAM_PAD_BARS, PROGRAM_PANEL_MAP, PROGRAM_PICTURE_ADD,
    PROGRAM_PICTURE_ALPHA_EMISSIVE, PROGRAM_PLASMA_RIBBON, PROGRAM_REFLECT_MAP,
    PROGRAM_SCREEN_CELL, PROGRAM_SHIELD_LIGHTNING, PROGRAM_SHINE_MASK, PROGRAM_SNOW,
    PROGRAM_STATIC_HOLOGRAM, PROGRAM_TARMAC, PROGRAM_TWIN_BLEND, PROGRAM_UV_OVERLAY,
    PROGRAM_VERTEX_BLEND, PROGRAM_VITA_PHONG_SPEC_POW, PROGRAM_VITA_SHIP_PAINT,
    PROGRAM_VITA_TINTED_EMISSIVE, PROGRAM_WATER, PROGRAM_WEAPON_GLOW,
};
use super::{
    AddKind, ChevronCombine, Glow, GlowSource, Lighting, Material, Reflection, Surface, WeaponLook,
    ZoneRole,
};
use crate::mesh::slots;
use crate::mesh::{
    Emissive, HULL_OVERLAY_RATE, REFLECTION_RATE, WINDOW_REFLECTION_RATE, ZONE_EXEMPT_RATE,
};
use oag_vex::pads::PadClass;

/// The rate-lane code that tells the shader a magstrip-role material is a damage-lights one.
/// Between water's `2` and [`ZONE_EXEMPT_RATE`], so no other test reads it.
const DAMAGE_LIGHTS_RATE: f32 = 3.0;

/// The rate that marks a glow-table entry as `water_test_2`'s rather than the ice pool's: no glow
/// entry scrolls at 2.0 ([`Emissive::rate`] is 0 or 1).
const WATER_FLAG_RATE: f32 = 2.0;

/// A program a laid row can be asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Program {
    Billboard,
    BwGlass,
    Chevron,
    Snow,
    ShineMask,
    TwinBlend,
    StaticHologram,
    EmissiveAdd,
    EmissiveAlphaMask,
    /// The light bars of a weapon pad of this class.
    PadBars(PadClass),
    IceGlass,
    ShieldLightning,
    PictureAlphaEmissive,
    UvOverlay,
    Tarmac,
    PanelMap,
    Crowd,
    Water,
    VertexBlend,
    ReflectMap,
    PictureAdd,
    OmegaSnow,
    OmegaRock,
    MineRim,
    BombTint,
    Electricity,
    ElectricityAudio,
    BulletGauge,
    HullCharge1,
    HullCharge2,
    CannonBolt,
    LightmappedAdd,
    LightmappedScroll,
    LightmappedKeyed,
    PlasmaRibbon,
    LayerOpacity,
    CrowdBustle,
    OmegaGlassFresnel,
    CapScroll,
    VitaPhongSpecPow,
    VitaShipPaint,
    VitaTintedEmissive,
    ScreenCell,
    WeaponGlow,
}

impl Program {
    /// The value of this program's float lane in the glow table: the shader-facing code. A loader
    /// and the race never read it (they build a [`Surface`] and ask [`is_program`]); a fixture
    /// that drives the shader with lane values no loader writes does.
    #[must_use]
    pub const fn lane(self) -> f32 {
        self.code()
    }

    const fn code(self) -> f32 {
        match self {
            Self::Billboard => PROGRAM_BILLBOARD,
            Self::BwGlass => PROGRAM_BW_GLASS,
            Self::Chevron => PROGRAM_CHEVRON,
            Self::Snow => PROGRAM_SNOW,
            Self::ShineMask => PROGRAM_SHINE_MASK,
            Self::TwinBlend => PROGRAM_TWIN_BLEND,
            Self::StaticHologram => PROGRAM_STATIC_HOLOGRAM,
            Self::EmissiveAdd => PROGRAM_EMISSIVE_ADD,
            Self::EmissiveAlphaMask => PROGRAM_EMISSIVE_ALPHA_MASK,
            Self::PadBars(class) => PROGRAM_PAD_BARS[class as usize],
            Self::IceGlass => PROGRAM_ICE_GLASS,
            Self::ShieldLightning => PROGRAM_SHIELD_LIGHTNING,
            Self::PictureAlphaEmissive => PROGRAM_PICTURE_ALPHA_EMISSIVE,
            Self::UvOverlay => PROGRAM_UV_OVERLAY,
            Self::Tarmac => PROGRAM_TARMAC,
            Self::PanelMap => PROGRAM_PANEL_MAP,
            Self::Crowd => PROGRAM_CROWD,
            Self::Water => PROGRAM_WATER,
            Self::VertexBlend => PROGRAM_VERTEX_BLEND,
            Self::ReflectMap => PROGRAM_REFLECT_MAP,
            Self::PictureAdd => PROGRAM_PICTURE_ADD,
            Self::OmegaSnow => PROGRAM_OMEGA_SNOW,
            Self::OmegaRock => PROGRAM_OMEGA_ROCK,
            Self::MineRim => PROGRAM_MINE_RIM,
            Self::BombTint => PROGRAM_BOMB_TINT,
            Self::Electricity => PROGRAM_ELECTRICITY,
            Self::ElectricityAudio => PROGRAM_ELECTRICITY_AUDIO,
            Self::BulletGauge => PROGRAM_BULLET_GAUGE,
            Self::HullCharge1 => PROGRAM_HULL_CHARGE_1,
            Self::HullCharge2 => PROGRAM_HULL_CHARGE_2,
            Self::CannonBolt => PROGRAM_CANNON_BOLT,
            Self::LightmappedAdd => PROGRAM_LIGHTMAPPED_ADD,
            Self::LightmappedScroll => PROGRAM_LIGHTMAPPED_SCROLL,
            Self::LightmappedKeyed => PROGRAM_LIGHTMAPPED_KEYED,
            Self::PlasmaRibbon => PROGRAM_PLASMA_RIBBON,
            Self::LayerOpacity => PROGRAM_LAYER_OPACITY,
            Self::CrowdBustle => PROGRAM_CROWD_BUSTLE,
            Self::OmegaGlassFresnel => PROGRAM_OMEGA_GLASS_FRESNEL,
            Self::CapScroll => PROGRAM_CAP_SCROLL,
            Self::VitaPhongSpecPow => PROGRAM_VITA_PHONG_SPEC_POW,
            Self::VitaShipPaint => PROGRAM_VITA_SHIP_PAINT,
            Self::VitaTintedEmissive => PROGRAM_VITA_TINTED_EMISSIVE,
            Self::ScreenCell => PROGRAM_SCREEN_CELL,
            Self::WeaponGlow => PROGRAM_WEAPON_GLOW,
        }
    }

    /// Whether `lane` is this program's code as the glow table's float lane carries it (the
    /// renderer's rounding band, `0.5` either side).
    #[must_use]
    pub fn reads(self, lane: f32) -> bool {
        (lane - self.code()).abs() < 0.5
    }
}

/// The class of weapon pad whose light bars `row` draws, `None` for a row that is not one.
#[must_use]
pub fn pad_bar_class(row: &Emissive) -> Option<PadClass> {
    [PadClass::Offensive, PadClass::Defensive, PadClass::Other]
        .into_iter()
        .find(|&class| is_program(row, Program::PadBars(class)))
}

/// `row` retargeted to draw the light bars of a pad of `class`.
#[must_use]
pub fn as_pad_bars(mut row: Emissive, class: PadClass) -> Emissive {
    row.program[0] = Program::PadBars(class).code();
    row
}

/// A row of a model's glow table that runs a program, the handle the race writes its live values
/// through ([`live_row`]) without naming a program code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProgramRow {
    index: u32,
}

impl ProgramRow {
    /// The row's index in the table as the shader reads it: row 0 is "no row", so a model's
    /// `emissive[i]` is row `i + 1`.
    #[must_use]
    pub const fn table_row(self) -> u32 {
        self.index + 1
    }

    /// The row's index in [`Model::emissive`](crate::mesh::Model::emissive).
    #[must_use]
    pub const fn index(self) -> usize {
        self.index as usize
    }
}

/// The rows of `emissive` that run `program`, in table order.
pub fn rows_of(emissive: &[Emissive], program: Program) -> impl Iterator<Item = ProgramRow> + '_ {
    emissive
        .iter()
        .enumerate()
        .filter(move |(_, row)| is_program(row, program))
        .filter_map(|(index, _)| u32::try_from(index).ok().map(|index| ProgramRow { index }))
}

/// Whether any row of `emissive` runs one of `programs`.
#[must_use]
pub fn carries_any(emissive: &[Emissive], programs: &[Program]) -> bool {
    emissive
        .iter()
        .any(|row| programs.iter().any(|&program| is_program(row, program)))
}

/// The four words a program row's live values (`tint`, `offset`) take in the uploaded table's
/// `tint_offset` row, which the race rewrites per frame: the row's other lanes (scale, rate, the
/// program) are the model's own and stay as uploaded.
#[must_use]
pub const fn live_row(tint: [f32; 3], offset: f32) -> [f32; 4] {
    [tint[0], tint[1], tint[2], offset]
}

/// Whether `row` runs `program`.
#[must_use]
pub fn is_program(row: &Emissive, program: Program) -> bool {
    row.program[0] == program.code()
}

/// Whether `row` is a plain additive glow layer at the scene's clock or still: no program and
/// no rate-lane code.
#[must_use]
pub fn is_glow_layer(row: &Emissive) -> bool {
    row.program[0] == 0.0 && row.rate <= 1.0
}

/// Whether `row` carries no program lane at all.
#[must_use]
pub fn has_no_program(row: &Emissive) -> bool {
    row.program == [0.0; 2]
}

/// Whether `row` is a scenery window that takes a glow row after it.
#[must_use]
pub fn is_window_with_glow(row: &Emissive) -> bool {
    row.rate == WINDOW_REFLECTION_RATE && row.offset > 0.5
}

/// Whether `row` is a header of the water family `kind`.
#[must_use]
pub fn is_water_of_kind(row: &Emissive, kind: f32) -> bool {
    row.program == [PROGRAM_WATER, kind]
}

/// The role bits a [`Material`] sets in a vertex's slot word, beside the index of its row.
#[must_use]
pub fn roles(material: &Material) -> u32 {
    match material.surface {
        Surface::LightCone { .. } => slots::LIGHT_CONE,
        Surface::PadNe { .. } => slots::PAD_NE,
        Surface::Refraction { .. } => slots::REFRACTION,
        Surface::MagWave { looped, .. } => {
            slots::MAG_WAVE | if looped { slots::MAG_LOOP } else { 0 }
        }
        Surface::DamageLights { .. } => slots::MAG_WAVE,
        Surface::WaterFlag | Surface::Ice => slots::ICE,
        Surface::HoloBillboard => slots::HOLO_BILLBOARD,
        Surface::FacingRampSheen => slots::FACING_RAMP_SHEEN,
        Surface::Weapon(look) => match look {
            WeaponLook::RimGlow => slots::RIM_GLOW,
            WeaponLook::RimEdge => slots::RIM_EDGE,
            WeaponLook::PlasmaRing => slots::CLOCK_SCROLL_RING,
            WeaponLook::PlasmaHalo => slots::CLOCK_SCROLL_HALO,
            WeaponLook::PlasmaSphere => slots::PLASMA_SPHERE,
            WeaponLook::BombFire => slots::BOMB_FIRE,
            WeaponLook::BombHalo => slots::BOMB_HALO,
            WeaponLook::BombShock => slots::BOMB_SHOCK,
            WeaponLook::MissileCore => slots::MISSILE_CORE,
            WeaponLook::MissileRays => slots::MISSILE_RAYS,
            WeaponLook::MissileShock => slots::MISSILE_SHOCK,
        },
        _ => 0,
    }
}

/// The slot-word bits a [`Material`]'s lighting sets: one for each light input its program is
/// not fed.
#[must_use]
pub fn lighting_roles(material: &Material) -> u32 {
    lighting_bits(material.lighting)
}

/// The slot-word bits of `lighting`, for a surface whose planner has no whole [`Material`].
#[must_use]
pub fn lighting_bits(lighting: Lighting) -> u32 {
    (if lighting.ambient {
        0
    } else {
        slots::NO_AMBIENT
    }) | (if lighting.sun { 0 } else { slots::NO_SUN })
}

/// Whether the chunk's `VertexColour1` is a factor on the light of `material`
/// (`GpuVertex::sun_mask`'s negative mode).
#[must_use]
pub const fn vertex_colour_is_factor(material: &Material) -> bool {
    material.lighting.colour_factor
}

/// The value `GpuVertex::glow` carries for `material`: `>= 0` a constant the program writes,
/// `< 0` a texel's channel times a constant, `scale + 8 * (4 * source + channel)` negated, which
/// `glow.wesl` decodes.
#[must_use]
pub fn glow_value(material: &Material) -> f32 {
    match material.glow {
        Glow::Constant(value) => value,
        Glow::Texel {
            source,
            channel,
            scale,
        } => {
            let source = match source {
                GlowSource::Coverage => 0.0,
                GlowSource::Second => 1.0,
                GlowSource::First => 2.0,
                GlowSource::PadMask => 3.0,
            };
            -(scale + 8.0 * (4.0 * source + f32::from(channel & 3)))
        }
    }
}

/// The row a [`Material`] lowers to.
#[must_use]
pub fn row(material: &Material) -> Emissive {
    let mut row = surface_row(&material.surface);
    if let Some(rate) = rate(material) {
        row.rate = rate;
    }
    if let Reflection::HullProbe {
        reflectivity,
        fresnel_base,
    } = material.reflection
    {
        row.tint = [reflectivity, fresnel_base, 0.0];
    }
    if let Reflection::FresnelWindow { weight, mode } = material.reflection {
        row.tint = [weight, mode[0], mode[1]];
        row.offset = 0.0;
        row.program = [PROGRAM_OMEGA_GLASS_FRESNEL, 0.0];
    }
    if let Reflection::Window {
        weight,
        mode,
        glow,
        specular_bound,
    } = material.reflection
    {
        row.tint = [weight, mode[0], mode[1]];
        row.offset = f32::from(u8::from(glow));
        row.program = [0.0, f32::from(u8::from(specular_bound))];
    }
    row
}

/// The entry's second lane on an Omega weapon glow: which program `weapon_glow.wesl` runs.
const fn weapon_glow_number(glow: oag_rcs::gcn::WeaponGlow) -> f32 {
    use oag_rcs::gcn::{RampClock, WeaponGlow};
    match glow {
        WeaponGlow::PlasmaHead => 1.0,
        WeaponGlow::Ball => 2.0,
        WeaponGlow::BombFire => 3.0,
        WeaponGlow::BombShock => 4.0,
        WeaponGlow::BombHalo => 5.0,
        WeaponGlow::Ramp(RampClock::Model) => 6.0,
        WeaponGlow::Ramp(RampClock::Scene) => 7.0,
        WeaponGlow::PlasmaRing => 8.0,
        WeaponGlow::PlasmaHalo => 9.0,
    }
}

/// The rate lane a code or a clock overrides; `None` keeps the one the surface's own lowering
/// set.
fn rate(material: &Material) -> Option<f32> {
    match (&material.reflection, &material.surface, material.zone) {
        (Reflection::HullProbe { .. }, ..) => Some(REFLECTION_RATE),
        (Reflection::Window { .. } | Reflection::FresnelWindow { .. }, ..) => {
            Some(WINDOW_REFLECTION_RATE)
        }
        (_, Surface::WaterFlag, _) => Some(WATER_FLAG_RATE),
        (_, Surface::DamageLights { .. }, _) => Some(DAMAGE_LIGHTS_RATE),
        (_, Surface::HullOverlay { .. }, _) => Some(HULL_OVERLAY_RATE),
        (_, _, ZoneRole::Exempt) => Some(ZONE_EXEMPT_RATE),
        _ => (material.speed != 0.0).then_some(material.speed),
    }
}

const fn plain(tint: [f32; 3], offset: f32, scale: f32) -> Emissive {
    Emissive {
        tint,
        offset,
        scale,
        rate: 0.0,
        program: [0.0; 2],
    }
}

const fn program(tint: [f32; 3], offset: f32, scale: f32, lanes: [f32; 2]) -> Emissive {
    Emissive {
        tint,
        offset,
        scale,
        rate: 0.0,
        program: lanes,
    }
}

fn surface_row(surface: &Surface) -> Emissive {
    match *surface {
        Surface::Lit => plain([0.0; 3], 0.0, 1.0),
        Surface::AddPicture {
            tint,
            offset,
            scale,
        } => plain(tint, offset, scale),
        Surface::MagWave {
            colour,
            floor,
            scale,
            ..
        } => plain(colour, floor, scale),
        Surface::GlassSheen { constant } => plain([0.0; 3], constant, 1.0),
        Surface::LightCone {
            intensity,
            scale,
            gated,
        } => Emissive {
            rate: f32::from(u8::from(gated)),
            ..plain(intensity, 0.0, scale)
        },
        Surface::PadNe { colour } => plain(colour, 0.0, 1.0),
        Surface::Refraction {
            weight,
            picture,
            diffuse_colour,
            picture_scale,
        } => Emissive {
            rate: f32::from(u8::from(picture)),
            ..plain(
                weight,
                if picture {
                    1.0
                } else {
                    diffuse_colour.unwrap_or(1.0)
                },
                if picture { picture_scale } else { 2.0 },
            )
        },
        Surface::Constants {
            tint,
            offset,
            scale,
        } => plain(tint, offset, scale),
        Surface::WaterFlag => plain([0.0; 3], 0.0, 0.0),
        Surface::HullOverlay { colour } => plain([colour, 0.0, 0.0], 0.0, 1.0),
        Surface::DamageLights {
            colour,
            scroll_rate,
            state_scale,
        } => plain(colour, scroll_rate, state_scale),
        Surface::Billboard {
            k,
            v_scale,
            u_scale,
        } => program([k; 3], 0.0, v_scale, [PROGRAM_BILLBOARD, u_scale]),
        Surface::BwGlass => program([1.0; 3], 0.0, 1.0, [PROGRAM_BW_GLASS, 0.0]),
        Surface::Chevron {
            colour,
            row,
            scale,
            combine,
        } => program(
            colour,
            row,
            scale,
            [
                PROGRAM_CHEVRON,
                match combine {
                    ChevronCombine::Hd => 0.0,
                    ChevronCombine::Lineage => 1.0,
                    ChevronCombine::Centre => 2.0,
                },
            ],
        ),
        Surface::Snow {
            pale,
            snow_exponent,
            scale,
            rock_exponent,
        } => program(pale, snow_exponent, scale, [PROGRAM_SNOW, rock_exponent]),
        Surface::TwinBlend { rate } => {
            program([rate, 0.0, 0.0], 0.0, 0.0, [PROGRAM_TWIN_BLEND, 0.0])
        }
        Surface::StaticHologram {
            advert_rate,
            static_rate,
            alpha,
        } => program(
            [advert_rate, static_rate, alpha],
            0.0,
            0.0,
            [PROGRAM_STATIC_HOLOGRAM, 0.0],
        ),
        Surface::PictureAlphaEmissive { tint, specular_map } => program(
            tint,
            0.0,
            1.0,
            [
                PROGRAM_PICTURE_ALPHA_EMISSIVE,
                if specular_map {
                    ALPHA_EMISSIVE_SPECULAR_MAP
                } else {
                    0.0
                },
            ],
        ),
        Surface::UvOverlayColour { teal, distortion } => {
            program(teal, distortion, 0.0, [PROGRAM_UV_OVERLAY, 0.0])
        }
        Surface::UvOverlayLayers {
            cloud_scroll,
            cloud_scale,
            logo_scroll,
            logo_scale,
        } => program(
            [cloud_scroll, cloud_scale, logo_scroll],
            logo_scale,
            0.0,
            [PROGRAM_UV_OVERLAY, 0.0],
        ),
        Surface::Water {
            tint,
            reflection,
            power,
            kind,
        } => program(tint, reflection, power, [PROGRAM_WATER, kind]),
        Surface::WaterTap {
            scale,
            scroll,
            weight,
            specular,
        } => program([scale[0], scale[1], scroll[0]], scroll[1], weight, specular),
        Surface::MineRim { colour, brightness } => {
            program(colour, brightness, 1.0, [PROGRAM_MINE_RIM, 0.0])
        }
        Surface::BombTint { colour, brightness } => {
            program(colour, brightness, 1.0, [PROGRAM_BOMB_TINT, 0.0])
        }
        Surface::Electricity {
            colour,
            volume,
            tempo,
            power,
        } => program(colour, volume, tempo, [PROGRAM_ELECTRICITY, power]),
        Surface::ElectricityAudio {
            tint,
            pitch_offset,
            squared_taps,
        } => program(
            tint,
            pitch_offset,
            if squared_taps { 1.0 } else { 0.0 },
            [PROGRAM_ELECTRICITY_AUDIO, 0.0],
        ),
        Surface::BulletGauge { colour, fill } => {
            program(colour, fill, 1.0, [PROGRAM_BULLET_GAUGE, 0.0])
        }
        Surface::HullCharge { second } => program(
            [0.0; 3],
            0.0,
            1.0,
            [
                if second {
                    PROGRAM_HULL_CHARGE_2
                } else {
                    PROGRAM_HULL_CHARGE_1
                },
                0.0,
            ],
        ),
        Surface::CannonBolt {
            tint,
            fresnel,
            colour_tap,
        } => program(
            tint,
            fresnel,
            0.0,
            [PROGRAM_CANNON_BOLT, if colour_tap { 1.0 } else { 0.0 }],
        ),
        Surface::LightmappedAdd { tint, fourth } => program(
            tint,
            0.0,
            1.0,
            [PROGRAM_LIGHTMAPPED_ADD, if fourth { 1.0 } else { 0.0 }],
        ),
        Surface::LightmappedScroll {
            tint,
            offset,
            scale,
            speed,
            uv_scale,
        } => Emissive {
            rate: speed,
            ..program(tint, offset, scale, [PROGRAM_LIGHTMAPPED_SCROLL, uv_scale])
        },
        Surface::LightmappedKeyed {
            tint,
            offset,
            scale,
            row,
        } => program(tint, offset, scale, [PROGRAM_LIGHTMAPPED_KEYED, row]),
        Surface::PlasmaRibbon {
            tint,
            noise_scale,
            rate,
            threshold,
        } => program(tint, noise_scale, rate, [PROGRAM_PLASMA_RIBBON, threshold]),
        Surface::LayerOpacity { curve } => {
            program([0.0; 3], 0.0, 1.0, [PROGRAM_LAYER_OPACITY, curve])
        }
        Surface::CrowdBustle {
            uv_scale,
            rate,
            strength,
        } => program([0.0; 3], uv_scale, rate, [PROGRAM_CROWD_BUSTLE, strength]),
        Surface::CapScroll { rate } => program([1.0; 3], 0.0, rate, [PROGRAM_CAP_SCROLL, 0.0]),
        Surface::ShineMask => program([1.0; 3], 0.0, 1.0, [PROGRAM_SHINE_MASK, 0.0]),
        Surface::HoloRates { rates, single_pair } => {
            plain(rates, if single_pair { 1.0 } else { 0.0 }, 1.0)
        }
        Surface::HoloLayer {
            tint,
            scan_scale,
            layer_v,
            alpha_boost,
            desaturate,
        } => program(tint, scan_scale, layer_v, [alpha_boost, desaturate]),
        Surface::Weapon(_) | Surface::HoloBillboard | Surface::Ice | Surface::FacingRampSheen => {
            plain([0.0; 3], 0.0, 0.0)
        }
        Surface::ShieldLightning { rate } => {
            program([0.0, rate, 0.0], 0.0, 1.0, [PROGRAM_SHIELD_LIGHTNING, 0.0])
        }
        Surface::WeaponGlow {
            glow,
            constant,
            speed,
        } => program(
            [1.0; 3],
            speed,
            constant,
            [PROGRAM_WEAPON_GLOW, weapon_glow_number(glow)],
        ),
        Surface::VitaPhongSpecPow { exponent } => program(
            [exponent, 0.0, 0.0],
            0.0,
            0.0,
            [PROGRAM_VITA_PHONG_SPEC_POW, 0.0],
        ),
        Surface::VitaShipPaint { shiny, exponent } => program(
            [if shiny { 1.0 } else { 0.0 }, exponent, 0.0],
            0.0,
            0.0,
            [PROGRAM_VITA_SHIP_PAINT, 0.0],
        ),
        Surface::VitaTintedEmissive { tint } => {
            program(tint, 0.0, 0.0, [PROGRAM_VITA_TINTED_EMISSIVE, 0.0])
        }
        Surface::VertexBlend => program([0.0; 3], 0.0, 0.0, [PROGRAM_VERTEX_BLEND, 0.0]),
        Surface::Tarmac {
            emissive_picture,
            dirt_weight,
        } => program(
            [if emissive_picture { 1.0 } else { 0.0 }, dirt_weight, 0.0],
            0.0,
            0.0,
            [PROGRAM_TARMAC, 0.0],
        ),
        Surface::OmegaSnow {
            fresnel,
            fresnel_min,
            fresnel_scale,
            diffuse_wrap,
        } => program(
            fresnel,
            fresnel_min,
            fresnel_scale,
            [PROGRAM_OMEGA_SNOW, diffuse_wrap],
        ),
        Surface::OmegaRock {
            tint,
            spec_power,
            blur,
            wrap,
        } => program(tint, spec_power, blur, [PROGRAM_OMEGA_ROCK, wrap]),
        Surface::IceGlass {
            constant1,
            refraction,
        } => program(constant1, 1.0, 2.0, [PROGRAM_ICE_GLASS, refraction]),
        Surface::PanelMap {
            reflectivity,
            power,
            blur,
            mask,
        } => program(
            reflectivity,
            power,
            blur,
            [PROGRAM_PANEL_MAP, if mask { 1.0 } else { 0.0 }],
        ),
        Surface::ShieldNoise {
            weight,
            diffuse_scroll,
            noise_rate,
            noise_scale,
        } => program(
            [weight, diffuse_scroll, noise_rate],
            noise_scale,
            1.0,
            [PROGRAM_SHIELD_LIGHTNING, 0.0],
        ),
        Surface::EmissiveAdd { kind, tint, scroll } => program(
            tint,
            0.0,
            scroll,
            [
                match kind {
                    AddKind::EmissiveAdd => PROGRAM_EMISSIVE_ADD,
                    AddKind::AlphaMask => PROGRAM_EMISSIVE_ALPHA_MASK,
                    AddKind::PictureAdd => PROGRAM_PICTURE_ADD,
                    AddKind::ReflectMap => PROGRAM_REFLECT_MAP,
                    AddKind::ScreenCell => PROGRAM_SCREEN_CELL,
                },
                0.0,
            ],
        ),
        Surface::Crowd {
            tint,
            eye_frame,
            shadowed,
        } => program(
            tint,
            if eye_frame { 1.0 } else { 0.0 },
            0.0,
            [PROGRAM_CROWD, shadowed],
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::material::programs::{
        PROGRAM_CAP_SCROLL, PROGRAM_OMEGA_GLASS_FRESNEL, PROGRAM_SCREEN_CELL, PROGRAM_WATER,
        PROGRAM_WEAPON_GLOW,
    };

    #[test]
    fn a_surface_lowers_to_the_row_its_loader_wrote() {
        let cap = row(&Material::of(Surface::CapScroll { rate: 0.25 }));
        assert_eq!(
            cap,
            Emissive {
                tint: [1.0; 3],
                offset: 0.0,
                scale: 0.25,
                rate: 0.0,
                program: [PROGRAM_CAP_SCROLL, 0.0],
            }
        );
        assert!(is_program(&cap, Program::CapScroll));
        assert!(!is_program(&cap, Program::MineRim));
    }

    #[test]
    fn a_rate_lane_code_wins_over_the_clock_and_a_surface_rate_survives_it() {
        let probe = row(&Material::of(Surface::Lit)
            .at(1.0)
            .reflecting(Reflection::HullProbe {
                reflectivity: 0.5,
                fresnel_base: 0.1,
            }));
        assert_eq!((probe.rate, probe.tint), (REFLECTION_RATE, [0.5, 0.1, 0.0]));
        let glass = row(&Material::of(Surface::Lit).reflecting(Reflection::Window {
            weight: 0.3,
            mode: [1.0, 0.0],
            glow: true,
            specular_bound: false,
        }));
        assert_eq!((glass.rate, glass.offset), (WINDOW_REFLECTION_RATE, 1.0));
        assert!(is_window_with_glow(&glass));
        let exempt = Material {
            zone: ZoneRole::Exempt,
            ..Material::of(Surface::AddPicture {
                tint: [1.0; 3],
                offset: 0.0,
                scale: 1.0,
            })
        };
        assert_eq!(row(&exempt).rate, ZONE_EXEMPT_RATE);
        let gated = row(&Material::of(Surface::LightCone {
            intensity: [1.0; 3],
            scale: 2.0,
            gated: true,
        }));
        assert_eq!(
            gated.rate, 1.0,
            "the surface's own rate stays without a clock"
        );
        assert_eq!(row(&Material::of(Surface::WaterFlag)).rate, WATER_FLAG_RATE);
    }

    #[test]
    fn a_water_header_names_its_family() {
        let header = row(&Material::of(Surface::Water {
            tint: [0.1, 0.2, 0.3],
            reflection: 0.4,
            power: 5.0,
            kind: 6.0,
        }));
        assert_eq!(header.program, [PROGRAM_WATER, 6.0]);
        assert!(is_water_of_kind(&header, 6.0));
        assert!(!is_water_of_kind(&header, 5.0));
    }

    #[test]
    fn glow_and_lighting_lower_to_the_words_the_shader_decodes() {
        use crate::mesh::material::{Glow, GlowSource, Lighting};
        let glow = |glow| glow_value(&Material::of(Surface::Lit).glowing(glow));
        assert_eq!(glow(Glow::NONE), 0.0);
        assert_eq!(glow(Glow::Constant(0.25)), 0.25);
        assert_eq!(
            glow(Glow::Texel {
                source: GlowSource::Second,
                channel: 3,
                scale: 2.0
            }),
            -(2.0 + 8.0 * (4.0 + 3.0))
        );
        assert_eq!(
            glow(Glow::Texel {
                source: GlowSource::PadMask,
                channel: 1,
                scale: 1.0
            }),
            -(1.0 + 8.0 * (12.0 + 1.0))
        );
        let lit = |ambient, sun| {
            lighting_roles(&Material::of(Surface::Lit).lit_by(Lighting {
                ambient,
                sun,
                colour_factor: false,
            }))
        };
        assert_eq!(lit(true, true), 0);
        assert_eq!(lit(false, true), slots::NO_AMBIENT);
        assert_eq!(lit(true, false), slots::NO_SUN);
        assert_eq!(lit(false, false), slots::EMISSIVE);
    }

    #[test]
    fn a_laid_row_is_found_by_the_program_it_runs() {
        let mine = |brightness| {
            row(&Material::of(Surface::MineRim {
                colour: [1.0; 3],
                brightness,
            }))
        };
        let rows = [
            mine(0.5),
            row(&Material::of(Surface::BombTint {
                colour: [0.0; 3],
                brightness: 1.0,
            })),
            mine(0.25),
        ];
        let found: Vec<u32> = rows_of(&rows, Program::MineRim)
            .map(ProgramRow::table_row)
            .collect();
        assert_eq!(found, [1, 3], "row 0 is the shader's `no row`");
        assert!(carries_any(
            &rows,
            &[Program::Electricity, Program::BombTint]
        ));
        assert!(!carries_any(&rows, &[Program::Electricity]));
        assert_eq!(live_row([1.0, 2.0, 3.0], 4.0), [1.0, 2.0, 3.0, 4.0]);
    }

    #[test]
    fn a_pad_bar_row_keeps_its_class_and_stops_being_the_plain_mask() {
        let mask = row(&Material::of(Surface::EmissiveAdd {
            kind: AddKind::AlphaMask,
            tint: [0.5; 3],
            scroll: 0.0,
        }));
        assert_eq!(pad_bar_class(&mask), None);
        for class in [PadClass::Offensive, PadClass::Defensive, PadClass::Other] {
            let bars = as_pad_bars(mask, class);
            assert_eq!(pad_bar_class(&bars), Some(class));
            assert!(!is_program(&bars, Program::EmissiveAlphaMask));
            assert_eq!((bars.tint, bars.scale), (mask.tint, mask.scale));
        }
    }

    #[test]
    fn the_2048_and_omega_programs_lower_to_the_lanes_their_loaders_wrote() {
        use oag_rcs::gcn::WeaponGlow;
        let glow = row(&Material::of(Surface::WeaponGlow {
            glow: WeaponGlow::BombHalo,
            constant: 1.0,
            speed: 0.5,
        }));
        assert_eq!(
            (glow.tint, glow.offset, glow.scale, glow.program),
            ([1.0; 3], 0.5, 1.0, [PROGRAM_WEAPON_GLOW, 5.0])
        );
        let fresnel = row(
            &Material::of(Surface::Lit).reflecting(Reflection::FresnelWindow {
                weight: 0.4,
                mode: [1.0, 0.0],
            }),
        );
        assert_eq!(
            (fresnel.tint, fresnel.scale, fresnel.rate, fresnel.program),
            (
                [0.4, 1.0, 0.0],
                1.0,
                WINDOW_REFLECTION_RATE,
                [PROGRAM_OMEGA_GLASS_FRESNEL, 0.0]
            )
        );
        let screen = row(&Material::of(Surface::EmissiveAdd {
            kind: AddKind::ScreenCell,
            tint: [1.0; 3],
            scroll: 0.25,
        }));
        assert_eq!(
            (screen.scale, screen.program),
            (0.25, [PROGRAM_SCREEN_CELL, 0.0])
        );
        let snow_spec = row(&Material::of(Surface::Constants {
            tint: [0.1; 3],
            offset: 2.0,
            scale: 3.0,
        })
        .at(4.0));
        assert_eq!((snow_spec.rate, snow_spec.program), (4.0, [0.0; 2]));
        let centre = |combine| {
            row(&Material::of(Surface::Chevron {
                colour: [0.0; 3],
                row: 0.0,
                scale: 1.0,
                combine,
            }))
            .program[1]
        };
        assert_eq!(
            [
                centre(ChevronCombine::Hd),
                centre(ChevronCombine::Lineage),
                centre(ChevronCombine::Centre)
            ],
            [0.0, 1.0, 2.0]
        );
    }

    #[test]
    fn the_weapon_looks_set_the_role_bits_the_shader_decodes() {
        let bits = |look| roles(&Material::of(Surface::Weapon(look)));
        assert_eq!(
            bits(WeaponLook::BombFire),
            slots::RIM_GLOW | slots::RIM_EDGE
        );
        assert_eq!(
            bits(WeaponLook::MissileCore),
            slots::RIM_GLOW | slots::CLOCK_SCROLL_RING
        );
        assert_eq!(roles(&Material::of(Surface::Ice)), slots::ICE);
        assert_eq!(roles(&Material::of(Surface::Lit)), 0);
    }
}
