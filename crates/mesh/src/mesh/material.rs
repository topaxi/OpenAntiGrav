//! What one draw's surface is, in the words of the recovered program.
//!
//! A [`Material`] is plain data a loader builds; [`encode`] is the one place that turns it into
//! the glow-table row the shader reads (`mesh.wesl`'s `Emissives`), so a program's float code,
//! its lane layout and the rate-lane codes are written once. Every program here was recovered
//! whole from an original shader; a title that runs the same program shares the variant and
//! keeps its own numbers in the fields (`docs/architecture/adr/0123-the-engine-owns-what-is-drawn-and-wgpu-draws-it.md`,
//! decision 2). Wipeout HD's and Pulse's loaders build these; 2048 and Omega still write rows
//! directly (ADR-0123 step 2b).

mod census;
pub mod encode;

pub use census::MixedDraw;

/// A shader program, or the plain additive layer a row without one carries.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Surface {
    /// Lit by the circuit's rig. Carries nothing in its row unless [`Material::reflection`] or
    /// [`Material::zone`] does.
    Lit,
    /// The plain glow: the second picture added to the albedo, scrolled by `(v + offset) *
    /// scale` and [`Material::speed`] (`mesh::rcs::emissive`).
    AddPicture {
        tint: [f32; 3],
        offset: f32,
        scale: f32,
    },
    /// HD's magstrip wave (`mesh::rcs::mag_wave`): the emissive picture dodged by a scrolling
    /// wave texture; [`Material::speed`] is 1.
    MagWave {
        colour: [f32; 3],
        floor: f32,
        scale: f32,
        /// The strip-floor combine of `mag_effect_loop_opaque` and `mageffectloop`.
        looped: bool,
    },
    /// The glass family's facing-ramp combine, whose row carries its constant
    /// (`mesh::rcs::glass_sheen`).
    GlassSheen { constant: f32 },
    /// HD's light cone (`mesh::rcs::light_cone`): `K` the intensity, `s` the scale; `gated`
    /// says the diffuse alpha gates it.
    LightCone {
        intensity: [f32; 3],
        scale: f32,
        gated: bool,
    },
    /// HD's pad materials: the `_ne` mask times `W_Cycle` (`mesh::rcs::pad_ne`).
    PadNe { colour: [f32; 3] },
    /// Vineta K's tunnel glass, which reads the behind-the-glass target
    /// (`mesh::rcs::refraction`). `picture` says the weight rides the picture's own scale.
    Refraction {
        weight: [f32; 3],
        picture: bool,
        diffuse_colour: Option<f32>,
        picture_scale: f32,
    },
    /// A further row of a multi-row program: the program's own constants, read by the row
    /// before it (water taps' colours, snow's specular colours, ice's three colours, a window's
    /// glow colour).
    Constants {
        tint: [f32; 3],
        offset: f32,
        scale: f32,
    },
    /// A water material drawn lit by vertex colour with no taps: the shader branch is
    /// `slots::ICE` with the water family's rate-lane code.
    WaterFlag,
    /// An iridescent hull overlay `2 * Colour * picture * ramp(N.V)` (`mesh::rcs::hull_overlay`).
    HullOverlay { colour: f32 },
    /// The damage lights of a magstrip-role material (`mesh::rcs::damage_lights`).
    DamageLights {
        colour: [f32; 3],
        scroll_rate: f32,
        state_scale: f32,
    },
    /// `cf_vex_billboard`: the first texture times `k * (glow.a + light * glow.rgb)`.
    Billboard { k: f32, v_scale: f32, u_scale: f32 },
    /// `glasstest`: the second texture multiplies the lit sum and the specular.
    BwGlass,
    /// `cf_chevron_pulse` (`mesh::rcs::chevron_pulse`).
    Chevron {
        colour: [f32; 3],
        row: f32,
        scale: f32,
    },
    /// `sebenco_snow`'s first row; its two specular colours follow as [`Self::Constants`].
    Snow {
        pale: [f32; 3],
        snow_exponent: f32,
        scale: f32,
        rock_exponent: f32,
    },
    /// `nr_twinblend`: the wipe scrolls at `rate` (`mesh::rcs::twin_blend`).
    TwinBlend { rate: f32 },
    /// `dc_hologramwithstatic` (`mesh::rcs::static_hologram`).
    StaticHologram {
        advert_rate: f32,
        static_rate: f32,
        alpha: f32,
    },
    /// HD's emissive-in-alpha families; `specular_map` says the third binding is the specular
    /// map (`mesh::rcs::alpha_emissive`).
    PictureAlphaEmissive { tint: [f32; 3], specular_map: bool },
    /// The first of the two rows of HD's `uvdistortion_*plusoverlay*` banner.
    UvOverlayColour { teal: [f32; 3], distortion: f32 },
    /// The second of its two rows.
    UvOverlayLayers {
        cloud_scroll: f32,
        cloud_scale: f32,
        logo_scroll: f32,
        logo_scale: f32,
    },
    /// A water header (HD's families, the Pulse enhanced sea): `kind` is the family the shader
    /// branches on, `tint` the colour or the three tap weights, `reflection` and `power` the
    /// lanes `mesh::rcs::water` documents. [`Material::speed`] carries the sea fog on the
    /// enhanced sea.
    Water {
        tint: [f32; 3],
        reflection: f32,
        power: f32,
        kind: f32,
    },
    /// One scrolled tap of a water header; `specular` rides the row's program lanes.
    WaterTap {
        scale: [f32; 2],
        scroll: [f32; 2],
        weight: f32,
        specular: [f32; 2],
    },
    /// The Detonator mine's Fresnel rim (`mesh::rcs::mine_rim`).
    MineRim { colour: [f32; 3], brightness: f32 },
    /// The Detonator bomb parts that carry a colour and a brightness (`mesh::rcs::bomb_tint`).
    BombTint { colour: [f32; 3], brightness: f32 },
    /// The Detonator mine's electricity ring (`mesh::rcs::electricity`).
    Electricity {
        colour: [f32; 3],
        volume: f32,
        tempo: f32,
        power: f32,
    },
    /// The second row of the electricity ring.
    ElectricityAudio { tint: [f32; 3], pitch_offset: f32 },
    /// The cannon's gauge segments (`mesh::rcs::bullet_gauge`).
    BulletGauge { colour: [f32; 3], fill: f32 },
    /// The Detonator plasma shells; `second` picks `Charge2` (`mesh::rcs::hull_charge`).
    HullCharge { second: bool },
    /// The Detonator cannon bolt (`mesh::rcs::cannon_bolt`).
    CannonBolt { tint: [f32; 3], fresnel: f32 },
    /// A lightmapped slot's emissive added after the light; `fourth` says the picture is
    /// bound fourth (`mesh::rcs::lightmapped_emissive`).
    LightmappedAdd { tint: [f32; 3], fourth: bool },
    /// The lightmapped scrolling families.
    LightmappedScroll {
        tint: [f32; 3],
        offset: f32,
        scale: f32,
        speed: f32,
        uv_scale: f32,
    },
    /// The lightmapped families whose curve is authored; `row` is its animation-table row.
    LightmappedKeyed {
        tint: [f32; 3],
        offset: f32,
        scale: f32,
        row: f32,
    },
    /// `cf_plasma_glow2` ribbons (`mesh::rcs::plasma_ribbon`).
    PlasmaRibbon {
        tint: [f32; 3],
        noise_scale: f32,
        rate: f32,
        threshold: f32,
    },
    /// A billboard layer whose opacity its material's curve plays; `curve` is the
    /// animation-table row (`mesh::rcs::layer_opacity`).
    LayerOpacity { curve: f32 },
    /// `nr_crowd_bustle` (`mesh::rcs::crowd_bustle`).
    CrowdBustle {
        uv_scale: f32,
        rate: f32,
        strength: f32,
    },
    /// `cf_laserrail_cap` (`mesh::rcs::cap_scroll`).
    CapScroll { rate: f32 },
    /// The PSP hull's alpha-weighted extra pass (`mesh::shine_pass`).
    ShineMask,
    /// One of the weapon effects whose look is chosen by role bits of the slot word and not by
    /// a program row (`mesh::rcs::rim_glow`).
    Weapon(WeaponLook),
    /// HD's `nr_billboardholographicscanlines` in its inline-literal shape; its rows are
    /// [`Self::Constants`] (`mesh::rcs::holo_billboard`).
    HoloBillboard,
    /// The first row of `nr_billboardholographicscanlines`: the two clock rates, and whether the
    /// two layers share one coordinate pair (`mesh::rcs::holo_billboard`).
    HoloRates { rates: [f32; 3], single_pair: bool },
    /// The second row: the scanline tint and scale, the layer's `v` scale, the alpha boost and
    /// the desaturation.
    HoloLayer {
        tint: [f32; 3],
        scan_scale: f32,
        layer_v: f32,
        alpha_boost: f32,
        desaturate: f32,
    },
    /// The Sebenco ice pool; its three colours are [`Self::Constants`] rows (`mesh::rcs::ice`).
    Ice,
    /// The glass family's facing ramp, whose slot word carries the role and no row
    /// (`mesh::rcs::glass_sheen`).
    FacingRampSheen,
    /// 2048's `2048_shipshield_old` shell on HD's scroll reading (`mesh::rcs::shield_scroll`).
    ShieldLightning { rate: f32 },
}

