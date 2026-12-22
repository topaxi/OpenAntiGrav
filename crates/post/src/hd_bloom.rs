//! Wipeout HD's post chain: a linear float scene target, the read
//! `FunkLayerBloom` passes over it, and the final sRGB encode the original's
//! ROP performs on write.
//!
//! Recovered from the EBOOT twice over - the fragment microcode of every
//! pass (`scripts/ps3-microcode.py`) and the PPU function that runs the
//! chain and fills the patched parameters (`FUN_003b4690`, read 2026-08-19).
//! See [renderer.md](../../../../docs/ghidra/functions/ps3-hdfury-eu/renderer.md),
//! "The bloom chain, read pass by pass". **Every formula here is the
//! executable's; the parameters are the `.envsettings` `HDR and Bloom`
//! values, read per circuit and carried in [`Params`].** The chain the
//! original runs, in its own order:
//!
//! 1. downsample the frame to half, then to quarter;
//! 2. reduce the scene down to a handful of pixels (`ladder`), read the mean
//!    colour back and update the **adapted average luminance**:
//!    `adapted += rate * (luma(mean) - adapted)`, luma weights
//!    `(0.3, 0.59, 0.11)`;
//! 3. the **gate** over the quarter-res scene - glow-mask term plus the
//!    luminance term, the latter *faded by adaptation*:
//!    `1 - min(adapted * boost * 0.25, 1)`;
//! 4. the two nine-tap blurs, ping-ponging the quarter buffers, tap spacing
//!    `authored size / buffer size` (the executable hard-codes `1/480` and
//!    `1/270` - its quarter buffers of a 1080p frame);
//! 5. the resolve, `downsamplescaleaddfeedback_fp`, every parameter name
//!    settled by crc32 preimage: the scene times the **read exposure**
//!    `scale = <Tone maximum brightness> - min(adapted * <Tone adaption
//!    boost>, <Tone darkening clamp>)`, plus the blurred bloom times
//!    `scaleAdd` = 1.0 - the bloom is deliberately *not* exposure-scaled -
//!    saturated. The scene is first mixed toward twice the quarter-res scene by
//!    `Bloom feedback`, which is `0.0` outside a Zone race. The exposure arithmetic is `FUN_003e3268`'s own (the
//!    settings registrar at `0x003a83d8` pins each key to its field).
//!
//! What is *not* the disc's, stated rather than hidden:
//!
//! - **The adaptation runs on the GPU here** (a 1x1 ping-pong) where the
//!   original reads the reduced buffer back and lerps on the PPU. Same
//!   arithmetic, no readback. And on the chain's **first frame** the lerp
//!   rate is forced to 1 - the state starts at zero and a single-frame
//!   capture would otherwise render the never-adapted picture no player
//!   ever sees. A frame under picture controls (photo mode, a shot drawn
//!   again) jumps the same way ([`Chain::settle_again`]): its scene stands
//!   still, and the shot must not depend on the frames drawn before it.
//! - **The gate's event flash is not modelled.** The engine's
//!   `additiveColour` is `{0,0,0,0}` outside a whiteout flash driven by
//!   state this renderer does not carry, and `contribution.w` is hard-coded
//!   zero by the engine itself, so both drop out of the shader.
//! - **The resolve's `fullscreenTintColour`** is inert (an event tint nothing sets) and
//!   left out. Its `scaleFeedback` mix is read and drawn ([`Params::feedback`]): `0.0`
//!   on every circuit, `-0.4` in a Zone race.
//! - **The final gamma encode is the ROP's, not a stand-in for an exposure
//!   stage.** The exposure is the `scale` of the resolve above (1.0 on every
//!   frame measured); the original writes the result through the surface's
//!   sRGB encode (`SET_SHADER_PACKER` is 1 on the scene and ladder draws,
//!   0 on the swap buffer). `fs_encode` applies the sRGB curve (2026-10-27,
//!   `hd-srgb-encode`).
//! - **The adaptation reads the original's own ladder over the stored bytes**
//!   (`ladder`: one bilinear tap per texel, 8 bits a level), as RPCS3 runs it
//!   (`docs/rendering/hd-track-tone.md`, "The adaptation averages the stored
//!   bytes"). A scene of linear light is encoded texel by texel first
//!   ([`Params::adapt_srgb`]). The static read in renderer.md, "The adaptation
//!   is the encoded linear mean", says the console averages linear values; open.
//!
//! # Why the chain owns the scene target
//!
//! The gate's luminance term reads the **pre-exposure scene**, so the race is
//! drawn into this chain's own target first: [`Chain::scene_view`] is what
//! the race pass attaches, and [`Chain::run`] is everything between it and
//! the caller's own surface.
//!
//! **That target is the original's 8-bit one by default** ([`Params::eight_bit`],
//! `graphics.scene_precision`), and a float one as an opt-in. This header used to say the
//! gate "only produces the reference frame's glow when the weighted luminance
//! runs over 1.0", i.e. that it reads an HDR scene. It does not: the original's
//! scene surface and all seven of `FUN_003af980`'s ladder buffers are
//! `CELL_GCM_SURFACE_A8R8G8B8`, read off `EBOOT.elf` on 2026-08-20 (`li r6, 8`
//! at eight call sites of the render-target factory `FUN_005a6ce0`; exactly one
//! `F_W16Z16Y16X16` surface exists in the executable and it is neither the
//! scene nor in the ladder). The gate's `(0.3, 0.59, 0.11) * 3` weights put its
//! knee at luma ~1/3, which is what an LDR bright pass looks like. A scene that
//! stores encoded values goes into the 8-bit target; the float one holds the
//! same encoded values unrounded, and `hd_bloom.wesl`'s `surface()` applies the
//! hardware's clamp at the three points the chain samples the scene - see its
//! own comment for the measurement. A scene holding linear light stays float:
//! 8 bits of *linear* light band in the darks.

use anyhow::Result;
use oag_display::scene_store::SceneStore;
use oag_gpu::formats::SCENE_FORMAT;

use super::{sampler_entry, texture_entry, uniform_entry};

use crate::Glow;
use lanes::{Lane, LaneInputs};
pub use lanes::{MAX_SEATS, View};

/// The luminance weights of the gate's `dot`, inline in
/// `FunkLayerBloomGate_fp`'s own microcode: `(0.3, 0.59, 0.11) * 3`. The
/// adaptation's own weights are the plain [`ADAPT_LUMINANCE`].
pub const GATE_LUMINANCE: [f32; 3] = [0.9, 1.77, 0.33];

