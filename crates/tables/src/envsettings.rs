//! `.envsettings`: the lighting, fog and tone rig a Wipeout HD circuit authors.
//!
//! # Why it matters
//!
//! **The renderer's light rig is a stand-in** (`crates/mesh/src/mesh.wgsl`: two
//! invented lights, for legibility). On HD the look is authored, in plain text,
//! one file per circuit: sun direction and colour, constant ambient, fog colour
//! and density, tonemapper parameters. `CLAUDE.md`'s rule about not inventing
//! what the assets author applies.
//!
//! # The format
//!
//! One `key=value` per line, no sections, no escaping, no comments. The key is
//! quoted and dotted; the value is one to four whitespace-separated numbers:
//!
//! ```text
//! "Lighting.Constant ambient color"=0.403922 0.392157 0.509804
//! "Lighting.Sun direction"=-0.777600 0.581520 -0.239110
//! "Lighting.Sky colour"=128 128 128 0
//! "Fog.Fog Density"=0.001000
//! ```
//!
//! The dotted prefix (`Lighting`, `Fog`, `Water`, `HDR and Bloom`) is part of
//! the key: the file has no sections and no leaf name repeats under two prefixes.
//!
//! # Two number encodings, told apart by formatting
//!
//! **Reading every value as a `0..=1` float gets one key wrong by 255.**
//! `"Lighting.Sky colour"=128 128 128 0` is a byte quadruple; every other colour
//! has a decimal point and is normalised. Over all 32 circuit files `Sky colour`
//! is the only integer-formatted key reaching 255; the other four
//! (`Radial bloom Enabled`, `Enable dynamic lights`, `Enable spu vertex lights`,
//! `Use Lens Flare`) are `0`/`1` flags. So [`Value::is_integer`] records the
//! formatting and [`EnvSettings::rgba8`] is separate from [`EnvSettings::vec3`].
//!
//! # Authored for a linear HDR pipeline; this project's is not
//!
//! `"Lighting.Sun color"` reaches **4.0** and `"Lighting.Constant ambient
//! color"` **3.0**, beside `"HDR and Bloom.Tone maximum brightness"=4.0`: only
//! meaningful with linear light and a tonemap. This renderer is
//! gamma-authoritative per
//! [ADR-0020](../../../docs/architecture/adr/0020-gamma-authoritative-colour-space.md)
//! with no tonemap stage. **Recorded, not acted on**; see
//! `docs/formats/envsettings.md` for which fields are usable today.
//!
//! # Confidence
//!
//! **90 on the syntax and key set**, from exact agreement across all 33 files:
//! 32 circuits sharing a 39-key schema, plus `/data/fe/fury.envsettings` (436
//! lines of feedback, equaliser and music-pulse keys for the Fury front end).
//! Nothing here reads HD's executable, so **what the original does with a value
//! is not decoded**; the names are the file's own.
//!
//! # Wipeout 2048: same shape, different key names
//!
//! Every base and DLC circuit ships a `track.EnvSettings` in the same syntax, so
//! the *format* needs no title code; the *keys* differ. 2048's registrar
//! (`Environment_RegisterLightingSchema`, `vita-2048-eu-v104/eboot.elf`,
//! confidence 85,
//! [`lighting-schema.md`](../../../docs/ghidra/functions/vita-2048-eu-v104/lighting-schema.md))
//! spells ambient `"Lighting.Constant ambient colour"` (HD:
//! `"... ambient color"`) and splits HD's `"Lighting.Sun color"` into `"Lighting.Sun
//! diffuse colour"` and `"Lighting.Sun specular colour"`: different keys, read
//! from the registrar's string table. [`PSP2_AMBIENT_COLOUR`] and
//! [`PSP2_SUN_DIFFUSE_COLOUR`] are 2048's spellings of [`AMBIENT_COLOUR`] and
//! [`SUN_COLOUR`]; [`SUN_DIRECTION`] is spelled the same on both.
//!
//! **2048 also authors a literal `"Lighting.Sun color"`, which is not this
//! project's diffuse term.** The registrar binds it to its own field. Five of 14
//! sampled circuits (`Anulpha_Pass`, `Chenghou_Project`, `bridge`, `park`,
//! `sol`) carry exactly the registrar's compiled-in default (`~1.5, 1.3, 1.0`),
//! an untouched default; corroborating, not proving, a vestigial field. A
//! consumer search found no reader (this binary reaches the struct through
//! `Environment_RegisterLightingSchema()`'s return pointer plus an offset, the
//! TOC-relative trap in `docs/formats/envsettings.md`'s HD notes). **Do not wire
//! it as a light-rig colour on its name alone**; see that page's 2048 section.