/// The weapon effects whose shell is picked by role bits and not by a program row: the rim
/// shaded glows, the clock-scrolled explosion rings, and the shapes made of both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeaponLook {
    /// The Leach ball's glow.
    RimGlow,
    /// The Plasma bolt's head.
    RimEdge,
    /// The Plasma explosion ring.
    PlasmaRing,
    /// The Plasma explosion halo.
    PlasmaHalo,
    /// The Plasma explosion's sphere.
    PlasmaSphere,
    /// The laid Bomb's fire.
    BombFire,
    /// The laid Bomb's halo.
    BombHalo,
    /// The Bomb's shock ring.
    BombShock,
    /// The Missile's core.
    MissileCore,
    /// The Missile's rays.
    MissileRays,
    /// The Missile's shock ring.
    MissileShock,
}

/// A reflection a hull or a window takes, which the shader finds by the rate lane.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Reflection {
    #[default]
    None,
    /// A hull reading the environment probe (`mesh::rcs::probe_lit`).
    HullProbe {
        reflectivity: f32,
        fresnel_base: f32,
    },
    /// Scenery glass reading the circuit's sky map (`mesh::rcs::window_glass`). `glow` says a
    /// second row of colour follows; `specular_bound` that the specular map is bound second.
    Window {
        weight: f32,
        mode: [f32; 2],
        glow: bool,
        specular_bound: bool,
    },
}