/// The luminance weights of the PPU adaptation loop, the executable's own
/// constants at `0x8b74fc..0x8b7504`.
pub const ADAPT_LUMINANCE: [f32; 3] = [0.3, 0.59, 0.11];

/// The inline factor the engine applies between the adapted luminance and
/// the authored `Bloom adaption boost` in the gate fade - the constant at
/// `0x8b743c`.
pub const ADAPTION_FADE_SCALE: f32 = 0.25;

/// The resolve's read exposure: `maximum - min(adapted * boost, clamp)`, the `scale` the
/// resolve pass multiplies the scene by (`hd_bloom.wesl`'s `fs_encode`), for a caller that
/// applies the same stage to one draw rather than running the chain.
#[must_use]
pub fn exposure(adapted: f32, boost: f32, clamp: f32, maximum: f32) -> f32 {
    maximum - (adapted * boost).min(clamp)
}

/// The blur kernel of `FunkLayerBloomBlurVertical_fp`/`Horizontal_fp`:
/// nine taps, weights `1, 0.8, 0.5, 0.2, 0.1` mirrored, divided by exactly
/// 4.2 (the microcode's final `MUL` by `0.238095`).
pub const BLUR_WEIGHTS: [f32; 9] = [0.1, 0.2, 0.5, 0.8, 1.0, 0.8, 0.5, 0.2, 0.1];

/// The kernel's divisor, the microcode's own constant.
pub const BLUR_DIVISOR: f32 = 4.2;

/// One timestamp pair, split across the chain's first and last pass.
///
/// The same shape as `oag_post::motion_blur::ChainTimestamps`, for
/// the same reason: [`Chain::run`] is a fixed sequence of render passes -
/// two downsamples, the luminance ladder, adapt, gate, two blurs and the
/// encode - and wgpu writes a timestamp per *pass*, not per encoder span. The
/// opening index rides the first downsample and the closing one rides the
/// encode, covering the whole chain with one claimed
/// [`oag_gpu::timing::PassTimer`] slot. See
/// [`oag_gpu::timing::PassTimer::half_writes`].
///
/// **Unlike motion blur's, this chain never encodes nothing.** [`Chain::run`]
/// has no early return - the luminance ladder always has at least two
/// levels and the encode always runs - so a caller that claims a slot only
/// when it is about to call `run` never needs to give it back unwritten.
#[derive(Debug)]
pub struct ChainTimestamps<'a> {
    /// Opening timestamp only, for the chain's first pass.
    pub begin: wgpu::RenderPassTimestampWrites<'a>,
    /// Closing timestamp only, for the encode pass.
    pub end: wgpu::RenderPassTimestampWrites<'a>,
}

/// One circuit's `HDR and Bloom` values - the parameters the engine patches
/// into the gate and blur programs, read from `track.envsettings`. The
/// settings-block offsets each name maps to are read out of the registrar
/// at `0x003a83d8`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Params {
    /// `Bloom from alpha contribution`: the glow-mask term's weight.
    pub alpha_contribution: f32,
    /// `Bloom from frame contribution`: the luminance term's weight.
    pub frame_contribution: f32,
    /// `Bloom from frame exponent`: the luminance term's power.
    pub frame_exponent: f32,
    /// `Bloom horizontal size`: the horizontal blur's tap spacing, in texels
    /// of the blur buffer.
    pub horizontal_size: f32,
    /// `Bloom vertical size`: the vertical blur's tap spacing.
    pub vertical_size: f32,
    /// `Bloom adaption rate`: the adaptation lerp's per-frame rate.
    pub adaption_rate: f32,
    /// `Bloom adaption boost`: scales the adapted luminance in the gate
    /// fade, together with [`ADAPTION_FADE_SCALE`].
    pub adaption_boost: f32,
    /// `Tone adaption boost`: scales the adapted luminance in the resolve's
    /// exposure - `scale = max_brightness - min(adapted * this, clamp)`.
    pub tone_adaption_boost: f32,
    /// `Tone darkening clamp`: the cap on that product, i.e. how far below
    /// `Tone maximum brightness` the exposure can fall.
    pub tone_darkening_clamp: f32,
    /// `Tone maximum brightness`: the exposure on a black frame.
    pub tone_maximum_brightness: f32,
    /// `Bloom feedback`, the resolve's `scaleFeedback`: the weight of twice the feedback
    /// buffer (the quarter-res scene) against the scene, `lerp(scene, 2 * buffer, this)`.
    /// `0.0` on every circuit (none authors the key); a Zone race runs `-0.4`, which
    /// darkens a flat surface to `0.6` of itself and sharpens its edges
    /// (`docs/ghidra/functions/ps3-hdfury-eu/zone-frame.md`, "The feedback term").
    pub feedback: f32,
    /// The final composite reads the scene half a source texel off, `(0.5 / width,
    /// 0.5 / height)` of the drawn rectangle, so each pixel is the mean of four texels in
    /// linear light (a title's `final_composite_half_texel` rule, injected by the
    /// caller; this crate reaches no title). `false` reads on the texel centres.
    pub final_half_texel: bool,
    /// HD's boost and damage zoom-streak ring, when the title has one. See
    /// [`super::hd_zoom`].
    pub zoom: Option<super::hd_zoom::Tuning>,
    /// What the scene target this chain reads holds: with
    /// [`SceneStore::Encoded`] the two taps of the scene itself (the first
    /// downsample and the resolve) decode it back to linear light.
    pub store: SceneStore,
    /// Whether a scene that stores encoded values is drawn into the original's 8-bit
    /// target ([`oag_gpu::formats::SCENE_FORMAT_8BIT`]) rather than the float one. Ignored
    /// unless [`Self::store`] is [`SceneStore::Encoded`]: see
    /// [`oag_gpu::formats::scene_format`].
    pub eight_bit: bool,
    /// The curve the luminance ladder encodes a scene of linear light with: sRGB where
    /// the frame that scene ends in decodes with it (HD Fury's front-end backdrop, whose
    /// original stores those bytes), otherwise the 2.2 power the draws decode with.
    /// Ignored where [`Self::store`] already holds encoded values.
    pub adapt_srgb: bool,
}

impl Params {
    /// These parameters with [`Self::eight_bit`] set: the player's scene precision.
    #[must_use]
    pub fn with_eight_bit(self, eight_bit: bool) -> Self {
        Self { eight_bit, ..self }
    }
}

