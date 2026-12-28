//! The shader-row encoding of a [`Material`]: the one place that writes a glow-table row's
//! float program codes and rate-lane codes, and reads them back.
//!
//! `mesh.wesl` and `shade.wesl` find a surface's program by the row's `program` lanes and its
//! `rate` lane (the `PROGRAM_*` and `*_RATE` codes). A loader describes a surface as a
//! [`Material`] in `Model::materials`; [`rows`] lowers that list to the table the shader reads,
//! entry `i` to row `i + 1`, and the race asks a lowered row what it runs through [`Program`].
//! Nothing else builds an [`Emissive`], which `scripts/check-material-encoding.py` holds.

mod emissive;
mod looks;
mod programs;
pub mod slot_word;

pub use emissive::{
    Emissive, HULL_OVERLAY_RATE, REFLECTION_RATE, WINDOW_REFLECTION_RATE, ZONE_EXEMPT_RATE,
};
pub use looks::{look_bits, lower, lowered};
use oag_mesh::mesh::Model;
use oag_mesh::mesh::material::{
    AddKind, BombPart, ChevronCombine, GantryKind, GlowWeight, LobeMap, Material, PhongPicture,
    Reflection, Surface, WaveCombine, ZoneRole,
};
use oag_vex::pads::PadClass;
pub use programs::{
    ALPHA_EMISSIVE_SELF_GLOW, ALPHA_EMISSIVE_SPECULAR_FOURTH, ALPHA_EMISSIVE_SPECULAR_MAP,
};
use programs::{
    PROGRAM_BILLBOARD, PROGRAM_BOMB_TINT, PROGRAM_BUBBLE_FALL, PROGRAM_BULLET_GAUGE,
    PROGRAM_BW_GLASS, PROGRAM_CANNON_BOLT, PROGRAM_CAP_SCROLL, PROGRAM_CHEVRON,
    PROGRAM_CLOUD_OVERLAY, PROGRAM_CLOUD_PLATE, PROGRAM_CROWD, PROGRAM_CROWD_BUSTLE,
    PROGRAM_ELECTRICITY, PROGRAM_ELECTRICITY_AUDIO, PROGRAM_EMISSIVE_ADD,
    PROGRAM_EMISSIVE_ALPHA_MASK, PROGRAM_GANTRY_GLOW, PROGRAM_GANTRY_RAMP, PROGRAM_GRASS_GROUND,
    PROGRAM_GREYSCALE_COLOUR, PROGRAM_HEAT_HAZE, PROGRAM_HEX_LIGHTS, PROGRAM_HUD_GAUGE,
    PROGRAM_HUD_RAYS, PROGRAM_HULL_CHARGE_1, PROGRAM_HULL_CHARGE_2, PROGRAM_ICE_GLASS,
    PROGRAM_LAYER_OPACITY, PROGRAM_LCD_STRIPS, PROGRAM_LIGHTMAPPED_ADD, PROGRAM_LIGHTMAPPED_KEYED,
    PROGRAM_LIGHTMAPPED_SCROLL, PROGRAM_MEDAL, PROGRAM_MINE_RIM, PROGRAM_OMEGA_GLASS_FRESNEL,
    PROGRAM_OMEGA_ROCK, PROGRAM_OMEGA_SNOW, PROGRAM_PAD_BARS, PROGRAM_PANEL_MAP,
    PROGRAM_PICTURE_ADD, PROGRAM_PICTURE_ALPHA_EMISSIVE, PROGRAM_PLASMA_RIBBON,
    PROGRAM_REFLECT_MAP, PROGRAM_ROCK_BLEND, PROGRAM_SCREEN_CELL, PROGRAM_SCROLLER_GLOW,
    PROGRAM_SHIELD_LIGHTNING, PROGRAM_SHINE_MASK, PROGRAM_SNOW, PROGRAM_SPEC_MULT,
    PROGRAM_STATIC_HOLOGRAM, PROGRAM_TARMAC, PROGRAM_TRAFFIC, PROGRAM_TWIN_BLEND,
    PROGRAM_TWO_SCROLL, PROGRAM_UV_DISTORT, PROGRAM_UV_OVERLAY, PROGRAM_VERTEX_BLEND,
    PROGRAM_VITA_PHONG_SPEC_POW, PROGRAM_VITA_SHIP_PAINT, PROGRAM_VITA_TINTED_EMISSIVE,
    PROGRAM_WATER, PROGRAM_WATERFALL, PROGRAM_WEAPON_GLOW, SNOW_ICE_TUNNEL,
};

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
    RockBlend,
    ShineMask,
    TwinBlend,
    StaticHologram,
    GantryGlow,
    GantryRamp,
    EmissiveAdd,
    EmissiveAlphaMask,
    /// The light bars of a weapon pad of this class.
    PadBars(PadClass),
    IceGlass,
    ShieldLightning,
    PictureAlphaEmissive,
    HexLights,
    CloudPlate,
    GrassGround,
    CloudOverlay,
    HeatHaze,
    SpecMult,
    GreyscaleColour,
    LcdStrips,
    Traffic,
    TwoScroll,
    BubbleFall,
    UvDistort,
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
    Medal,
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
    HudGauge,
    HudRays,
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
            Self::RockBlend => PROGRAM_ROCK_BLEND,
            Self::ShineMask => PROGRAM_SHINE_MASK,
            Self::TwinBlend => PROGRAM_TWIN_BLEND,
            Self::StaticHologram => PROGRAM_STATIC_HOLOGRAM,
            Self::GantryGlow => PROGRAM_GANTRY_GLOW,
            Self::GantryRamp => PROGRAM_GANTRY_RAMP,
            Self::EmissiveAdd => PROGRAM_EMISSIVE_ADD,
            Self::EmissiveAlphaMask => PROGRAM_EMISSIVE_ALPHA_MASK,
            Self::PadBars(class) => PROGRAM_PAD_BARS[class as usize],
            Self::IceGlass => PROGRAM_ICE_GLASS,
            Self::ShieldLightning => PROGRAM_SHIELD_LIGHTNING,
            Self::PictureAlphaEmissive => PROGRAM_PICTURE_ALPHA_EMISSIVE,
            Self::HexLights => PROGRAM_HEX_LIGHTS,
            Self::CloudPlate => PROGRAM_CLOUD_PLATE,
            Self::GrassGround => PROGRAM_GRASS_GROUND,
            Self::CloudOverlay => PROGRAM_CLOUD_OVERLAY,
            Self::HeatHaze => PROGRAM_HEAT_HAZE,
            Self::SpecMult => PROGRAM_SPEC_MULT,
            Self::GreyscaleColour => PROGRAM_GREYSCALE_COLOUR,
            Self::LcdStrips => PROGRAM_LCD_STRIPS,
            Self::Traffic => PROGRAM_TRAFFIC,
            Self::TwoScroll => PROGRAM_TWO_SCROLL,
            Self::BubbleFall => PROGRAM_BUBBLE_FALL,
            Self::UvDistort => PROGRAM_UV_DISTORT,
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
            Self::Medal => PROGRAM_MEDAL,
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
            Self::HudGauge => PROGRAM_HUD_GAUGE,
            Self::HudRays => PROGRAM_HUD_RAYS,
        }
    }

    /// Whether `lane` is this program's code as the glow table's float lane carries it (the
    /// renderer's rounding band, `0.5` either side).
    #[must_use]
    pub fn reads(self, lane: f32) -> bool {
        (lane - self.code()).abs() < 0.5
    }
}