use std::collections::BTreeMap;

/// `"Lighting.Sun direction"`. Three numbers, unit on most circuits; see
/// [`EnvSettings::direction`].
pub const SUN_DIRECTION: &str = "Lighting.Sun direction";

/// `"Lighting.Sun color"`. Three numbers, reaching 4.0 across the corpus.
pub const SUN_COLOUR: &str = "Lighting.Sun color";

/// `"Lighting.Sun specular scale"`. One number, 1.0 to 3.75.
pub const SUN_SPECULAR_SCALE: &str = "Lighting.Sun specular scale";

/// `"Lighting.Constant ambient color"`. Three numbers, reaching 3.0.
pub const AMBIENT_COLOUR: &str = "Lighting.Constant ambient color";

/// Wipeout 2048's spelling of [`AMBIENT_COLOUR`]; see the module docs.
pub const PSP2_AMBIENT_COLOUR: &str = "Lighting.Constant ambient colour";

/// 2048's diffuse sun term, the field HD's [`SUN_COLOUR`] answers for. **Not
/// 2048's own literal `"Lighting.Sun color"`**, which is left unwired (module
/// docs).
pub const PSP2_SUN_DIFFUSE_COLOUR: &str = "Lighting.Sun diffuse colour";

/// Omega's scalar the diffuse sun colour is multiplied by (a PS4 file only;
/// 2048's carries none). **The executable multiplies the two where the light
/// is built** (`vbroadcastss [0x019404b4]` times `[0x01e3de70]`, at
/// `015cb49c` in `FUN_015c63a0` and `013c2a5d`), and the static default of
/// the scalar is `1.0`, so a file that omits it draws the colour as written.
/// Authored 0.3 to 20 over Omega's 29 circuit files.
pub const OMEGA_SUN_DIFFUSE_INTENSITY: &str = "Lighting.Sun diffuse intensity";

/// Omega's `"Lighting.Ship diffuse brightness"`: the weight of a hull's spherical-harmonic
/// ambient in the sun (`K`), authored 0.2 to 1.0 by all 38 circuit files
/// (`docs/ghidra/functions/ps4-omega-eu/hull-tone.md`, "The bound constants"). 2048 registers the
/// same key; HD's hull has no such weight.
pub const OMEGA_SHIP_DIFFUSE_BRIGHTNESS: &str = "Lighting.Ship diffuse brightness";

/// Its `(shadow)` twin (`Ks`), the weight inside the hull's own sun shadow; equal to
/// [`OMEGA_SHIP_DIFFUSE_BRIGHTNESS`] in every circuit file that authors it, and absent from the
/// four Zone files.
pub const OMEGA_SHIP_DIFFUSE_SHADOW: &str = "Lighting.Ship diffuse brightness (shadow)";

/// Omega's `"Lighting.Sun specular colour"`: an RGB term, where HD authors only the scalar
/// [`SUN_SPECULAR_SCALE`]. The sun lobe of the panel-map road reads it times
/// [`OMEGA_SUN_SPECULAR_INTENSITY`] (`docs/ghidra/functions/ps4-omega-eu/sun-intensity.md`,
/// `013c2a7a`). 2048 authors the same key,
/// without an intensity.
pub const OMEGA_SUN_SPECULAR_COLOUR: &str = "Lighting.Sun specular colour";

/// Omega's scalar the specular colour is multiplied by; its static default is `1.0`
/// (`0x019404b0`).
pub const OMEGA_SUN_SPECULAR_INTENSITY: &str = "Lighting.Sun specular intensity";

/// Omega's `"Lighting.ShadowLight direction"`: the `shadowLightDirection` the lightmapped programs'
/// shadow-light factor dots against (`docs/ghidra/functions/ps4-omega-eu/lightmap-prelit.md`).
/// Three numbers, normalised by the executable. 2048 authors the same key.
pub const OMEGA_SHADOW_LIGHT_DIRECTION: &str = "Lighting.ShadowLight direction";

/// Omega's `"Lighting.ShadowLight specular power scale"`: the exponent and weight of that
/// factor's lobe, `(10, 1)` on every circuit read.
pub const OMEGA_SHADOW_LIGHT_SPECULAR: &str = "Lighting.ShadowLight specular power scale";