/// The scene target's format and how the two passes that read it decode it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SceneRead {
    /// [`SCENE_FORMAT`], holding linear light: read as it is.
    Float,
    /// [`SCENE_FORMAT`] holding encoded values: each tap decoded in the shader.
    FloatEncoded,
    /// The 8-bit target read through its sRGB view: the texture unit decodes and filters,
    /// one hardware tap.
    EightBitSrgbView,
    /// The 8-bit target where a view of another format is not offered (wgpu's GL backend,
    /// best effort): read as stored, each tap decoded in the shader.
    EightBitDecoded,
}

impl SceneRead {
    fn of(device: &wgpu::Device, params: &Params) -> Self {
        let format = oag_gpu::formats::scene_format(params.store, params.eight_bit);
        match (format == SCENE_FORMAT, params.store == SceneStore::Encoded) {
            (true, false) => Self::Float,
            (true, true) => Self::FloatEncoded,
            (false, _) if device.adapter_info().backend == wgpu::Backend::Gl => {
                Self::EightBitDecoded
            }
            (false, _) => Self::EightBitSrgbView,
        }
    }

    fn format(self) -> wgpu::TextureFormat {
        match self {
            Self::Float | Self::FloatEncoded => SCENE_FORMAT,
            Self::EightBitSrgbView | Self::EightBitDecoded => oag_gpu::formats::SCENE_FORMAT_8BIT,
        }
    }

    /// The pipeline constants of the first downsample, which reads the target as stored
    /// on every title: a bilinear tap of the encoded values, decoded after. Its view is
    /// the target's own, never the sRGB one, so its law is the float target's
    /// (`docs/rendering/hd-track-tone.md`, "The scene target is 8-bit by default").
    fn downsample_constants(self) -> &'static [(&'static str, f64)] {
        match self {
            Self::Float => &[],
            Self::FloatEncoded | Self::EightBitDecoded | Self::EightBitSrgbView => {
                &[("scene_encoded", 1.0)]
            }
        }
    }

    /// The pipeline constants of the ladder's first level, which taps the target as
    /// stored too.
    fn ladder_constants(self, adapt_srgb: bool) -> Vec<(&'static str, f64)> {
        let mut constants = self.downsample_constants().to_vec();
        if adapt_srgb {
            constants.push(("adapt_srgb", 1.0));
        }
        constants
    }

    /// The pipeline constants of the resolve.
    fn resolve_constants(self) -> &'static [(&'static str, f64)] {
        match self {
            Self::Float => &[],
            Self::FloatEncoded | Self::EightBitDecoded => &[("scene_encoded", 1.0)],
            Self::EightBitSrgbView => &[("scene_srgb_view", 1.0)],
        }
    }
}

/// A scratch colour buffer: sampled by the next pass, drawn into by this one.
#[derive(Debug, Clone)]
struct Target {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

impl Target {
    fn new(device: &wgpu::Device, label: &str, size: (u32, u32)) -> Self {
        Self::with_format(device, label, size, SCENE_FORMAT, &[])
    }

    /// A 1x1 adaptation state, which [`Chain::adapted`] copies out.
    fn state(device: &wgpu::Device, label: &str) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: SCENE_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Self { texture, view }
    }

    fn with_format(
        device: &wgpu::Device,
        label: &str,
        (width, height): (u32, u32),
        format: wgpu::TextureFormat,
        view_formats: &[wgpu::TextureFormat],
    ) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: width.max(1),
                height: height.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            // A test writes its scene texels directly.
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | if cfg!(test) {
                    wgpu::TextureUsages::COPY_DST
                } else {
                    wgpu::TextureUsages::empty()
                },
            view_formats,
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Self { texture, view }
    }
}

/// The uniform block `hd_bloom.wesl` reads, one per pass.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Constants {
    step: [f32; 2],
    alpha_contribution: f32,
    frame_contribution: f32,
    frame_exponent: f32,
    adaption_rate: f32,
    adaption_boost: f32,
    tone_adaption_boost: f32,
    tone_darkening_clamp: f32,
    tone_maximum_brightness: f32,
    /// The resolve's read offset in the drawn rectangle's `0..1`; zero for every pass but
    /// the scene-read one, and for a title that reads on the texel centres.
    read_shift: [f32; 2],
    /// Which sub-rectangle of every source in the chain was drawn.
    ///
    /// **One pair for the whole ladder**, which is what makes this tractable:
    /// each level's viewport is its own size times the same fraction, so the
    /// scale from a level's `0..1` onto its drawn rectangle is that fraction at
    /// every level. Exactly `1.0` on both until a controller moves the render
    /// extent - see `post::sub_rectangle`.
    uv_scale: [f32; 2],
    uv_max: [f32; 2],
    /// Where the drawn rectangle starts **in the scene target**, and the clamp half a texel
    /// inside its far edge there. Only the two taps that read the scene itself use them
    /// (`drawn_scene` in the shader); every other pass reads a scratch texture whose
    /// rectangle starts at its top-left. `(0, 0)` and `uv_max` for every whole picture, so
    /// the bits they read are the ones they always read.
    uv_offset: [f32; 2],
    scene_max: [f32; 2],
    /// The adapted luma the adaptation pass writes instead of lerping towards the scene's
    /// ([`Chain::pin_adapted`]); negative leaves the lerp.
    pinned_luma: f32,
    /// The resolve's `scaleFeedback` ([`Params::feedback`]).
    feedback: f32,
}

/// How a pass's `0..1` maps onto what was drawn: the scale and clamp of the scratch levels
/// (every level is the same fraction of its target) and the offset and clamp of the scene
/// target, where a split view's rectangle need not start at the corner.
#[derive(Clone, Copy)]
struct Mapping {
    scale: [f32; 2],
    max: [f32; 2],
    offset: [f32; 2],
    scene_max: [f32; 2],
}

impl Mapping {
    /// The rectangle `viewport` pixels across that starts at `origin` of a scene target of
    /// `scene` pixels. The scratch levels start at their corners whatever `origin` is.
    fn at(origin: (u32, u32), viewport: (u32, u32), scene: (u32, u32)) -> Self {
        let (scale, max) = super::sub_rectangle(viewport, scene);
        let (offset, _, scene_max) = super::sub_rectangle_at(origin, viewport, scene);
        Self {
            scale,
            max,
            offset,
            scene_max,
        }
    }

    /// Exactly the whole-picture mapping the chain had before a split could start anywhere.
    fn whole() -> Self {
        Self {
            scale: [1.0, 1.0],
            max: [1.0, 1.0],
            offset: [0.0, 0.0],
            scene_max: [1.0, 1.0],
        }
    }
}