/// A row of a model's glow table that runs a program, the handle the race writes its live values
/// through ([`live_row`]) without naming a program code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProgramRow {
    index: u32,
}

impl ProgramRow {
    /// The row's index in the table as the shader reads it: row 0 is "no row", so a model's
    /// `materials[i]` is row `i + 1`.
    #[must_use]
    pub const fn table_row(self) -> u32 {
        self.index + 1
    }

    /// The index of the [`Material`] the row is lowered from, in
    /// [`Model::materials`](oag_mesh::mesh::Model::materials).
    #[must_use]
    pub const fn index(self) -> usize {
        self.index as usize
    }
}

/// The rows `materials` lower to that run `program`, in table order.
pub fn rows_of(materials: &[Material], program: Program) -> impl Iterator<Item = ProgramRow> + '_ {
    materials
        .iter()
        .enumerate()
        .filter(move |(_, material)| runs(material, program))
        .filter_map(|(index, _)| u32::try_from(index).ok().map(|index| ProgramRow { index }))
}

/// The rows of `materials` that draw the Detonator bomb's `part`, in table order.
pub fn rows_of_bomb(
    materials: &[Material],
    part: BombPart,
) -> impl Iterator<Item = ProgramRow> + '_ {
    rows_of(materials, Program::BombTint).filter(move |found| {
        materials
            .get(found.index as usize)
            .is_some_and(|m| matches!(m.surface, Surface::BombTint { part: p, .. } if p == part))
    })
}

