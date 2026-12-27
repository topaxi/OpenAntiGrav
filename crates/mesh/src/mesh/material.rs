//! What one draw's surface is, in the words of the recovered program.
//!
//! A [`Material`] is plain data a loader builds; [`encode`] is the one place that turns it into
//! the glow-table row the shader reads (`mesh.wesl`'s `Emissives`), so a program's float code,
//! its lane layout and the rate-lane codes are written once. Every program here was recovered
//! whole from an original shader; a title that runs the same program shares the variant and
//! keeps its own numbers in the fields (`docs/architecture/adr/0123-the-engine-owns-what-is-drawn-and-wgpu-draws-it.md`,
//! decision 2). Every title's loader builds these, and [`encode::Program`] is how the race asks a
//! laid row what it runs.

mod census;

pub use census::MixedDraw;

/// How a [`Surface::MagWave`] combines its emissive picture `e` and wave `w`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaveCombine {
    /// HD's: `e / (1 - mix(e, w, a) * Colour)` on the sampled texels.
    Hd,
    /// 2048's `mageffect08`: HD's dodge with `e` and `w` squared first.
    Squared,
    /// 2048's `mageffect_modded`: `e + mix(e, w * colour, a)`, both squared.
    SquaredAdd,
    /// Omega's: `e / max(1 - mix(e, w, a) * Colour, floor * e, 0.0001)` on the decoded texels,
    /// `floor` being [`Surface::MagWave::floor`]. The emissive and wave are bound fifth and
    /// sixth, the third holding the normal map.
    Gcn,
}

/// The five drawn parts of the Detonator bomb, each its own program (`mesh::rcs::bomb_tint`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BombPart {
    /// The core.
    Body,
    /// The plates round it.
    Equalisers,
    /// The lit pentagon in the middle of each plate.
    Lamps,
    /// The streaks standing out of the plates.
    Rays,
    /// The ring that faces the camera.
    GlowEdges,
}

impl BombPart {
    /// Whether the part's program reads a tangent-space normal map.
    #[must_use]
    pub const fn reads_normal_map(self) -> bool {
        matches!(self, Self::Body | Self::Equalisers)
    }
}

/// Which of the two gantry hologram programs a [`Surface::Gantry`] head row runs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GantryKind {
    /// The blended halo and strip: `colour` at `(overlay + bias) * mask`.
    Glow { bias: f32, masked: bool },
    /// The strip's glass: black at a constant alpha.
    Film { alpha: f32 },
    /// The lettering: a facing ramp, its probe reflection and the overlay.
    Ramp,
}