impl Constants {
    fn new(params: Params, step: [f32; 2], rect: Mapping) -> Self {
        Self {
            step,
            alpha_contribution: params.alpha_contribution,
            frame_contribution: params.frame_contribution,
            frame_exponent: params.frame_exponent,
            adaption_rate: params.adaption_rate,
            adaption_boost: params.adaption_boost,
            tone_adaption_boost: params.tone_adaption_boost,
            tone_darkening_clamp: params.tone_darkening_clamp,
            tone_maximum_brightness: params.tone_maximum_brightness,
            read_shift: [0.0; 2],
            uv_scale: rect.scale,
            uv_max: rect.max,
            uv_offset: rect.offset,
            scene_max: rect.scene_max,
            pinned_luma: -1.0,
            feedback: params.feedback,
        }
    }
}

/// One ready-to-run pass: pipeline, its input bindings, its output.
#[derive(Debug)]
struct Pass {
    group: wgpu::BindGroup,
    target: wgpu::TextureView,
    /// `target`'s full dimensions. The rectangle actually drawn is this times
    /// the render extent's fraction of the scene target, computed at run time
    /// because the fraction is not known when the targets are built.
    level: (u32, u32),
}

/// Everything sized to the viewport, rebuilt whole on resize.
#[derive(Debug)]
struct Sized {
    scene: Target,
    /// Downsample scene -> half -> quarter, on the copy pipeline, in order: the gate's
    /// and the blur's quarter-res scene.
    downsamples: Vec<Pass>,
    /// The luminance ladder from the scene to its last level, which the adaptation reads.
    ladder: Vec<Pass>,
    /// The window's own picture: its adaptation and the passes bound to it.
    window: Lane,
    blur_vertical: Pass,
    blur_horizontal: Pass,
    /// The scene target's dimensions - the allocation every level below is a
    /// fraction of.
    scene_size: (u32, u32),
    /// The quarter buffer's dimensions, which the blur tap spacing is measured
    /// against. Kept because that divisor moves with the render extent.
    quarter: (u32, u32),
    /// The four uniform buffers: `still`, the two blurs, then the one the scene-reading
    /// passes use. All carry the drawn rectangle, so all are rewritten when it moves -
    /// which is why they are `COPY_DST` rather than mapped once at creation.
    buffers: [wgpu::Buffer; 4],
    /// What a split seat's lane binds, so one can be built later.
    inputs: LaneInputs,
    #[expect(dead_code, reason = "held so the views stay valid")]
    scratch: Vec<Target>,
}

/// The whole HD post chain: the float scene target and every pass between
/// it and the caller's surface.
#[derive(Debug)]
pub struct Chain {
    params: Params,
    /// How the scene target is stored and read.
    read: SceneRead,
    glow: Glow,
    copy: wgpu::RenderPipeline,
    /// `copy` for the first downsample, the one that reads the scene target.
    copy_scene: wgpu::RenderPipeline,
    /// The luminance ladder's first level, which taps the scene target.
    ladder_first: wgpu::RenderPipeline,
    /// Its later levels, each one tap of the level before.
    ladder: wgpu::RenderPipeline,
    adapt: wgpu::RenderPipeline,
    /// The adapt pipeline with the lerp rate forced to 1, run once: the
    /// state starts at zero and a single captured frame would otherwise
    /// show the never-adapted picture. See the module header.
    adapt_jump: wgpu::RenderPipeline,
    gate: wgpu::RenderPipeline,
    /// The gate of [`Glow::Reduced`], over the scene target itself.
    gate_reduced: wgpu::RenderPipeline,
    blur: wgpu::RenderPipeline,
    encode: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    sized: Sized,
    /// Each split seat's adaptation, built when a split first draws it. See `lanes.rs`.
    seats: crate::seat_lanes::SeatLanes<Lane>,
    /// The right stereo eye's adaptation, built when stereo first draws it
    /// ([`Self::run_eye`]); the left eye's is the window's.
    right_eye: std::cell::RefCell<Option<Lane>>,
    /// The luma every adaptation pass writes, in place of the lerp. See [`Self::pin_adapted`].
    pinned: Option<f32>,
    /// What the four uniform buffers last held, so a frame that moved nothing writes nothing.
    written: std::cell::Cell<Option<Placement>>,
    /// The zoom-streak ring, when the title has one, and the pulses it draws
    /// this frame. See `zoom.rs`.
    zoom: Option<super::hd_zoom::Zoom>,
    zoom_frame: std::cell::Cell<Option<super::hd_zoom::Frame>>,
}