/// 2048's `"Lighting.ShadowLight diffuse nova scale"`: `shadowLightSpecularDiffuse.w` in
/// `fc16_phong_Alpha_normal_SpecPow`, scaling `liveLighting0diffuse` by `1 - s.w` and
/// weighting `max(0, R.L) * lightmap`.
pub const PSP2_SHADOW_LIGHT_DIFFUSE_NOVA_SCALE: &str = "Lighting.ShadowLight diffuse nova scale";

/// 2048's `"Lighting.Ship shadow direction"`: the vector the ship-shadow map is built along
/// (`ShipShadow_BuildLightMap` reads `0x815d13b0`, confidence 80,
/// `docs/ghidra/functions/vita-2048-eu-v104/ship-shadows.md`). Not unit length on some circuits;
/// the pass normalises it. Omega's re-shipped copies of these files carry no such line.
pub const PSP2_SHIP_SHADOW_DIRECTION: &str = "Lighting.Ship shadow direction";

/// 2048's `"Lighting.Ship reflect brightness"`: scalar multiplying `paraboloidReflectionTex`
/// on `2048_Ship_Paint_Shiny_FINAL`.
pub const PSP2_SHIP_REFLECT_BRIGHTNESS: &str = "Lighting.Ship reflect brightness";

/// 2048's `"Lighting.Ship specular brightness"` and `"Lighting.Ship specular power"`.
pub const PSP2_SHIP_SPECULAR_BRIGHTNESS: &str = "Lighting.Ship specular brightness";
pub const PSP2_SHIP_SPECULAR_POWER: &str = "Lighting.Ship specular power";

/// `"Lighting.Prelit ambient colour scale"`. Three numbers: the scale in
/// `prelit = scale * lightmap.rgb ^ power`, from the circuit's fragment
/// microcode (`docs/ghidra/functions/ps3-hdfury-eu/renderer.md`).
pub const PRELIT_SCALE: &str = "Lighting.Prelit ambient colour scale";

/// `"Lighting.Prelit ambient colour power"`. Three numbers: the exponent of
/// [`PRELIT_SCALE`]'s term.
pub const PRELIT_POWER: &str = "Lighting.Prelit ambient colour power";

/// Omega's `"Lighting.Nova prelit scale bias power"`: **one triple of scalars**
/// `(scale, bias, power)`, not three per-channel vectors; its pixel shaders
/// compute `scale * pow(lightmap.rgb, power) + bias` per channel
/// (`docs/ghidra/functions/ps4-omega-eu/lightmap-prelit.md`). Authored by 88 of
/// the title's 97 files (patch and base), 20 distinct triples.
pub const NOVA_PRELIT: &str = "Lighting.Nova prelit scale bias power";

/// What [`NOVA_PRELIT`] is when a file omits it: the executable's static default
/// `(1.4, 0.2, 1.5)` (`FUN_015c2dc0`, `0x01e3de80`), not the identity.
pub const NOVA_PRELIT_DEFAULT: [f32; 3] = [1.4, 0.2, 1.5];

/// Omega's `Bloom.*` block: the bright pass and the per-level blend of the chain behind
/// the composite's `BloomTexture` (`docs/ghidra/functions/ps4-omega-eu/tonemap.md`, "The
/// bloom chain"). Not HD's `HDR and Bloom.*` keys, which name a different chain.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BrightPass {
    /// `Bright-pass threshold`.
    pub threshold: f32,
    /// `Bright-pass offset`.
    pub offset: f32,
    /// `Bright-pass scale`.
    pub scale: f32,
    /// `Bright-pass power`.
    pub power: f32,
    /// `Bright-pass alpha scale`.
    pub alpha_scale: f32,
    /// `Blend factors`, one per level, finest first.
    pub blend_factors: [f32; 4],
}

/// The `Tonemap.*` (or `TonemapHDR.*`) block Omega authors: the ten keys the
/// executable registers (`FUN_015c1f20`) under both prefixes. **Read, no
/// consumer located** (`lightmap-prelit.md`, "The `Tonemap.*` block"); nothing
/// here applies it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tonemap {
    /// `Exposure minimum`.
    pub exposure_minimum: f32,
    /// `Exposure maximum`.
    pub exposure_maximum: f32,
    /// `Exposure response`.
    pub exposure_response: f32,
    /// `Exposure time`.
    pub exposure_time: f32,
    /// `Luminance a-coefficient`.
    pub luminance_a: f32,
    /// `Luminance b-coefficient`.
    pub luminance_b: f32,
    /// `Source color end a-coefficient`.
    pub source_colour_end_a: f32,
    /// `Source color end b-coefficient`.
    pub source_colour_end_b: f32,
    /// `Start angle`.
    pub start_angle: f32,
    /// `End angle`.
    pub end_angle: f32,
}