/// 2048's own reading of `nr_greyscale2colour`: the cells come from the third binding at the
/// second coordinate pair.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VitaCells {
    /// The mix weight is `sat(2.998 (1 - N.V))`; otherwise `N.V`.
    pub grazing: bool,
    /// The sun's Phong power, `0.0` for a program with no specular.
    pub power: f32,
}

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
        /// How the two pictures are combined.
        combine: WaveCombine,
    },
    /// 2048's `scroller_glow_v3`/`_v4` (`mesh::rcs::psp2::fragment_clock`): the colour picture
    /// scrolled at `rate` a second, its `u` squeezed by `streak`; `hexagon` screens in a second
    /// picture at `uv * tile`.
    ScrollerGlow {
        rate: [f32; 2],
        streak: f32,
        tile: [f32; 2],
        hexagon: bool,
    },
    /// The glass family's facing-ramp combine, whose row carries its constant and the
    /// sky reflection's weight (`mesh::rcs::glass_sheen`). `gated` says the program also
    /// multiplies the reflection by the grid's red.
    GlassSheen {
        constant: f32,
        weight: f32,
        gated: bool,
    },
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
        /// The factor on the grab, after the program's closing `/2` where it has one.
        grab_scale: f32,
        /// Whether the sample point and the light take the program's A/G normal map, bound
        /// third (`psp2::refraction`).
        bent: bool,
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
        /// The alpha a program that writes a constant leaves; `None` keeps the picture's.
        alpha: Option<f32>,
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
        combine: ChevronCombine,
    },
    /// `sebenco_snow`'s first row; its two specular colours follow as [`Self::Constants`].
    Snow {
        pale: [f32; 3],
        snow_exponent: f32,
        scale: f32,
        rock_exponent: f32,
    },
    /// `cf_icetunnel`'s first row (`mesh::rcs::ice_tunnel`); its specular colour and the ice's
    /// colour follow as [`Self::Constants`].
    IceTunnel {
        pale: [f32; 3],
        exponent: f32,
        scale: f32,
    },
    /// Tech de Ra's rock (`mesh::rcs::rock_blend`): the sand's tint and the specular exponent of a
    /// blend, or the floor's tint. A blend's rock tint and specular colour follow as
    /// [`Self::Constants`].
    RockBlend {
        tint: [f32; 3],
        spec_power: f32,
        floor: bool,
    },
    /// `nr_twinblend`: the wipe scrolls at `rate` (`mesh::rcs::twin_blend`).
    TwinBlend { rate: f32 },
    /// `nr_greyscale2colour`: the art, greyed and patterned by the cells (`mesh::rcs::banner_art`).
    /// `vita` is `None` for HD's program and 2048's own law otherwise.
    GreyscaleColour { vita: Option<VitaCells> },
    /// `nr_lcd_strips_alpha`: the art lit and glinted through its noise, blended at `alpha`.
    LcdStrips { alpha: f32 },
    /// `dc_hologramwithstatic` (`mesh::rcs::static_hologram`).
    StaticHologram {
        advert_rate: f32,
        static_rate: f32,
        alpha: f32,
    },
    /// Tech De Ra's gantry holograms (`mesh::rcs::gantry_hologram`): the head row, its `rates`
    /// `[stretch, drift, tile]`; the [`Surface::GantryColour`] rows follow it.
    Gantry {
        rates: [f32; 3],
        scroll: f32,
        kind: GantryKind,
    },
    /// One colour of a [`Surface::Gantry`] entry.
    GantryColour { tint: [f32; 3] },
    /// HD's emissive-in-alpha families, and the binding of the map that weights their specular
    /// (`mesh::rcs::alpha_emissive`).
    PictureAlphaEmissive {
        tint: [f32; 3],
        specular_map: LobeMap,
    },
    /// HD's `uvdistortion_diff_vertexcol`: `VertexColour1 tint clouds diffuse.a` added to the
    /// lit diffuse, sampled at `diffuse_scale` times the coordinate (`mesh::rcs::uv_overlay`).
    UvDistort {
        tint: [f32; 3],
        distortion: f32,
        diffuse_scale: f32,
    },
    /// HD's `animhexlights`, the first of its two rows: the lit diffuse's `tint`, and the glow's
    /// scroll `speed` along `u`, in texture units a second (`mesh::rcs::cap_scroll`).
    HexLights { tint: [f32; 3], speed: f32 },
    /// The second: the glow's `tint`.
    HexGlow { tint: [f32; 3] },
    /// HD's `clouds` plate (`rcs::layered_ground`): the picture scrolling `rate` a second along
    /// `u`, its alpha the mask on the second coordinate set, its specular colour `specular`
    /// times the picture.
    CloudPlate { specular: [f32; 3], rate: f32 },
    /// HD's `wes_grassvariant`: the albedo times the third binding, read at `scale` times the
    /// coordinate, plus `tint`.
    GrassGround { tint: [f32; 3], scale: f32 },
    /// HD's `tech_de_ra_cloud_effect` (`rcs::layered_ground`): the albedo and the third binding,
    /// scrolled at `first` and `second` along `u` and both at `rise` along `v` (texture units a
    /// second), overlaid on each other and then on `tint`; its alpha is the mask on the second
    /// coordinate set.
    CloudOverlay {
        tint: [f32; 3],
        first: f32,
        second: f32,
        rise: f32,
    },
    /// HD's `emissive_alpha_heathaze_*` (`rcs::layered_ground`): the picture times `gain`, unlit,
    /// its coordinate shifted by up to `wobble` hundredths by the noise bound third, read at
    /// `tile` times the coordinate and scrolling `rate` a second.
    HeatHaze {
        gain: [f32; 3],
        wobble: f32,
        tile: f32,
        rate: f32,
    },
    /// HD's `lambert_spec_*mult*` (`rcs::spec_mult`): the specular's colour, the sky reflection's
    /// weight, both gated by the picture's alpha, and the weight of the emissive map bound third
    /// (`0` where the program has none).
    SpecMult {
        specular: [f32; 3],
        reflect: f32,
        emissive: f32,
    },
    /// HD's `animating_traffic` (`rcs::layered_ground`): the picture times `intensity`,
    /// scrolling `rate` a second along `u`, its specular map fourth at `exponent`, and the
    /// headlights third times `lights`.
    Traffic {
        lights: [f32; 3],
        exponent: f32,
        intensity: f32,
        rate: f32,
    },
    /// HD's two unlit pictures, each scrolled at its own rate (`rcs::two_scroll`): the albedo
    /// moving `first` a second, the third binding `second`. `sum` adds the two
    /// (`dc_hologramwithstatic2`); otherwise the albedo takes the other's alpha
    /// (`cf_waterfall`).
    TwoScroll {
        first: [f32; 2],
        second: [f32; 2],
        sum: bool,
    },
    /// HD's `and_waterfall` (`rcs::falls`): one picture tapped at `uv + t rate`, at
    /// `uv + t (0, second_rate)` and at `scale` times the first for the added term; the alpha
    /// is the two taps' times `gain`.
    BubbleFall {
        rate: [f32; 2],
        second_rate: f32,
        scale: f32,
        gain: f32,
    },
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
    /// HD's Detonator medal, first entry (`mesh::rcs::medal`): its diffuse colour and the share
    /// of it added outside the light.
    Medal { diffuse: [f32; 3], diffuse_add: f32 },
    /// The medal's second entry: its specular colour and exponent.
    MedalSpecular { specular: [f32; 3], exponent: f32 },
    /// The medal's third entry: the sun's direction and the constant ambient of the rig it is
    /// lit by. Zero until the loader of the medal models writes it.
    MedalRig {
        direction: [f32; 3],
        ambient: [f32; 3],
    },
    /// The medal's fourth entry: the rig's sun colour.
    MedalSun { colour: [f32; 3] },
    /// The Detonator mine's Fresnel rim (`mesh::rcs::mine_rim`).
    MineRim { colour: [f32; 3], brightness: f32 },
    /// A part of the Detonator bomb (`mesh::rcs::bomb_tint`).
    BombTint {
        colour: [f32; 3],
        /// The part's brightness; the glow edges' `V_Offset`.
        value: f32,
        part: BombPart,
    },
    /// The Detonator mine's electricity ring (`mesh::rcs::electricity`).
    Electricity {
        colour: [f32; 3],
        volume: f32,
        tempo: f32,
        power: f32,
    },
    /// The second row of the electricity ring.
    ElectricityAudio {
        tint: [f32; 3],
        pitch_offset: f32,
        /// The visualiser reads its taps squared (2048's and Omega's ring).
        squared_taps: bool,
    },
    /// The cannon's gauge segments (`mesh::rcs::bullet_gauge`).
    BulletGauge { colour: [f32; 3], fill: f32 },
    /// The Detonator plasma shells; `second` picks `Charge2` (`mesh::rcs::hull_charge`).
    HullCharge { second: bool },
    /// The Detonator cannon bolt (`mesh::rcs::cannon_bolt`).
    CannonBolt {
        tint: [f32; 3],
        fresnel: f32,
        /// The decoded colour tap is bound (2048's and Omega's bolt).
        colour_tap: bool,
    },
    /// The glow bodies of Zone Battle's HUD effects (`mesh::rcs::hud_glow`). `opacity` is the
    /// widget's alpha, not the material's.
    HudGauge {
        colour: [f32; 3],
        flow: f32,
        mask_shift: f32,
        opacity: f32,
    },
    /// Those effects' rays (`mesh::rcs::hud_glow`).
    HudRays {
        colour: [f32; 3],
        brightness: f32,
        speed: f32,
    },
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
        /// The noise is bound fifth, a normal map holding the third (Omega's `_normal` crowds).
        noise_fifth: bool,
    },
    /// `cf_laserrail_cap` (`mesh::rcs::cap_scroll`) and 2048's second-pair clocks: a picture on
    /// the third binding moving `rate` per second on the second coordinate set.
    CapScroll {
        rate: [f32; 2],
        weight: GlowWeight,
        tint: [f32; 3],
    },
    /// 2048's `mr_waterfall` (`mesh::rcs::psp2::fragment_clock`): the rates a second of the
    /// `Emissive` and `Alpha_decal` pictures.
    Waterfall { emissive: [f32; 2], alpha: [f32; 2] },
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
    /// Omega's glowing weapon bodies, drawn whole by the program their material holds
    /// (`mesh::rcs::psp2::weapon_glow`): `constant` is the material's `Constant1`, `speed` the
    /// bomb halo's `Speed`.
    WeaponGlow {
        glow: oag_rcs::gcn::WeaponGlow,
        constant: f32,
        speed: f32,
    },
    /// 2048's lightmapped Phong law (`mesh::rcs::psp2::nova_phong`): the specular lobe's tint and what
    /// the fourth binding's picture is to it. The lobe's power rides the vertex
    /// (`GpuVertex::specular_exponent`).
    VitaPhongSpecPow {
        tint: [f32; 3],
        picture: PhongPicture,
        /// The program carries the shadow light's `s.w`: its cut of the sun and its lobe.
        shadow_lobe: bool,
    },
    /// 2048's `2048_Ship_Paint_Shiny_FINAL` (or its matte sibling): the ship paint's specular power.
    /// `rim` is the material's `fresnelBase`, 0 where its program has no rim term.
    VitaShipPaint {
        shiny: bool,
        exponent: f32,
        rim: f32,
    },
    /// 2048's `fc01_emissive_Alpha_EmisTint`: the picture times `emisiveTint`.
    VitaTintedEmissive { tint: [f32; 3], per_vertex: bool },
    /// Omega's `fc06_lambert_emmissive_alpha_rt`: the unlit picture times its own alpha times
    /// `tint`, black where the alpha is (`mesh::rcs::psp2::vita_slots`).
    AlphaGlow { tint: [f32; 3] },
    /// The vertex-blended family of 2048 and Omega (`mesh::rcs::psp2::vertex_blend`).
    VertexBlend,
    /// 2048's and Omega's tarmac and decal-lerp programs (`mesh::rcs::psp2::tarmac`): whether an
    /// emissive picture is bound, the dirt weight, and `SpecPower` of the decal road's sun
    /// highlight, `0` for none.
    Tarmac {
        emissive_picture: bool,
        dirt_weight: f32,
        specular_power: f32,
    },
    /// Omega's snow: the Fresnel tint (strength times colour), its minimum and scale, and the
    /// diffuse wrap. Its two specular and detail rows follow as [`Self::Constants`].
    OmegaSnow {
        fresnel: [f32; 3],
        fresnel_min: f32,
        fresnel_scale: f32,
        diffuse_wrap: f32,
    },
    /// Omega's rock: one row of its own constants.
    OmegaRock {
        tint: [f32; 3],
        spec_power: f32,
        blur: f32,
        wrap: f32,
    },
    /// 2048's and Omega's tunnel glass (`mesh::rcs::psp2::refraction`): the glass's own
    /// `Constant1` and refraction.
    IceGlass {
        constant1: [f32; 3],
        refraction: f32,
    },
    /// Omega's panel map: the reflectivity triple, its power, twice the blur, and whether the
    /// mask is bound. Its two constant rows follow as [`Self::Constants`].
    PanelMap {
        reflectivity: [f32; 3],
        power: f32,
        blur: f32,
        mask: bool,
    },
    /// 2048's and Omega's own shield shell on the noise-scrolled lightning program
    /// (`mesh::rcs::psp2::shield_lightning`).
    ShieldNoise {
        weight: f32,
        diffuse_scroll: f32,
        noise_rate: f32,
        noise_scale: f32,
    },
    /// `2048_magnetic_shield`, 2048's own shell (`mesh::rcs::psp2::shield_lightning`): the vertex
    /// alpha scales the colour as well as the coverage, and on the Vita the coverage is the
    /// texture's red squared.
    MagneticShield { squared_coverage: bool },
    /// The picture-add families of 2048 and Omega (`mesh::rcs::psp2::emissive_add`): `scroll` is
    /// the scale lane, where the program has one.
    EmissiveAdd {
        kind: AddKind,
        tint: [f32; 3],
        scroll: f32,
    },
    /// Omega's crowd (`mesh::rcs::psp2::crowd`): `shadowed` is the program's shadow lane.
    Crowd {
        tint: [f32; 3],
        eye_frame: bool,
        shadowed: f32,
    },
}