/// Whether the Zone grade reaches the surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ZoneRole {
    #[default]
    Graded,
    /// A surface that takes no Zone grade (the start gantry's board quad).
    Exempt,
}

/// Where a texel-sourced glow mask is read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlowSource {
    /// The coverage alpha the shader already resolves for the surface.
    Coverage,
    /// The second texture's sample (the emissive picture, scrolled where the surface adds it).
    Second,
    /// The first texture's sample.
    First,
    /// The pad's third binding, the `_ne` mask.
    PadMask,
}

/// What a surface writes into the scene target's alpha, which the bloom gates on
/// (`docs/rendering/glow-mask.md`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Glow {
    /// A constant in `0..=1` the program writes; `0` blooms nothing.
    Constant(f32),
    /// One channel of a texel times `scale`.
    Texel {
        source: GlowSource,
        channel: u8,
        scale: f32,
    },
}

impl Glow {
    /// Blooms nothing.
    pub const NONE: Self = Self::Constant(0.0);
}

impl Default for Glow {
    fn default() -> Self {
        Self::NONE
    }
}

/// Which of the light inputs a surface's program is fed. A program fed neither the constant
/// ambient nor the sun is emissive (`slots::NO_AMBIENT`, `slots::NO_SUN`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lighting {
    /// The program takes `constantAmbientColour`.
    pub ambient: bool,
    /// The program takes the directional light.
    pub sun: bool,
    /// The chunk's `VertexColour1` is a factor on the light and not a sun mask.
    pub colour_factor: bool,
}

impl Lighting {
    /// Takes the ambient and the sun, with the vertex colour as the sun mask.
    pub const LIT: Self = Self {
        ambient: true,
        sun: true,
        colour_factor: false,
    };
}

impl Default for Lighting {
    fn default() -> Self {
        Self::LIT
    }
}

/// One surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Material {
    pub surface: Surface,
    pub glow: Glow,
    pub lighting: Lighting,
    /// The clock the row runs at, where its program takes one; `0` is still and `1` the
    /// scene's own clock.
    pub speed: f32,
    pub reflection: Reflection,
    pub zone: ZoneRole,
}

impl Material {
    /// `surface`, still, with no reflection, graded by Zone.
    #[must_use]
    pub const fn of(surface: Surface) -> Self {
        Self {
            surface,
            glow: Glow::NONE,
            lighting: Lighting::LIT,
            speed: 0.0,
            reflection: Reflection::None,
            zone: ZoneRole::Graded,
        }
    }

    /// The same surface at clock `speed`.
    #[must_use]
    pub const fn at(mut self, speed: f32) -> Self {
        self.speed = speed;
        self
    }

    /// The same surface with `reflection`.
    #[must_use]
    pub const fn reflecting(mut self, reflection: Reflection) -> Self {
        self.reflection = reflection;
        self
    }

    /// The same surface writing `glow`.
    #[must_use]
    pub const fn glowing(mut self, glow: Glow) -> Self {
        self.glow = glow;
        self
    }

    /// The same surface fed `lighting`.
    #[must_use]
    pub const fn lit_by(mut self, lighting: Lighting) -> Self {
        self.lighting = lighting;
        self
    }
}