/// `"Lighting.Sky colour"`. **Four bytes**, not floats - see the module docs.
pub const SKY_COLOUR: &str = "Lighting.Sky colour";

/// `"Lighting.Sky rotation"`. One number, degrees, -40 to 300.
pub const SKY_ROTATION: &str = "Lighting.Sky rotation";

/// `"Lighting.Sky brightness"`. One number, 0.5 to 3.
pub const SKY_BRIGHTNESS: &str = "Lighting.Sky brightness";

/// `"Lighting.Billboard brightness"`. One number: the grey Wipeout 2048 draws each video-screen
/// movie frame into its atlas with, so the screens show it squared
/// (`docs/formats/2048-material-params.md`, "The video screens' brightness").
pub const BILLBOARD_BRIGHTNESS: &str = "Lighting.Billboard brightness";

/// The executable's own `Lighting.Billboard brightness`, what a file without the key takes.
pub const BILLBOARD_BRIGHTNESS_DEFAULT: f32 = 0.8;

/// What HD multiplies every spot light's authored colour by (`EnvSettings+0x490` xyz), and the
/// scale of its highlight (`+0x49c`); the registrar's own defaults, read at `0x003a9520`.
pub const SPOTLIGHT_COLOUR_SCALE: &str = "Lighting.Spotlight colour scale";
pub const SPOTLIGHT_COLOUR_SCALE_DEFAULT: [f32; 3] = [2.0; 3];
pub const SPOTLIGHT_SPECULAR_SCALE: &str = "Lighting.Spotlight specular scale";
pub const SPOTLIGHT_SPECULAR_SCALE_DEFAULT: f32 = 1.0;

/// Whether HD draws the circuit's spot lights at all (`EnvSettings+0x59b`, on by default). Moa
/// Therma authors it off, both ways round, and no other circuit does.
pub const ENABLE_DYNAMIC_LIGHTS: &str = "Lighting.Enable dynamic lights";

/// `"Water.Water plane height"`. One number: Wipeout HD's planar reflection mirrors the
/// camera by `y' = h - y` for this `h` (the plane at `h / 2`), and draws the reflection
/// only while the eye is above `h`. -50 on every circuit with a planar sea, and the
/// executable's own default (`docs/ghidra/functions/ps3-hdfury-eu/track-reflect.md`).
pub const WATER_PLANE_HEIGHT: &str = "Water.Water plane height";

/// `"Water.Water distortion"`. One number, the world units the sea's mapped normal pushes
/// the point it samples the reflection at; 40 on every circuit, and the executable's default.
pub const WATER_DISTORTION: &str = "Water.Water distortion";

/// `"Fog.Fog Color"`. Three numbers, reaching 1.85.
pub const FOG_COLOUR: &str = "Fog.Fog Color";

/// `"Fog.Fog Density"`. One number, 0.0003 to 0.03. The materials' fragment
/// microcode applies a coefficient as `exp(-(coefficient * view_depth)^2)`;
/// whether this reaches it unscaled is not read.
pub const FOG_DENSITY: &str = "Fog.Fog Density";

/// `"Fog.Alternate Fog Color"`. Three numbers: the colour of the fog the
/// original gives a chunk whose render flag has `0x20` instead of
/// [`FOG_COLOUR`] (`oag_rcs::rcsmodel::RENDER_ALTERNATE_FOG`). Every HD-lineage
/// `.envsettings` authors it; only Vineta K's chunks select it.
pub const ALTERNATE_FOG_COLOUR: &str = "Fog.Alternate Fog Color";

/// `"Fog.Alternate Fog Density"`: [`ALTERNATE_FOG_COLOUR`]'s
/// [`FOG_DENSITY`].
pub const ALTERNATE_FOG_DENSITY: &str = "Fog.Alternate Fog Density";