/// How `cf_chevron_pulse`'s emask and wave combine after the light.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChevronCombine {
    /// HD's combine.
    Hd,
    /// 2048's and Omega's: `max(E, Colour * mix(E, W, E.a))` with no emask inside the light.
    Lineage,
    /// The centre lane: `E.a * tint * W` after the light, the surface lit by its colour.
    Centre,
}

/// Which binding holds the map a [`Surface::PictureAlphaEmissive`] multiplies its specular by.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LobeMap {
    None,
    Third,
    /// The third binding holds the material's normal map.
    Fourth,
    /// [`Self::Fourth`], and the glow is the picture times its own alpha (times the tint).
    FourthSelfGlow,
}

/// What the fourth binding is to a [`Surface::VitaPhongSpecPow`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PhongPicture {
    /// Not bound: the gloss is the diffuse alpha.
    None,
    /// `E^2` added after the light; the gloss is the diffuse alpha.
    Glow,
    /// The specular's colour, `S^2`, in place of the diffuse alpha.
    Specular,
    /// [`Self::Specular`], and the diffuse picture's own `D^2 D.a` added after the light.
    SpecularAlphaGlow,
    /// Not bound: the diffuse's own square is both the specular's colour and added after the
    /// light.
    SelfGlow,
    /// [`Self::Glow`], read at `(stretch u + rate time, v)`.
    ScrolledGlow { stretch: f32, rate: f32 },
    /// Not bound: the gloss is the diffuse alpha, and the normal map's alpha is the surface's
    /// coverage.
    NormalAlphaCovers,
    /// The view's mirror image, `E(R.xy / 2 + 1/2)^2 D.a`, added after the light; the gloss is the
    /// diffuse alpha.
    Mirror,
}