impl Chain {
    /// Builds the pipelines and the targets for a viewport of `size`.
    ///
    /// `surface_format` is the caller's own target, which only the encode
    /// pass touches; everything before it runs on [`SCENE_FORMAT`].
    ///
    /// # Errors
    ///
    /// Propagates a shader or pipeline that will not build.
    pub fn new(
        device: &wgpu::Device,
        surface_format: wgpu::TextureFormat,
        size: (u32, u32),
        params: Params,
        glow: Glow,
    ) -> Result<Self> {
        let shader = crate::pass::shader(
            device,
            "hd bloom",
            include_str!(concat!(env!("OUT_DIR"), "/hd_bloom.wgsl")),
        );
        // The fullscreen triple at 0..2, then the two extra source textures
        // this pass alone reads - so it composes the entries rather than
        // calling `fullscreen_layout`, which stops at binding 2.
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("hd bloom"),
            entries: &[
                texture_entry(0),
                sampler_entry(1),
                uniform_entry(2),
                texture_entry(3),
                texture_entry(4),
                texture_entry(5),
            ],
        });
        // Bilinear and clamped. The downsample microcode is a single tap
        // whose filtering it leaves to the sampler, which over an exact 2x
        // halving makes each tap the 2x2 box mean - what the luminance
        // reduction wants - and clamping keeps the blur from wrapping glow
        // across the frame edge.
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("hd bloom"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("hd bloom"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = |label: &str,
                        entry: &str,
                        format: wgpu::TextureFormat,
                        blend: Option<wgpu::BlendState>,
                        constants: &[(&str, f64)]| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions {
                        constants,
                        ..Default::default()
                    },
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: oag_gpu::driver_cache::handle(device).as_ref(),
            })
        };
        let read = SceneRead::of(device, &params);
        let copy = pipeline("hd bloom copy", "fs_copy", SCENE_FORMAT, None, &[]);
        let copy_scene = pipeline(
            "hd bloom copy scene",
            "fs_copy",
            SCENE_FORMAT,
            None,
            read.downsample_constants(),
        );
        let ladder_first = pipeline(
            "hd bloom ladder first",
            "fs_ladder_first",
            ladder::FORMAT,
            None,
            &read.ladder_constants(params.adapt_srgb),
        );
        let ladder = pipeline("hd bloom ladder", "fs_ladder", ladder::FORMAT, None, &[]);
        let adapt = pipeline("hd bloom adapt", "fs_adapt", SCENE_FORMAT, None, &[]);
        let adapt_jump = pipeline(
            "hd bloom adapt jump",
            "fs_adapt",
            SCENE_FORMAT,
            None,
            &[("rate_override", 1.0)],
        );
        let gate = pipeline("hd bloom gate", "fs_gate", SCENE_FORMAT, None, &[]);
        let gate_reduced = pipeline(
            "hd bloom gate reduced",
            "fs_gate_reduced",
            SCENE_FORMAT,
            None,
            read.downsample_constants(),
        );
        let blur = pipeline("hd bloom blur", "fs_blur", SCENE_FORMAT, None, &[]);
        // No separate composite pass: the read resolve
        // (`downsamplescaleaddfeedback_fp`) adds the bloom itself, after
        // the exposure scale - see `fs_encode`.
        let encode = pipeline(
            "hd encode",
            "fs_encode",
            surface_format.remove_srgb_suffix(),
            None,
            read.resolve_constants(),
        );
        let sized = Self::sized(device, &layout, &sampler, size, params, read, glow, None);
        let zoom = Self::zoom_for(device, &params, &sized, read.format())?;
        Ok(Self {
            params,
            read,
            glow,
            copy,
            copy_scene,
            ladder_first,
            ladder,
            adapt,
            adapt_jump,
            gate,
            gate_reduced,
            blur,
            encode,
            layout,
            sampler,
            sized,
            seats: crate::seat_lanes::SeatLanes::default(),
            right_eye: std::cell::RefCell::new(None),
            pinned: None,
            written: std::cell::Cell::new(None),
            zoom,
            zoom_frame: std::cell::Cell::new(None),
        })
    }

    /// Replaces the authored constants with `params`' from the next run on and keeps the
    /// adapted luma: a front end whose screen loads another `HDR and Bloom` block into the
    /// running chain. What the chain was built for stays as built (the scene's store and
    /// precision, the half-texel read, the zoom ring).
    pub fn set_settings(&mut self, params: Params) {
        self.params = Params {
            final_half_texel: self.params.final_half_texel,
            zoom: self.params.zoom,
            store: self.params.store,
            eight_bit: self.params.eight_bit,
            adapt_srgb: self.params.adapt_srgb,
            ..params
        };
        self.written.set(None);
    }

    /// States the adapted luma from the next run on, so the exposure and the gate's fade are
    /// those of a frame whose average the caller knows rather than the scene's own: a capture
    /// that lines up with a reading of the original. `None` returns to the lerp.
    pub fn pin_adapted(&mut self, luma: Option<f32>) {
        self.pinned = luma;
        self.written.set(None);
    }

    /// The window's adapted luma as the last run left it, read back from the GPU: a
    /// capture's report of what its exposure followed. Waits on the device.
    #[must_use]
    pub fn adapted(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> f32 {
        self.sized.window.read_adapted(device, queue)
    }

    /// What the scene target holds, which every pipeline drawing into it is
    /// built for ([`Params::store`]).
    #[must_use]
    pub fn store(&self) -> SceneStore {
        self.params.store
    }

    /// The format of the scene target the race pass draws into: every pipeline drawing
    /// there is built against it.
    #[must_use]
    pub fn scene_format(&self) -> wgpu::TextureFormat {
        self.read.format()
    }

    /// The scene target the race pass draws into.
    #[must_use]
    pub fn scene_view(&self) -> &wgpu::TextureView {
        &self.sized.scene.view
    }

    /// The scene target's texture, for a test that writes its texels directly.
    #[cfg(test)]
    fn scene_texture(&self) -> &wgpu::Texture {
        &self.sized.scene.texture
    }

    /// Rebuilds the targets for a new viewport size. The adaptation state
    /// is kept (`Lane::adaptation`).
    pub fn resize(&mut self, device: &wgpu::Device, size: (u32, u32)) {
        self.rebuild(device, size);
    }

    /// Draws the glow as `glow` from the next run on, keeping the adapted luma. Nothing is
    /// rebuilt when it already does.
    pub fn set_glow(&mut self, device: &wgpu::Device, glow: Glow) {
        if self.glow != glow {
            self.glow = glow;
            self.rebuild(device, self.sized.scene_size);
        }
    }

    fn rebuild(&mut self, device: &wgpu::Device, size: (u32, u32)) {
        // The window's adaptation is the picture's, not the targets': it is kept, so a
        // reallocation does not seed it again from one frame.
        let adaptation = self.sized.window.adaptation();
        let right_eye = self
            .right_eye
            .get_mut()
            .take()
            .map(|lane| lane.adaptation());
        self.sized = Self::sized(
            device,
            &self.layout,
            &self.sampler,
            size,
            self.params,
            self.read,
            self.glow,
            Some(adaptation),
        );
        self.zoom = Self::zoom_for(device, &self.params, &self.sized, self.read.format())
            .ok()
            .flatten();
        // The uniform buffers are new and hold the whole rectangle, so whatever was last
        // written is no longer what is in them, and the seats' lanes were bound to the old
        // levels.
        self.written.set(None);
        self.seats.clear();
        *self.right_eye.get_mut() = right_eye.map(|kept| {
            Lane::new(
                device,
                &self.layout,
                &self.sampler,
                &self.sized.inputs,
                Some(kept),
            )
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn sized(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        (width, height): (u32, u32),
        params: Params,
        read: SceneRead,
        glow: Glow,
        kept: Option<lanes::Adaptation>,
    ) -> Sized {
        let (width, height) = (width.max(1), height.max(1));
        let half = ((width / 2).max(1), (height / 2).max(1));
        let quarter = ((width / 4).max(1), (height / 4).max(1));
        let eighth = ((width / 8).max(1), (height / 8).max(1));
        let srgb = [oag_gpu::formats::SCENE_READ_8BIT];
        let scene = Target::with_format(
            device,
            "hd scene",
            (width, height),
            read.format(),
            if read == SceneRead::EightBitSrgbView {
                &srgb
            } else {
                &[]
            },
        );
        // What the resolve samples: the sRGB view of the 8-bit target, which decodes on
        // fetch, or the target itself. The first downsample reads the target itself.
        let scene_sampled = if read == SceneRead::EightBitSrgbView {
            scene.texture.create_view(&wgpu::TextureViewDescriptor {
                label: Some("hd scene, sRGB read"),
                format: Some(oag_gpu::formats::SCENE_READ_8BIT),
                ..Default::default()
            })
        } else {
            scene.view.clone()
        };
        let half_target = Target::new(device, "hd bloom half", half);
        let quarter_a = Target::new(device, "hd bloom quarter a", quarter);
        let quarter_b = Target::new(device, "hd bloom quarter b", quarter);
        // The vertical blur's own target, so `quarter_a` still holds the quarter-res
        // scene when the resolve reads it as its feedback buffer.
        let quarter_c = Target::new(device, "hd bloom quarter c", quarter);
        // The reduced glow's own pair: the gate's target and the vertical blur's.
        let reduced = (glow == Glow::Reduced).then(|| {
            [
                Target::new(device, "hd bloom eighth a", eighth),
                Target::new(device, "hd bloom eighth b", eighth),
            ]
        });
        let levels: Vec<(Target, (u32, u32))> = ladder::sizes((width, height))
            .into_iter()
            .map(|level| {
                let target =
                    Target::with_format(device, "hd bloom ladder", level, ladder::FORMAT, &[]);
                (target, level)
            })
            .collect();

        let constants = |label: &str| {
            oag_gpu::init_buffer::init(
                device,
                label,
                wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                bytemuck::bytes_of(&Constants::new(params, [0.0, 0.0], Mapping::whole())),
            )
        };
        let still = constants("hd bloom constants");
        let vertical = constants("hd bloom blur-v constants");
        let horizontal = constants("hd bloom blur-h constants");
        let scene_read = constants("hd bloom scene-read constants");

        let pass = |label: &str,
                    source: &wgpu::TextureView,
                    buffer: &wgpu::Buffer,
                    target: &wgpu::TextureView,
                    level: (u32, u32)| Pass {
            // The unused input slots of a pass bind whatever view is already bound
            // elsewhere in the pass and never its own target: a texture bound for sampling
            // in the pass that renders into it - even unread - is a usage conflict.
            group: bind_group(
                device,
                layout,
                sampler,
                label,
                [source, source, source, source],
                buffer,
            ),
            target: target.clone(),
            level,
        };

        let downsamples = vec![
            pass(
                "hd bloom to-half",
                &scene.view,
                &scene_read,
                &half_target.view,
                half,
            ),
            pass(
                "hd bloom to-quarter",
                &half_target.view,
                &still,
                &quarter_a.view,
                quarter,
            ),
        ];
        let mut ladder = Vec::with_capacity(levels.len());
        let (mut previous, mut buffer) = (&scene.view, &scene_read);
        for (target, level) in &levels {
            ladder.push(pass(
                "hd bloom ladder",
                previous,
                buffer,
                &target.view,
                *level,
            ));
            (previous, buffer) = (&target.view, &still);
        }
        let mean = previous;
        // What the gate reads and writes, what the blurs ping-pong between, and what the
        // resolve then reads as the bloom: the first is left holding the finished glow.
        let (gate_source, gate_buffer, glow_target, glow_scratch, glow_level) = match &reduced {
            Some([a, b]) => (&scene.view, &scene_read, a, b, eighth),
            None => (&quarter_a.view, &still, &quarter_b, &quarter_c, quarter),
        };
        let inputs = LaneInputs {
            scene: scene_sampled,
            quarter_a: quarter_a.view.clone(),
            gate_source: gate_source.clone(),
            gate_buffer: gate_buffer.clone(),
            glow: glow_target.view.clone(),
            glow_level,
            mean: mean.clone(),
            still: still.clone(),
            scene_read: scene_read.clone(),
            extent: (width, height),
        };
        let window = Lane::new(device, layout, sampler, &inputs, kept);
        let blur_vertical = pass(
            "hd bloom blur-v",
            &glow_target.view,
            &vertical,
            &glow_scratch.view,
            glow_level,
        );
        let blur_horizontal = pass(
            "hd bloom blur-h",
            &glow_scratch.view,
            &horizontal,
            &glow_target.view,
            glow_level,
        );
        let mut scratch = vec![half_target, quarter_a, quarter_b, quarter_c];
        scratch.extend(reduced.into_iter().flatten());
        scratch.extend(levels.into_iter().map(|(target, _)| target));
        Sized {
            scene,
            scene_size: (width, height),
            quarter,
            buffers: [still, vertical, horizontal, scene_read],
            downsamples,
            ladder,
            window,
            blur_vertical,
            blur_horizontal,
            inputs,
            scratch,
        }
    }

    /// Runs the chain: the downsamples, the luminance ladder, the adaptation update, the
    /// gate, the two blurs, and the read resolve into `view`. The pass
    /// order is `FUN_003b4690`'s own, the resolve `FUN_003e3268`'s.
    ///
    /// `viewport` is the rectangle of the scene target that was drawn this
    /// frame. **Every level of the ladder follows it by the same fraction**,
    /// which is what lets one UV scale cover the chain - and what keeps the
    /// luminance ladder reading the picture rather than the cleared
    /// region beside it. The blur's tap spacing follows it too: the
    /// executable measures `Bloom vertical size` against its quarter *frame*,
    /// and under a short extent the frame is the extent, so leaving the
    /// divisor on the resource would widen the glow as a fraction of the
    /// picture every time the scale fell.
    ///
    /// `origin` is where that rectangle sits inside `view` - `(0, 0)` unless
    /// the caller letterboxed the scene, in which case it is the fitted
    /// rectangle's own top-left. **Every internal stage ignores it**: the
    /// downsample ladder, the adaptation, the gate and the two blurs all
    /// target a dedicated scratch texture sized exactly to their own level,
    /// so `(0, 0)` is already that texture's own top-left corner. Only the
    /// last pass, "hd encode", writes into `view` itself - the same shared
    /// canvas the scene pass drew the letterboxed rectangle into - and has to
    /// start at the same corner the scene did, or it resolves a rectangle
    /// shifted from the one that was actually drawn. Found the same way
    /// `hd-frame-compare.py`'s own doc comment did: a black strip at the
    /// canvas edge under a letterboxed aspect, present with bloom either on
    /// or off, gone once `origin` is threaded here. See
    /// `crates/raceplay/src/scene/frame.rs`'s call site.
    pub fn run(
        &self,
        queue: &dyn oag_gpu::writes::Writes,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        origin: (f32, f32),
        viewport: (u32, u32),
        timestamps: Option<ChainTimestamps<'_>>,
    ) {
        self.run_placed(
            queue,
            encoder,
            view,
            &self.sized.window,
            Placement::whole(origin, viewport),
            timestamps,
        );
    }

    /// Builds the right stereo eye's adaptation lane, unless it is built, starting it from
    /// where the window's lane stands, so two equal eyes keep equal exposures. Before the first
    /// [`Self::run_eye`] for the right eye.
    pub fn prepare_right_eye(&self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let mut lane = self.right_eye.borrow_mut();
        if lane.is_some() {
            return;
        }
        let new = Lane::new(
            device,
            &self.layout,
            &self.sampler,
            &self.sized.inputs,
            None,
        );
        new.copy_from(device, queue, &self.sized.window);
        *lane = Some(new);
    }

    /// [`Self::run`] for a stereo eye: the left eye adapts in the window's lane, the right
    /// in one of its own ([`Self::prepare_right_eye`]), so each eye keeps its exposure from
    /// frame to frame and neither steps the other's (ADR-0129 decision 2). Call it once per eye
    /// per frame, each with its own submission, as [`Self::run_view`] is.
    pub fn run_eye(
        &self,
        queue: &dyn oag_gpu::writes::Writes,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        (origin, viewport): ((f32, f32), (u32, u32)),
        right: bool,
        timestamps: Option<ChainTimestamps<'_>>,
    ) {
        let lane = self.right_eye.borrow();
        let lane = match lane.as_ref() {
            Some(lane) if right => lane,
            _ => {
                debug_assert!(!right, "the right eye's lane is prepared before it runs");
                self.run(queue, encoder, view, origin, viewport, timestamps);
                return;
            }
        };
        self.run_placed(
            queue,
            encoder,
            view,
            lane,
            Placement::whole(origin, viewport),
            timestamps,
        );
    }

    /// [`Self::run`] over a scene that changed since the last run, which is still the same
    /// frame: the adaptation is stepped from the state that run started from, not from the one
    /// it left, so redrawing a frame twice adapts once. Only after a [`Self::run`].
    pub fn run_again(
        &self,
        queue: &dyn oag_gpu::writes::Writes,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        origin: (f32, f32),
        viewport: (u32, u32),
        timestamps: Option<ChainTimestamps<'_>>,
    ) {
        let lane = &self.sized.window;
        lane.current.set(1 - lane.current.get());
        lane.fresh.set(lane.jumped.get());
        self.run(queue, encoder, view, origin, viewport, timestamps);
    }

    /// [`Self::run_again`] for a stereo eye, as [`Self::run_eye`] is [`Self::run`]'s.
    pub fn run_again_eye(
        &self,
        queue: &dyn oag_gpu::writes::Writes,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        (origin, viewport): ((f32, f32), (u32, u32)),
        right: bool,
        timestamps: Option<ChainTimestamps<'_>>,
    ) {
        if right && let Some(lane) = self.right_eye.borrow().as_ref() {
            lane.current.set(1 - lane.current.get());
            lane.fresh.set(lane.jumped.get());
        } else if !right {
            let lane = &self.sized.window;
            lane.current.set(1 - lane.current.get());
            lane.fresh.set(lane.jumped.get());
        }
        self.run_eye(queue, encoder, view, (origin, viewport), right, timestamps);
    }

    /// [`Chain::run`] for a rectangle that need not start at the corner, with the lane it
    /// adapts in. A whole picture is `source` `(0, 0)`, `reference` its own size and a
    /// reach of `(1, 1)`, which is every bit the chain ever drew.
    fn run_placed(
        &self,
        queue: &dyn oag_gpu::writes::Writes,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        lane: &Lane,
        placement: Placement,
        timestamps: Option<ChainTimestamps<'_>>,
    ) {
        let scene = self.sized.scene_size;
        let clamp = |size: (u32, u32)| (size.0.clamp(1, scene.0), size.1.clamp(1, scene.1));
        let viewport = clamp(placement.viewport);
        let reach = placement.reach;
        let origin = placement.dest;
        let placement = Placement {
            viewport,
            reference: clamp(placement.reference),
            ..placement
        };
        if self.written.get() != Some(placement) {
            let scene_rect = Mapping::at(placement.source, viewport, scene);
            // Only the passes that read the scene target itself see where its rectangle
            // starts; the scratch levels all start at their corners.
            let rect = Mapping {
                offset: [0.0, 0.0],
                scene_max: scene_rect.max,
                ..scene_rect
            };
            // The blur's step is authored against a whole frame's quarter buffer.
            let quarter = level_viewport(self.sized.quarter, placement.reference, scene);
            let write = |buffer: &wgpu::Buffer, step: [f32; 2], rect: Mapping| {
                queue.write_buffer(
                    buffer,
                    0,
                    bytemuck::bytes_of(&Constants {
                        pinned_luma: self.pinned.unwrap_or(-1.0),
                        ..Constants::new(self.params, step, rect)
                    }),
                );
            };
            write(&self.sized.buffers[0], [0.0, 0.0], rect);
            write(
                &self.sized.buffers[1],
                [0.0, self.params.vertical_size / quarter.1 as f32 * reach.1],
                rect,
            );
            write(
                &self.sized.buffers[2],
                [
                    self.params.horizontal_size / quarter.0 as f32 * reach.0,
                    0.0,
                ],
                rect,
            );
            let read = Constants {
                read_shift: if self.params.final_half_texel {
                    [0.5 / viewport.0 as f32, 0.5 / viewport.1 as f32]
                } else {
                    [0.0; 2]
                },
                pinned_luma: self.pinned.unwrap_or(-1.0),
                ..Constants::new(self.params, [0.0, 0.0], scene_rect)
            };
            queue.write_buffer(&self.sized.buffers[3], 0, bytemuck::bytes_of(&read));
            self.written.set(Some(placement));
        }

        // **The two halves, taken apart here rather than carried into the
        // closure.** `RenderPassTimestampWrites` borrows `self.queries` and is
        // `Clone` but not `Copy`, and `.take()` on an `Option` is the cheapest
        // way to hand the opening write to exactly one call and the closing
        // one to exactly one other, out of however many this function makes.
        let (mut opening, mut closing) = match timestamps {
            Some(pair) => (Some(pair.begin), Some(pair.end)),
            None => (None, None),
        };

        let pass =
            |encoder: &mut wgpu::CommandEncoder,
             label: &'static str,
             pipeline: &wgpu::RenderPipeline,
             stage: &Pass,
             target: Option<&wgpu::TextureView>,
             load: wgpu::LoadOp<wgpu::Color>,
             // `(0.0, 0.0)` for every internal stage: each targets a
             // dedicated scratch texture sized exactly to its own level, so
             // that texture's own top-left is already the right corner. Only
             // "hd encode" passes the scene's real `origin` - see this
             // method's own doc comment.
             origin: (f32, f32),
             timestamp_writes: Option<wgpu::RenderPassTimestampWrites<'_>>| {
                let rect = level_viewport(stage.level, viewport, scene);
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some(label),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: target.unwrap_or(&stage.target),
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                oag_gpu::perfprobe::marks::mark(&mut pass, label);
                pass.set_pipeline(pipeline);
                pass.set_viewport(origin.0, origin.1, rect.0 as f32, rect.1 as f32, 0.0, 1.0);
                pass.set_bind_group(0, &stage.group, &[]);
                pass.draw(0..3, 0..1);
                oag_gpu::perfprobe::marks::close(&mut pass);
            };
        let clear = wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT);
        // The ladder always has levels, so the opening write lands on a real pass whether
        // or not the copies run, and `opening` never survives this loop unconsumed.
        let copies = self
            .sized
            .downsamples
            .iter()
            .zip([&self.copy_scene, &self.copy])
            .map(|(stage, pipeline)| ("hd bloom downsample", pipeline, stage));
        let levels = self.sized.ladder.iter().enumerate().map(|(index, stage)| {
            let pipeline = if index == 0 {
                &self.ladder_first
            } else {
                &self.ladder
            };
            ("hd bloom ladder", pipeline, stage)
        });
        let ring_draws = placement.zoom
            && self.zoom.is_some()
            && self.zoom_frame.get().is_some_and(|frame| frame.active());
        let copying = glow::needs_quarter(self.glow, self.params.feedback, ring_draws);
        let copies = copies.filter(|_| copying);
        for (label, pipeline, stage) in copies.chain(levels) {
            pass(
                encoder,
                label,
                pipeline,
                stage,
                None,
                clear,
                (0.0, 0.0),
                opening.take(),
            );
        }
        if placement.zoom {
            if glow::steps_history(self.glow, ring_draws) {
                self.zoom_history(queue, encoder, viewport);
            } else if let Some(zoom) = &self.zoom {
                zoom.forget();
            }
        }
        let current = lane.current.get();
        let jumped = lane.fresh.replace(false);
        lane.jumped.set(jumped);
        let adapt_pipeline = if jumped {
            &self.adapt_jump
        } else {
            &self.adapt
        };
        pass(
            encoder,
            "hd bloom adapt",
            adapt_pipeline,
            &lane.adapt[current],
            None,
            clear,
            (0.0, 0.0),
            None,
        );
        let gate = match self.glow {
            Glow::Drawn => Some(&self.gate),
            Glow::Reduced => Some(&self.gate_reduced),
            // No pass at all: the resolve's bloom input is a target nothing writes.
            Glow::Suppressed => None,
        };
        if let Some(gate) = gate {
            pass(
                encoder,
                "hd bloom gate",
                gate,
                &lane.gate[current],
                None,
                clear,
                (0.0, 0.0),
                None,
            );
            pass(
                encoder,
                "hd bloom blur-v",
                &self.blur,
                &self.sized.blur_vertical,
                None,
                clear,
                (0.0, 0.0),
                None,
            );
            pass(
                encoder,
                "hd bloom blur-h",
                &self.blur,
                &self.sized.blur_horizontal,
                None,
                clear,
                (0.0, 0.0),
                None,
            );
        }
        if placement.zoom {
            self.zoom_ring(queue, encoder, viewport);
        }
        // The closing write, on the chain's genuinely last pass - see
        // [`ChainTimestamps`]. The only stage that writes into `view` (the
        // caller's shared canvas) rather than a dedicated scratch texture, so
        // it is the only one that needs `origin`.
        pass(
            encoder,
            "hd encode",
            &self.encode,
            &lane.encode[current],
            Some(view),
            placement.load,
            origin,
            closing.take(),
        );
        lane.current.set(1 - current);
    }
}

/// Where a run draws: what it reads of the scene target, where it writes, and what the
/// uniform buffers must hold for it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Placement {
    /// The corner of the rectangle in the scene target.
    source: (u32, u32),
    /// The corner of the rectangle in the frame it resolves into.
    dest: (f32, f32),
    viewport: (u32, u32),
    /// The size of the whole picture, which the blur's tap spacing is authored against.
    reference: (u32, u32),
    reach: (f32, f32),
    /// The resolve's load: the first rectangle of a frame clears the whole frame.
    load: wgpu::LoadOp<wgpu::Color>,
    /// Whether the zoom streak draws. A split's views draw none.
    zoom: bool,
}