/// The second lane of a [`Program::BombTint`] row: which of the five programs it runs.
const fn bomb_part_lane(part: BombPart) -> f32 {
    match part {
        BombPart::Body => 0.0,
        BombPart::Equalisers => 1.0,
        BombPart::Rays => 2.0,
        BombPart::GlowEdges => 3.0,
        BombPart::Lamps => 4.0,
    }
}

/// Whether any row `materials` lower to runs one of `programs`.
#[must_use]
pub fn carries_any(materials: &[Material], programs: &[Program]) -> bool {
    materials
        .iter()
        .any(|material| programs.iter().any(|&program| runs(material, program)))
}

/// Whether the row `material` lowers to runs `program`.
#[must_use]
pub fn runs(material: &Material, program: Program) -> bool {
    is_program(&row(material), program)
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

/// The class of weapon pad whose light bars `row` draws, if it draws any.
#[must_use]
pub fn pad_bar_class(row: &Emissive) -> Option<PadClass> {
    [PadClass::Offensive, PadClass::Defensive, PadClass::Other]
        .into_iter()
        .find(|&class| is_program(row, Program::PadBars(class)))
}

/// Whether `row` is a header of the water family `kind`.
#[must_use]
pub fn is_water_of_kind(row: &Emissive, kind: f32) -> bool {
    row.program == [PROGRAM_WATER, kind]
}

/// The glow table `materials` lowers to: entry `i` is the shader's row `i + 1`.
#[must_use]
pub fn rows(materials: &[Material]) -> Vec<Emissive> {
    materials.iter().map(row).collect()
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
    if let Some(class) = material.pad_bars {
        row.program[0] = Program::PadBars(class).code();
    }
    row
}

/// The entry's second lane on a magstrip: which combine `shade.wesl` runs.
const fn wave_combine_number(combine: WaveCombine) -> f32 {
    match combine {
        WaveCombine::Hd => 0.0,
        WaveCombine::Squared => 1.0,
        WaveCombine::SquaredAdd => 2.0,
        WaveCombine::Gcn => 3.0,
    }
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
        WeaponGlow::MissileCore => 10.0,
        WeaponGlow::MissileRays => 11.0,
        WeaponGlow::MissileShock => 12.0,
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
            combine,
            ..
        } => program(colour, floor, scale, [0.0, wave_combine_number(combine)]),
        Surface::ScrollerGlow {
            rate,
            streak,
            tile,
            hexagon,
        } => program(
            [rate[0], rate[1], streak],
            tile[0],
            tile[1],
            [PROGRAM_SCROLLER_GLOW, f32::from(u8::from(hexagon))],
        ),
        Surface::GlassSheen {
            constant,
            weight,
            gated,
        } => plain([weight, f32::from(u8::from(gated)), 0.0], constant, 1.0),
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
            grab_scale,
            bent,
        } => Emissive {
            rate: f32::from(u8::from(picture)),
            program: [0.0, f32::from(u8::from(bent))],
            ..plain(
                weight,
                if picture {
                    1.0
                } else {
                    diffuse_colour.unwrap_or(1.0)
                },
                grab_scale,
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
            alpha,
        } => program(
            colour,
            scroll_rate,
            state_scale,
            [0.0, alpha.unwrap_or(0.0)],
        ),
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
        Surface::IceTunnel {
            pale,
            exponent,
            scale,
        } => program(pale, exponent, scale, [PROGRAM_SNOW, SNOW_ICE_TUNNEL]),
        Surface::RockBlend {
            tint,
            spec_power,
            floor,
        } => program(
            tint,
            spec_power,
            if floor { 1.0 } else { 0.0 },
            [PROGRAM_ROCK_BLEND, 0.0],
        ),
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
        Surface::Gantry {
            rates,
            scroll,
            kind,
        } => match kind {
            GantryKind::Glow { bias, masked } => program(
                rates,
                scroll,
                bias,
                [PROGRAM_GANTRY_GLOW, f32::from(u8::from(masked))],
            ),
            GantryKind::Film { alpha } => program(rates, scroll, alpha, [PROGRAM_GANTRY_GLOW, 2.0]),
            GantryKind::Ramp => program(rates, scroll, 0.0, [PROGRAM_GANTRY_RAMP, 0.0]),
        },
        Surface::GantryColour { tint } => plain(tint, 0.0, 1.0),
        Surface::PictureAlphaEmissive { tint, specular_map } => program(
            tint,
            0.0,
            1.0,
            [
                PROGRAM_PICTURE_ALPHA_EMISSIVE,
                match specular_map {
                    LobeMap::None => 0.0,
                    LobeMap::Third => ALPHA_EMISSIVE_SPECULAR_MAP,
                    LobeMap::Fourth => ALPHA_EMISSIVE_SPECULAR_FOURTH,
                    LobeMap::FourthSelfGlow => ALPHA_EMISSIVE_SELF_GLOW,
                },
            ],
        ),
        Surface::HexLights { tint, speed } => program(tint, speed, 0.0, [PROGRAM_HEX_LIGHTS, 0.0]),
        Surface::HexGlow { tint } => program(tint, 0.0, 0.0, [PROGRAM_HEX_LIGHTS, 0.0]),
        Surface::CloudPlate { specular, rate } => {
            program(specular, rate, 0.0, [PROGRAM_CLOUD_PLATE, 0.0])
        }
        Surface::CloudOverlay {
            tint,
            first,
            second,
            rise,
        } => program(tint, rise, first, [PROGRAM_CLOUD_OVERLAY, second]),
        Surface::HeatHaze {
            gain,
            wobble,
            tile,
            rate,
        } => program(gain, wobble, tile, [PROGRAM_HEAT_HAZE, rate]),
        Surface::SpecMult {
            specular,
            reflect,
            emissive,
        } => program(specular, reflect, emissive, [PROGRAM_SPEC_MULT, 0.0]),
        Surface::GreyscaleColour { vita } => program(
            [0.0; 3],
            vita.map_or(0.0, |v| v.power),
            0.0,
            [
                PROGRAM_GREYSCALE_COLOUR,
                vita.map_or(0.0, |v| if v.grazing { 2.0 } else { 1.0 }),
            ],
        ),
        Surface::LcdStrips { alpha } => program([0.0; 3], 0.0, alpha, [PROGRAM_LCD_STRIPS, 0.0]),
        Surface::GrassGround { tint, scale } => {
            program(tint, scale, 0.0, [PROGRAM_GRASS_GROUND, 0.0])
        }
        Surface::Traffic {
            lights,
            exponent,
            intensity,
            rate,
        } => program(lights, exponent, intensity, [PROGRAM_TRAFFIC, rate]),
        Surface::TwoScroll { first, second, sum } => program(
            [first[0], first[1], second[0]],
            second[1],
            0.0,
            [PROGRAM_TWO_SCROLL, if sum { 1.0 } else { 0.0 }],
        ),
        Surface::BubbleFall {
            rate,
            second_rate,
            scale,
            gain,
        } => program(
            [rate[0], rate[1], second_rate],
            gain,
            scale,
            [PROGRAM_BUBBLE_FALL, 0.0],
        ),
        Surface::UvDistort {
            tint,
            distortion,
            diffuse_scale,
        } => program(tint, distortion, diffuse_scale, [PROGRAM_UV_DISTORT, 0.0]),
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
        Surface::Medal {
            diffuse,
            diffuse_add,
        } => program(diffuse, diffuse_add, 1.0, [PROGRAM_MEDAL, 0.0]),
        Surface::MedalSpecular { specular, exponent } => {
            program(specular, exponent, 1.0, [0.0, 0.0])
        }
        Surface::MedalRig { direction, ambient } => {
            program(direction, ambient[0], ambient[1], [0.0, ambient[2]])
        }
        Surface::MedalSun { colour } => program(colour, 0.0, 1.0, [0.0, 0.0]),
        Surface::BombTint {
            colour,
            value,
            part,
        } => program(
            colour,
            value,
            1.0,
            [PROGRAM_BOMB_TINT, bomb_part_lane(part)],
        ),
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
        Surface::HudGauge {
            colour,
            flow,
            mask_shift,
            opacity,
        } => program(colour, flow, mask_shift, [PROGRAM_HUD_GAUGE, opacity]),
        Surface::HudRays {
            colour,
            brightness,
            speed,
        } => program(colour, brightness, speed, [PROGRAM_HUD_RAYS, 0.0]),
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
            noise_fifth,
        } => program(
            [f32::from(u8::from(noise_fifth)), 0.0, 0.0],
            uv_scale,
            rate,
            [PROGRAM_CROWD_BUSTLE, strength],
        ),
        Surface::CapScroll {
            rate: [u, v],
            weight,
            tint,
        } => program(
            tint,
            u,
            v,
            [
                PROGRAM_CAP_SCROLL,
                match weight {
                    GlowWeight::DiffuseAlpha => 0.0,
                    GlowWeight::BothAlphas => 1.0,
                    GlowWeight::VertexColour => 2.0,
                },
            ],
        ),
        Surface::Waterfall {
            emissive: [eu, ev],
            alpha: [au, av],
        } => program([eu, ev, au], av, 0.0, [PROGRAM_WATERFALL, 0.0]),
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
        Surface::MagneticShield { squared_coverage } => program(
            [0.0; 3],
            0.0,
            1.0,
            [
                PROGRAM_SHIELD_LIGHTNING,
                if squared_coverage { 2.0 } else { 1.0 },
            ],
        ),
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
        Surface::VitaPhongSpecPow {
            tint,
            picture,
            shadow_lobe,
        } => {
            let (kind, rate, stretch) = match picture {
                PhongPicture::None => (0.0, 0.0, 0.0),
                PhongPicture::Glow => (1.0, 0.0, 0.0),
                PhongPicture::Specular => (2.0, 0.0, 0.0),
                PhongPicture::SpecularAlphaGlow => (3.0, 0.0, 0.0),
                PhongPicture::SelfGlow => (4.0, 0.0, 0.0),
                PhongPicture::ScrolledGlow { stretch, rate } => (5.0, rate, stretch),
                PhongPicture::NormalAlphaCovers => (6.0, 0.0, 0.0),
                PhongPicture::Mirror => (7.0, 0.0, 0.0),
            };
            let plain = if shadow_lobe { 0.0 } else { 8.0 };
            program(
                tint,
                rate,
                stretch,
                [PROGRAM_VITA_PHONG_SPEC_POW, kind + plain],
            )
        }
        Surface::VitaShipPaint {
            shiny,
            exponent,
            rim,
        } => program(
            [if shiny { 1.0 } else { 0.0 }, exponent, rim],
            0.0,
            0.0,
            [PROGRAM_VITA_SHIP_PAINT, 0.0],
        ),
        Surface::VitaTintedEmissive { tint, per_vertex } => {
            let vertex = if per_vertex { 1.0 } else { 0.0 };
            program(tint, 0.0, 0.0, [PROGRAM_VITA_TINTED_EMISSIVE, vertex])
        }
        Surface::AlphaGlow { tint } => program(tint, 0.0, 0.0, [PROGRAM_VITA_TINTED_EMISSIVE, 2.0]),
        Surface::VertexBlend => program([0.0; 3], 0.0, 0.0, [PROGRAM_VERTEX_BLEND, 0.0]),
        Surface::Tarmac {
            emissive_picture,
            dirt_weight,
            specular_power,
        } => program(
            [
                if emissive_picture { 1.0 } else { 0.0 },
                dirt_weight,
                specular_power,
            ],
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
            // The offset lane is the overlay's `u` rate, the scale lane its `v`.
            if kind == AddKind::GradientCell {
                scroll
            } else {
                0.0
            },
            if kind == AddKind::GradientCell {
                0.0
            } else {
                scroll
            },
            [
                match kind {
                    AddKind::EmissiveAdd | AddKind::VertexTinted | AddKind::MaskByBaseAlpha => {
                        PROGRAM_EMISSIVE_ADD
                    }
                    AddKind::AlphaMask => PROGRAM_EMISSIVE_ALPHA_MASK,
                    AddKind::PictureAdd
                    | AddKind::PictureByAlpha
                    | AddKind::PictureAlpha
                    | AddKind::OwnPicture => PROGRAM_PICTURE_ADD,
                    AddKind::ReflectMap => PROGRAM_REFLECT_MAP,
                    AddKind::ScreenCell | AddKind::GradientCell => PROGRAM_SCREEN_CELL,
                },
                match kind {
                    AddKind::PictureByAlpha | AddKind::VertexTinted => 1.0,
                    AddKind::MaskByBaseAlpha => 2.0,
                    AddKind::PictureAlpha => 2.0,
                    AddKind::OwnPicture => 3.0,
                    _ => 0.0,
                },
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

/// A 64-bit FNV-1a digest of what the renderer reads of a built model: every vertex, the
/// indices, each draw's range and texture, the lowered glow-table rows and the per-material
/// tables. Two builds with the same digest hand the GPU the same bytes.
#[must_use]
pub fn shader_bytes_digest(model: &Model) -> u64 {
    let model = &*lowered(model);
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let mut eat = |bytes: &[u8]| {
        for &b in bytes {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    eat(bytemuck::cast_slice(&model.vertices));
    eat(bytemuck::cast_slice(&model.indices));
    for list in [
        &model.draws,
        &model.alpha_tested_draws,
        &model.transparent_draws,
    ] {
        for draw in list {
            eat(&draw.range.start.to_le_bytes());
            eat(&draw.range.end.to_le_bytes());
            eat(&draw.texture.map_or(u64::MAX, |t| t as u64).to_le_bytes());
        }
        eat(&[0xff]);
    }
    for row in model.materials.iter().map(row) {
        for v in row
            .tint
            .iter()
            .chain(&[row.offset, row.scale, row.rate])
            .chain(&row.program)
        {
            eat(&v.to_bits().to_le_bytes());
        }
    }
    eat(bytemuck::cast_slice(&model.material_slots));
    for v in &model.material_specular_exponent {
        eat(&v.to_bits().to_le_bytes());
    }
    // A per-slot model's looks, one glow value a slot (`Model::looks`).
    if !model.material_slots.is_empty() {
        for look in &model.looks {
            eat(&slot_word::glow_value(look).to_bits().to_le_bytes());
        }
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::programs::{
        PROGRAM_CAP_SCROLL, PROGRAM_OMEGA_GLASS_FRESNEL, PROGRAM_SCREEN_CELL, PROGRAM_WATER,
        PROGRAM_WEAPON_GLOW,
    };
    use super::*;

    #[test]
    fn a_surface_lowers_to_the_row_its_loader_wrote() {
        let cap = row(&Material::of(Surface::CapScroll {
            rate: [0.0, 0.25],
            weight: GlowWeight::DiffuseAlpha,
            tint: [1.0; 3],
        }));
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
    fn a_laid_row_is_found_by_the_program_it_runs() {
        let mine = |brightness| {
            Material::of(Surface::MineRim {
                colour: [1.0; 3],
                brightness,
            })
        };
        let rows = [
            mine(0.5),
            Material::of(Surface::BombTint {
                colour: [0.0; 3],
                value: 1.0,
                part: BombPart::Rays,
            }),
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
        let material = Material::of(Surface::EmissiveAdd {
            kind: AddKind::AlphaMask,
            tint: [0.5; 3],
            scroll: 0.0,
        });
        let mask = row(&material);
        assert!(is_program(&mask, Program::EmissiveAlphaMask));
        for class in [PadClass::Offensive, PadClass::Defensive, PadClass::Other] {
            let bars = row(&Material {
                pad_bars: Some(class),
                ..material
            });
            assert!(is_program(&bars, Program::PadBars(class)));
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
        // The same mode, its cell scrolled along `u` (the offset lane) in place of `v`.
        let gradient = row(&Material::of(Surface::EmissiveAdd {
            kind: AddKind::GradientCell,
            tint: [1.0; 3],
            scroll: 0.25,
        }));
        assert_eq!(
            (gradient.offset, gradient.scale, gradient.program),
            (0.25, 0.0, [PROGRAM_SCREEN_CELL, 0.0])
        );
        let waterfall = row(&Material::of(Surface::Waterfall {
            emissive: [0.0, 0.1],
            alpha: [0.2, 0.3],
        }));
        assert_eq!(
            (waterfall.tint, waterfall.offset, waterfall.program),
            ([0.0, 0.1, 0.2], 0.3, [PROGRAM_WATERFALL, 0.0])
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
}