/// Which of the picture-add programs an [`Surface::EmissiveAdd`] runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddKind {
    /// The picture added to the albedo.
    EmissiveAdd,
    /// The picture added, masked by its own alpha.
    AlphaMask,
    /// A picture scaled by the tint and added, gated by the diffuse alpha.
    PictureAdd,
    /// The picture's square weighed by its own alpha.
    PictureByAlpha,
    /// The picture's alpha times the tint the vertex carries.
    PictureAlpha,
    /// The picture's own square, the output alpha a constant.
    OwnPicture,
    /// The third binding's picture times the tint the vertex carries.
    VertexTinted,
    /// The third binding's square weighed by the first picture's alpha.
    MaskByBaseAlpha,
    /// The reflection map's add, gated by the diffuse alpha.
    ReflectMap,
    /// The video screen times its cell overlay.
    ScreenCell,
    /// The same product with the overlay moving in `u`, `scroll` a second.
    GradientCell,
}

impl AddKind {
    /// Whether the material's tint rides its vertices (`rg` in `texcoord2`, `b` in
    /// `specular_exponent`) and not the glow-table row.
    #[must_use]
    pub const fn reads_vertex_tint(self) -> bool {
        matches!(self, Self::PictureAlpha | Self::VertexTinted)
    }
}