/// 2048's `"Lighting.Fog colour"`. **Four numbers**: a colour and a fourth,
/// 0.0001 to 0.0021 on every circuit authoring it, the order of HD's
/// [`FOG_DENSITY`] (Anulpha Pass 0.0004 on both titles). Both titles' shader
/// interface has one `float4` `fogColour`, with HD's fourth the curve
/// coefficient. That 2048's is the same quantity is an inheritance, not
/// measured.
pub const PSP2_FOG_COLOUR: &str = "Lighting.Fog colour";

/// 2048's `"Lighting.Fog Alternate Color"`: [`PSP2_FOG_COLOUR`]'s four numbers for the track
/// meshes named `wohdsecondaryfog` (`docs/ghidra/functions/vita-2048-eu-v104/refraction-pass.md`,
/// "The alternate fog").
pub const PSP2_ALTERNATE_FOG_COLOUR: &str = "Lighting.Fog Alternate Color";

/// 2048's `"Lighting.ExposureScale"`: the mean luminance the race composite's
/// exposure steers a frame to, `E -> ExposureScale / a` (`Exposure_SetParams`,
/// `docs/ghidra/functions/vita-2048-eu-v104/exposure.md`). 0.4 to 0.6 on every
/// raced circuit.
pub const EXPOSURE_SCALE: &str = "Lighting.ExposureScale";

/// 2048's `"Lighting.ExposureMax"`: the ceiling on that exposure, 2 to 12.
pub const EXPOSURE_MAX: &str = "Lighting.ExposureMax";

/// 2048's `"Lighting.ExposureSpeed"`: the fraction of the way to its target the
/// exposure moves in one frame, 0.03 to 0.3.
pub const EXPOSURE_SPEED: &str = "Lighting.ExposureSpeed";

/// 2048's `"Lighting.BloomFactor"`: the bloom's weight inside the composite's
/// square root (`Bloom_SetFactorAndGate`), 0.2 to 0.7.
pub const BLOOM_FACTOR: &str = "Lighting.BloomFactor";

/// 2048's `"Lighting.BloomGate"`: the luminance under which the bloom gate
/// passes nothing, 0.1 to 1.0.
pub const BLOOM_GATE: &str = "Lighting.BloomGate";

/// `"HDR and Bloom.Bloom adaption rate"`. One number: the per-frame lerp rate
/// of the adapted average luminance, `adapted += rate * (luma(mean) -
/// adapted)` (`FUN_003b4690`). The settings registrar at `0x003a83d8` ties every
/// key in this block to its field, so each mapping here is a read, not a guess;
/// see `docs/ghidra/functions/ps3-hdfury-eu/renderer.md`.
pub const BLOOM_ADAPTION_RATE: &str = "HDR and Bloom.Bloom adaption rate";

/// `"Vignette.Inner radius"` (Omega). One number, a uv distance from the centre.
/// `Environment_ApplyBloomVignette` (`FUN_01625490`) reads it at object `+0x278`.
pub const VIGNETTE_INNER_RADIUS: &str = "Vignette.Inner radius";

/// `"Vignette.Outer radius intensity"` (Omega). One number, the factor the
/// picture reaches half a screen from the centre (object `+0x27c`).
pub const VIGNETTE_OUTER_INTENSITY: &str = "Vignette.Outer radius intensity";

/// `"HDR and Bloom.Bloom adaption boost"`. One number: scales adapted luminance
/// in the gate's fade, `1 - min(adapted * boost * 0.25, 1)` (`0.25` an inline
/// constant).
pub const BLOOM_ADAPTION_BOOST: &str = "HDR and Bloom.Bloom adaption boost";

/// `"HDR and Bloom.Tone adaption boost"`. One number: scales adapted luminance in
/// the exposure, `scale = maximum_brightness - min(adapted * this,
/// darkening_clamp)`, the resolve pass's `scale`.
pub const TONE_ADAPTION_BOOST: &str = "HDR and Bloom.Tone adaption boost";

/// `"HDR and Bloom.Tone darkening clamp"`. One number: the cap in that formula.
pub const TONE_DARKENING_CLAMP: &str = "HDR and Bloom.Tone darkening clamp";

/// `"HDR and Bloom.Tone maximum brightness"`. One number: the exposure on a
/// black frame.
pub const TONE_MAXIMUM_BRIGHTNESS: &str = "HDR and Bloom.Tone maximum brightness";

/// `"HDR and Bloom.Bloom from alpha contribution"`. One number: the glow-mask
/// weight in `FunkLayerBloomGate_fp`'s bright pass, `frame.rgb * frame.a * this`
/// (`renderer.md`).
pub const BLOOM_ALPHA_CONTRIBUTION: &str = "HDR and Bloom.Bloom from alpha contribution";