impl Placement {
    /// A whole picture: its rectangle at `origin` of the frame, every bit the chain ever drew,
    /// clearing the frame and drawing the zoom streak.
    fn whole(origin: (f32, f32), viewport: (u32, u32)) -> Self {
        Self {
            source: (0, 0),
            dest: origin,
            viewport,
            reference: viewport,
            reach: (1.0, 1.0),
            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
            zoom: true,
        }
    }
}

/// One pass's bindings: its source, the adapted-luminance state, the blurred bloom, the
/// resolve's feedback buffer and its constants.
fn bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    label: &str,
    [source, state, bloom, feedback]: [&wgpu::TextureView; 4],
    buffer: &wgpu::Buffer,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(source),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(state),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::TextureView(bloom),
            },
            wgpu::BindGroupEntry {
                binding: 5,
                resource: wgpu::BindingResource::TextureView(feedback),
            },
        ],
    })
}

/// The rectangle drawn into a target of `level`, given the scene's own drawn
/// rectangle.
///
/// The same fraction at every level, rounded and floored at one texel: the
/// ladder ends at a strip one texel across, and a level that rounded to zero would be a pass
/// that drew nothing into the texture the next one reads.
fn level_viewport(level: (u32, u32), viewport: (u32, u32), scene: (u32, u32)) -> (u32, u32) {
    let axis = |size: u32, drawn: u32, whole: u32| {
        if drawn >= whole || whole == 0 {
            return size.max(1);
        }
        let scaled = (f64::from(size) * f64::from(drawn) / f64::from(whole)).round();
        (scaled as u32).clamp(1, size.max(1))
    };
    (
        axis(level.0, viewport.0, scene.0),
        axis(level.1, viewport.1, scene.1),
    )
}

mod glow;
mod ladder;
mod lanes;
mod zoom;

#[cfg(test)]
mod glow_tests;
#[cfg(test)]
mod half_texel_tests;
#[cfg(test)]
mod ladder_tests;
#[cfg(test)]
mod split_tests;
#[cfg(test)]
mod tests;