/// What weighs a [`Surface::CapScroll`] picture before it is added.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlowWeight {
    /// The base picture's alpha.
    DiffuseAlpha,
    /// The base picture's alpha times the moving picture's.
    BothAlphas,
    /// The vertex's `VertexColour1`, packed into the lightmap coordinate.
    VertexColour,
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
    /// The laid Mine's halo.
    MineHalo,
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
    /// Omega's Fresnel scenery glass: the layer of the same sky reflection as [`Self::Window`],
    /// run by the Fresnel program (`mesh::rcs::psp2::glass_reflect_opacity`). `mode` is the
    /// pane and gate flags.
    FresnelWindow { weight: f32, mode: [f32; 2] },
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

impl Lighting {
    /// Takes neither the ambient nor the sun: emissive.
    pub const UNLIT: Self = Self {
        ambient: false,
        sun: false,
        colour_factor: false,
    };
    /// Takes the sun but not the constant ambient (a vertex-lit surface).
    pub const SUN_ONLY: Self = Self {
        ambient: false,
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
    /// The light bars of a weapon pad of this class, drawn through this surface's row: each pad
    /// of a 2048 or Omega circuit gets its own copy so the race can recolour it alone.
    pub pad_bars: Option<oag_vex::pads::PadClass>,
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
            pad_bars: None,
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

    /// Whether this is a water header of family `kind`.
    #[must_use]
    pub fn is_water_of_kind(&self, kind: f32) -> bool {
        matches!(self.surface, Surface::Water { kind: k, .. } if k == kind)
    }

    /// Whether this is the plain glow layer: the second picture added to the albedo, at the
    /// scene's clock or still.
    #[must_use]
    pub fn is_picture_add(&self) -> bool {
        matches!(self.surface, Surface::AddPicture { .. })
            && self.reflection == Reflection::None
            && self.zone == ZoneRole::Graded
            && self.speed <= 1.0
    }

    /// The same surface fed `lighting`.
    #[must_use]
    pub const fn lit_by(mut self, lighting: Lighting) -> Self {
        self.lighting = lighting;
        self
    }
}