/// `"HDR and Bloom.Bloom from frame contribution"`. One number: the same gate's
/// luminance weight, `frame.rgb * lum^exponent * this`.
pub const BLOOM_FRAME_CONTRIBUTION: &str = "HDR and Bloom.Bloom from frame contribution";

/// `"HDR and Bloom.Bloom from frame exponent"`. One number: the luminance
/// term's power.
pub const BLOOM_FRAME_EXPONENT: &str = "HDR and Bloom.Bloom from frame exponent";

/// `"HDR and Bloom.Bloom horizontal size"`. One number: the blur's tap spacing,
/// patched into `FunkLayerBloomBlurHorizontal_fp`'s nine taps.
pub const BLOOM_HORIZONTAL_SIZE: &str = "HDR and Bloom.Bloom horizontal size";

/// `"HDR and Bloom.Bloom vertical size"`. One number: the vertical blur's tap
/// spacing.
pub const BLOOM_VERTICAL_SIZE: &str = "HDR and Bloom.Bloom vertical size";

/// One entry's value: the numbers as written, and how they were written.
#[derive(Debug, Clone, PartialEq)]
pub struct Value {
    /// One to four numbers, in file order.
    pub numbers: Vec<f32>,
    /// Whether every number was written without a decimal point: the file's only
    /// signal for a byte or flag rather than a normalised float.
    pub is_integer: bool,
}

/// Everything one `.envsettings` file says.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EnvSettings {
    /// Every entry, keyed by the unquoted key. A `BTreeMap` so a load report's
    /// iteration never depends on a per-process hasher
    /// (`docs/architecture/determinism.md`).
    pub entries: BTreeMap<String, Value>,
}

/// A line that is neither blank nor `key=value`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub line: usize,
    pub text: String,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {:?} is not `key=value`", self.line, self.text)
    }
}

impl std::error::Error for Error {}

impl EnvSettings {
    /// Reads a whole file.
    ///
    /// Reads a whole file.
    ///
    /// **A non-numeric value drops its entry** rather than defaulting to zero (a
    /// zero ambient is a picture); nothing on the disc has one.
    ///
    /// # Errors
    ///
    /// [`Error`] for the first line that is neither blank nor `key=value`. All 33
    /// files on the disc parse.
    pub fn parse(text: &str) -> Result<Self, Error> {
        let mut entries = BTreeMap::new();
        for (index, line) in text.lines().enumerate() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let Some((key, value)) = trimmed.split_once('=') else {
                return Err(Error {
                    line: index + 1,
                    text: trimmed.to_string(),
                });
            };
            let fields: Vec<&str> = value.split_whitespace().collect();
            let numbers: Vec<f32> = fields.iter().filter_map(|f| f.parse().ok()).collect();
            if numbers.len() != fields.len() || numbers.is_empty() {
                continue;
            }
            entries.insert(
                key.trim().trim_matches('"').to_string(),
                Value {
                    is_integer: fields.iter().all(|f| !f.contains('.')),
                    numbers,
                },
            );
        }
        Ok(Self { entries })
    }

    /// One number, for a key that carries exactly one.
    #[must_use]
    pub fn scalar(&self, key: &str) -> Option<f32> {
        match self.entries.get(key)?.numbers.as_slice() {
            [only] => Some(*only),
            _ => None,
        }
    }

    /// Two numbers, for a key that carries exactly two.
    #[must_use]
    pub fn vec2(&self, key: &str) -> Option<[f32; 2]> {
        match self.entries.get(key)?.numbers.as_slice() {
            [x, y] => Some([*x, *y]),
            _ => None,
        }
    }

    /// Three numbers, for a key that carries exactly three. **Not clamped or
    /// normalised**: several exceed 1.0 (module docs) and clamping would hide it.
    #[must_use]
    pub fn vec3(&self, key: &str) -> Option<[f32; 3]> {
        match self.entries.get(key)?.numbers.as_slice() {
            [x, y, z] => Some([*x, *y, *z]),
            _ => None,
        }
    }

    /// Four numbers, for a key that carries exactly four.
    #[must_use]
    pub fn vec4(&self, key: &str) -> Option<[f32; 4]> {
        match self.entries.get(key)?.numbers.as_slice() {
            [x, y, z, w] => Some([*x, *y, *z, *w]),
            _ => None,
        }
    }

    /// The [`Tonemap`] block under `prefix` (`"Tonemap"` or `"TonemapHDR"`),
    /// or `None` unless **all ten** keys are present as one number each.
    #[must_use]
    pub fn tonemap(&self, prefix: &str) -> Option<Tonemap> {
        let key = |leaf: &str| self.scalar(&format!("{prefix}.{leaf}"));
        Some(Tonemap {
            exposure_minimum: key("Exposure minimum")?,
            exposure_maximum: key("Exposure maximum")?,
            exposure_response: key("Exposure response")?,
            exposure_time: key("Exposure time")?,
            luminance_a: key("Luminance a-coefficient")?,
            luminance_b: key("Luminance b-coefficient")?,
            source_colour_end_a: key("Source color end a-coefficient")?,
            source_colour_end_b: key("Source color end b-coefficient")?,
            start_angle: key("Start angle")?,
            end_angle: key("End angle")?,
        })
    }

    /// The [`BrightPass`] block under `prefix` (`"Bloom"`, `"BloomHDR"` or `"BloomVR"`), or
    /// `None` unless all five scalars and four blend factors are present. `BloomHDR`
    /// authors three factors, so it answers `None`.
    #[must_use]
    pub fn bright_pass(&self, prefix: &str) -> Option<BrightPass> {
        let key = |leaf: &str| self.scalar(&format!("{prefix}.Bright-pass {leaf}"));
        Some(BrightPass {
            threshold: key("threshold")?,
            offset: key("offset")?,
            scale: key("scale")?,
            power: key("power")?,
            alpha_scale: key("alpha scale")?,
            blend_factors: self.vec4(&format!("{prefix}.Blend factors"))?,
        })
    }

    /// Four bytes, for a key written as integers in `0..=255`. `None` when
    /// absent, not four numbers, written with decimal points or out of range, so
    /// only [`SKY_COLOUR`] answers.
    #[must_use]
    pub fn rgba8(&self, key: &str) -> Option<[u8; 4]> {
        let value = self.entries.get(key)?;
        if !value.is_integer {
            return None;
        }
        let [r, g, b, a] = value.numbers.as_slice() else {
            return None;
        };
        let byte = |n: &f32| {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "the range check above is what makes the cast exact"
            )]
            (n.is_finite() && (0.0..=255.0).contains(n)).then_some(*n as u8)
        };
        Some([byte(r)?, byte(g)?, byte(b)?, byte(a)?])
    }

    /// A `0`/`1` flag.
    #[must_use]
    pub fn flag(&self, key: &str) -> Option<bool> {
        let value = self.entries.get(key)?;
        match (value.is_integer, value.numbers.as_slice()) {
            (true, [only]) if *only == 0.0 || *only == 1.0 => Some(*only != 0.0),
            _ => None,
        }
    }

    /// A unit direction, or `None` when the triple is all zeros.
    ///
    /// **Normalising is done here because the file does not.** Over the 32
    /// circuits [`SUN_DIRECTION`]'s length takes eight values (0.0, 1.0, 1.208,
    /// 1.784, 2.375, 4.743, 7.348, 34.641), so assuming a unit vector is wrong on
    /// most and using the raw triple scales the light by accident. The original
    /// normalises it too (`Scene_PrepareFrame` stores `Sun direction`
    /// "normalised", `docs/ghidra/functions/ps3-hdfury-eu/renderer.md`), so the
    /// length is **not** an intensity.
    ///
    /// **A tiny triple is a direction like any other** (2026-10-20,
    /// `hd-scene-light`): Tech de Ra writes `0.000040 0.000040 -0.000050` and
    /// Modesto Heights `-0.000030 0.000040 -0.000060`. They were read as an off
    /// switch below a length of `1e-3`, which sent both circuits to the stand-in
    /// rig and dropped their ambient and prelit curve with the sun. Only a
    /// triple below one quantisation step of the file's six decimals has no
    /// direction, and answering `None` keeps that out of a shader as a NaN.
    #[must_use]
    pub fn direction(&self, key: &str) -> Option<[f32; 3]> {
        let [x, y, z] = self.vec3(key)?;
        let length = (x * x + y * y + z * z).sqrt();
        if !length.is_finite() || length < 1e-6 {
            return None;
        }
        Some([x / length, y / length, z / length])
    }
}

#[cfg(test)]
mod tests;
