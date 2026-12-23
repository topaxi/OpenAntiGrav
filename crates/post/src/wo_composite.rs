//! Wipeout 2048's race post chain: a linear float scene target in the gamma-2
//! space 2048's lit programs work in, the `wo_*` gate, blurs and composite over
//! it, and the exposure the composite applies, adapted once a frame.
//!
//! Recovered from `eboot.elf` (patch v1.04) on 2026-10-26: the CPU side that
//! creates the targets (`PostFx_CreateTargets`, `0x81037670`), runs the passes
//! (`PostFx_RenderChain`, `0x810387b4`) and steps the exposure
//! (`Exposure_AdaptFromReadback`, `0x8103d148`), and every program read off
//! Vita3K's translation of it. See
//! [exposure.md](../../../../docs/ghidra/functions/vita-2048-eu-v104/exposure.md).
//! The arithmetic is [`law`]; this module runs it on the GPU, in the original's
//! order:
//!
//! 1. the gate, four scene taps into a quarter-resolution 8-bit target:
//!    `rgb = (E * clamp(Lg - Gate, 0, 1))^2 * s`, `alpha = Lg / 4`;
//! 2. two six-tap blurs along the two diagonals, quarter target to quarter
//!    target;
//! 3. the composite into the caller's view,
//!    `sqrt(e L / (1 + L) + BloomFactor * bloom)` with `e = E * main`;
//! 4. the step: `a` = the mean alpha byte of every fourth pixel of every fourth
//!    row of the gate target, over 64, and `E += (Scale / a - E) * Speed`,
//!    capped at `ExposureMax`.
//!
//! What is **not** the disc's, stated rather than hidden:
//!
//! - **The vignette is the original's** (`law::vignette`): the composite is drawn as the
//!   mesh `PostFx_RenderChain` builds, a fan and a ring round clip-space `(0, -0.885)`
//!   whose `pos.w` runs 0 to 1, and `v = 1 - (vignetteTint * w)^2`. The original turns it
//!   off while a photo capture job runs (`FUN_81021ef6`, read at confidence 60); ours does not,
//!   and its photo mode's shot draws through this chain with the vignette on. **The screen tint is left out**: it is 0
//!   in a race (`docs/ghidra/functions/vita-2048-eu-v104/zone-composite-hdfury.md`). A split view draws its own vignette over its own
//!   rectangle (chosen, not measured: the original has no split screen).
//! - **`alphaTex` holds the shockwave rings alone** ([`rings`], [`Chain::set_rings`]): the
//!   original composites that half-resolution target over the scene
//!   (`c = alpha.rgb + (1 - alpha.a) * main`) and draws its turbulence trails into it after the
//!   rings; this renderer draws the trails into the scene, so a ring bends them too and lies over
//!   them. A frame with no ring binds no layer, and `c = main`.
//! - **The first frame starts settled** on its own readback, where the
//!   executable starts from `Exposure_Set`'s 1.15 and walks.
//! - **One step per rendered frame**, on the GPU and with no readback latency.
//!   The original steps once per frame it renders, about 30 a second.
//! - **The scene target is `Rgba16Float`** where the original's is
//!   `U2F10F10F10` (format `0x41000000` in `0x81035b10`); both hold light
//!   above 1.
//! - **A Zone race on one of 2048's own circuits draws `wo_composite_zone_fp`**
//!   ([`law::zone_composite`], [`Chain::set_zone`]), and one on a circuit ported from HD
//!   `wo_composite_zone_hdfury_fp` ([`law::zone_hd_composite`])
//!   (`docs/rendering/2048-zone-composite.md`).

pub mod law;
pub mod rings;

pub use law::{Exposure, Params, RESET_EXPOSURE, Zone, ZoneProgram};
pub use rings::{Ring, Rings};

use crate::Glow;
use anyhow::Result;

use oag_gpu::formats::SCENE_FORMAT;

use crate::pass::{self, Target, draw, draw_mesh};
use crate::seat_lanes::SeatLanes;

/// The quarter-resolution targets' format: the display surface's, which
/// `PostFx_CreateTargets` reads with `sceGxmColorSurfaceGetFormat` - the Vita
/// displays `A8B8G8R8`, so the gate's alpha is byte 3, where the readback
/// looks.
pub const QUARTER_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// Seats a split can hold, and so the most adaptations besides the window's own.
pub const MAX_SEATS: usize = crate::seat_lanes::MAX_SEATS;

/// One view of a split, as the chain runs over it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// The seat, whose exposure this view keeps from frame to frame.
    pub seat: usize,
    /// Whether a stereo frame's right eye draws it, which adapts apart from the left.
    pub right: bool,
    /// The share of the picture's columns and rows the view's pixels have: below 1 on the axis
    /// a packed stereo eye halves, so the glow reaches as far as in the whole picture.
    pub reach: (f32, f32),
    /// The view's rectangle, `x, y, width, height`: where it was drawn in the scene target
    /// and where its picture goes in the frame (the same place).
    pub rect: (u32, u32, u32, u32),
    /// Whether this is the first view of the frame, which clears the whole frame to opaque
    /// black first.
    pub first: bool,
}

/// The uniform block `wo_composite.wesl` reads.
#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniform {
    scene_offset: [f32; 2],
    scene_scale: [f32; 2],
    scene_max: [f32; 2],
    scene_texel: [f32; 2],
    quarter_scale: [f32; 2],
    quarter_max: [f32; 2],
    quarter_texel: [f32; 2],
    quarter_pixels: [u32; 2],
    bloom_factor: f32,
    bloom_gate: f32,
    exposure_scale: f32,
    exposure_max: f32,
    exposure_speed: f32,
    scene_blur: f32,
    reach: [f32; 2],
    zone_edge: [f32; 4],
    luminance: [f32; 4],
    layer_scale: [f32; 2],
    layer_max: [f32; 2],
}

impl Uniform {
    fn new(
        p: Params,
        scene: (u32, u32),
        quarter: (u32, u32),
        placement: Placement,
        scene_blur: f32,
    ) -> Self {
        let (scene_offset, scene_scale, scene_max) =
            super::sub_rectangle_at(placement.source, placement.viewport, scene);
        let drawn = quarter_of(placement.viewport);
        let (quarter_scale, quarter_max) = super::sub_rectangle(drawn, quarter);
        let (layer_scale, layer_max) =
            super::sub_rectangle(rings::half_of(placement.viewport), rings::half_of(scene));
        Self {
            scene_offset,
            scene_scale,
            scene_max,
            scene_texel: [1.0 / scene.0 as f32, 1.0 / scene.1 as f32],
            quarter_scale,
            quarter_max,
            quarter_texel: [1.0 / quarter.0 as f32, 1.0 / quarter.1 as f32],
            quarter_pixels: [drawn.0, drawn.1],
            bloom_factor: p.bloom_factor,
            bloom_gate: p.bloom_gate,
            exposure_scale: p.exposure_scale,
            exposure_max: p.exposure_max,
            exposure_speed: p.exposure_speed,
            scene_blur,
            reach: [placement.reach.0, placement.reach.1],
            zone_edge: [0.0; 4],
            luminance: [law::LUMINANCE[0], law::LUMINANCE[1], law::LUMINANCE[2], 0.0],
            layer_scale,
            layer_max,
        }
    }

    /// The constants with a Zone frame's own in the circuit's place.
    fn with_zone(mut self, zone: Option<Zone>) -> Self {
        if let Some(Zone {
            program,
            luminance: [lr, lg, lb],
            bloom_factor,
            bloom_gate,
        }) = zone
        {
            self.zone_edge = match program {
                ZoneProgram::Native { edge: [r, g, b] } => [r, g, b, 1.0],
                ZoneProgram::HdLineage { uv_scale: [x, y] } => [x, y, 0.0, 2.0],
            };
            self.luminance = [lr, lg, lb, 0.0];
            self.bloom_factor = bloom_factor;
            self.bloom_gate = bloom_gate;
        }
        self
    }
}

impl Uniform {
    /// The scene blur's constants for `viewport`: the downsample's taps one Vita texel out
    /// and the quarter rectangle the Vita's, see [`scene_blur_grid`].
    fn for_scene_blur(
        mut self,
        scene: (u32, u32),
        quarter: (u32, u32),
        placement: Placement,
    ) -> Self {
        let grid = scene_blur_grid(placement.viewport, placement.reach);
        let rows = placement.viewport.1 as f32 / placement.reach.1;
        let texels = rows / law::VITA_FRAME_ROWS as f32;
        let texels = texels.max(1.0);
        let (quarter_scale, quarter_max) = super::sub_rectangle(grid, quarter);
        self.scene_texel = [texels / scene.0 as f32, texels / scene.1 as f32];
        self.quarter_scale = quarter_scale;
        self.quarter_max = quarter_max;
        self.quarter_pixels = [grid.0, grid.1];
        self
    }
}

/// The grid the scene blur's downsample and blurs run on for a `viewport` holding `reach` of
/// the picture's columns and rows: the grid of the whole picture, cut to that share.
fn scene_blur_grid(viewport: (u32, u32), reach: (f32, f32)) -> (u32, u32) {
    let whole = |side: u32, reach: f32| (side as f32 / reach).round() as u32;
    let picture = (whole(viewport.0, reach.0), whole(viewport.1, reach.1));
    let cut = |side: u32, reach: f32| ((side as f32 * reach).round() as u32).max(1);
    let (columns, rows) = picture_blur_grid(picture);
    (cut(columns, reach.0), cut(rows, reach.1))
}

/// The scene blur's grid for a whole picture: the Vita's quarter
/// target relative to the frame (`240 x 136` of `960 x 544`), so the blur is as soft at 1080p
/// and 4K as on the Vita; at or below 544 rows, the quarter the original's own targets are.
/// A resolution normalisation of the read law
/// (`docs/ghidra/functions/vita-2048-eu-v104/scene-blur.md`, "Ours").
fn picture_blur_grid(viewport: (u32, u32)) -> (u32, u32) {
    if viewport.1 <= law::VITA_FRAME_ROWS {
        return quarter_of(viewport);
    }
    let rows = law::VITA_FRAME_ROWS / 4;
    let columns = (u64::from(viewport.0) * u64::from(rows) / u64::from(viewport.1)) as u32;
    (columns.max(1), rows)
}

/// The quarter-resolution size of `size`: `PostFx_CreateTargets` shifts both
/// sides right by two.
fn quarter_of(size: (u32, u32)) -> (u32, u32) {
    ((size.0 >> 2).max(1), (size.1 >> 2).max(1))
}

/// The vignette mesh's vertex count: [`law::VIGNETTE_SECTORS`] sectors of nine.
const VIGNETTE_VERTICES: u32 = 9 * law::VIGNETTE_SECTORS;

/// `State` in the shader.
const STATE_SIZE: u64 = 16;

/// One draw of [`Chain::run_placed`]: the scene's source size, the corner it is read from, the
/// size it lands at and the eye's share of the picture.
type Placed = ((u32, u32), (f32, f32), (u32, u32), (f32, f32));

/// Where a run reads the scene from and how much of it: the corner of the drawn
/// rectangle in the scene target and its size.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Placement {
    source: (u32, u32),
    viewport: (u32, u32),
    /// The share of the picture's columns and rows the rectangle has: below 1 on the axis a
    /// packed stereo eye halves. The glow's taps are scaled by it, so it reaches as far in
    /// the eye as in the whole picture.
    reach: (f32, f32),
}

/// One picture's exposure and the two groups that read and step it.
#[derive(Debug)]
struct Seat {
    /// Held so the bindings stay valid, and copied into the right stereo eye's.
    state: wgpu::Buffer,
    /// The gate's and the composite's read-only binding.
    read: wgpu::BindGroup,
    /// The step's read-write binding.
    step: wgpu::BindGroup,
    /// Whether the first frame has set the exposure.
    primed: std::cell::Cell<bool>,
}

impl Seat {
    fn new(
        device: &wgpu::Device,
        state_rw: &wgpu::BindGroupLayout,
        state_ro: &wgpu::BindGroupLayout,
        exposure: Exposure,
    ) -> Self {
        let start = match exposure {
            Exposure::Adapting => RESET_EXPOSURE,
            Exposure::Held(value) => value,
        };
        let mut words = [0_u8; STATE_SIZE as usize];
        words[..4].copy_from_slice(&start.to_le_bytes());
        let state = oag_gpu::init_buffer::init(
            device,
            "wo composite state",
            // `COPY_DST` for the right eye's copy of the window's state.
            wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_SRC
                | wgpu::BufferUsages::COPY_DST,
            &words,
        );
        let group = |layout: &wgpu::BindGroupLayout| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("wo composite state"),
                layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: state.as_entire_binding(),
                }],
            })
        };
        Self {
            read: group(state_ro),
            step: group(state_rw),
            state,
            primed: std::cell::Cell::new(false),
        }
    }
}

/// The scene-sized half: the float target, the three quarter targets and the
/// groups that read each.
#[derive(Debug)]
struct Sized {
    scene: Target,
    size: (u32, u32),
    quarter: [Target; 3],
    quarter_size: (u32, u32),
    /// Reads the scene: the gate and the composite.
    scene_group: wgpu::BindGroup,
    /// Reads the gate target: the first blur and the step.
    gated_group: wgpu::BindGroup,
    /// Reads the first blur's target: the second blur.
    blurred_group: wgpu::BindGroup,
    /// The composite's bloom: the second blur's target.
    bloom_group: wgpu::BindGroup,
}

/// The finished picture the scene blur reads back, laid out as the scene target is, and the
/// group that reads it. Built the first time a blurred frame is drawn.
#[derive(Debug)]
struct Held {
    target: Target,
    /// The scene blur's own constants ([`Uniform::for_scene_blur`]), apart from the race's
    /// so both are right in one submission.
    uniform: wgpu::Buffer,
    written: std::cell::Cell<Option<(Placement, f32)>>,
    /// Reads the held picture: the downsample and the blend.
    group: wgpu::BindGroup,
    /// Read the first and second quarter targets with the scene blur's constants.
    gated_group: wgpu::BindGroup,
    blurred_group: wgpu::BindGroup,
}

/// The chain. Built once per race for a circuit of a title that runs it.
#[derive(Debug)]
pub struct Chain {
    params: Params,
    gate: wgpu::RenderPipeline,
    blur_first: wgpu::RenderPipeline,
    blur_second: wgpu::RenderPipeline,
    composite: wgpu::RenderPipeline,
    /// The composite of a frame with a layer, its pass, and the rings the next run draws. Built
    /// for a race that can raise one ([`Chain::attach_rings`]).
    layered: std::cell::RefCell<Option<(wgpu::RenderPipeline, rings::Pass)>>,
    next_rings: std::cell::RefCell<Option<Rings>>,
    composite_shader: wgpu::ShaderModule,
    /// The scene blur's downsample (`wo_blur_ds_fp`) and composite (`wo_composite_notonemap_fp`).
    downsample: wgpu::RenderPipeline,
    scene_blur: wgpu::RenderPipeline,
    /// The format the composite writes, which the held picture is kept in.
    composite_format: wgpu::TextureFormat,
    held: std::cell::RefCell<Option<Held>>,
    adapt: wgpu::ComputePipeline,
    prime: wgpu::ComputePipeline,
    layout: wgpu::BindGroupLayout,
    bloom_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    uniform: wgpu::Buffer,
    /// The window's own picture's exposure.
    window: Seat,
    /// The right stereo eye's, while frames are drawn in two eyes ([`Chain::run_eye`]).
    right_eye: std::cell::RefCell<Option<Seat>>,
    /// Each split seat's, built when a split first draws it ([`Chain::run_view`]).
    seats: SeatLanes<Seat>,
    state_rw: wgpu::BindGroupLayout,
    state_ro: wgpu::BindGroupLayout,
    /// Whether the two blurs run ([`Chain::set_glow`]).
    glow: Glow,
    sized: Sized,
    /// What the uniform holds: the placement and the scene blur's amount.
    written: std::cell::Cell<Option<(Placement, f32)>>,
    /// The Zone stage's constants ([`Chain::set_zone`]).
    zone: std::cell::Cell<Option<Zone>>,
}

impl Chain {
    /// Builds the pipelines and targets.
    ///
    /// `surface_format` is the caller's own target, which only the composite
    /// writes; the scene is drawn into [`SCENE_FORMAT`], which is what switches
    /// every scene pipeline to linear output (`mesh_render::is_linear_target`).
    ///
    /// # Errors
    ///
    /// Propagates a shader or pipeline that will not build.
    pub fn new(
        device: &wgpu::Device,
        surface_format: wgpu::TextureFormat,
        size: (u32, u32),
        params: Params,
    ) -> Result<Self> {
        let shader = crate::pass::shader(
            device,
            "wo composite",
            include_str!(concat!(env!("OUT_DIR"), "/wo_composite.wgsl")),
        );
        let both = wgpu::ShaderStages::FRAGMENT | wgpu::ShaderStages::COMPUTE;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("wo composite"),
            entries: &pass::source_entries(both),
        });
        let bloom_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("wo composite bloom"),
            entries: &[pass::texture_entry(
                0,
                wgpu::ShaderStages::FRAGMENT,
                true,
                false,
            )],
        });
        let state_layout = |read_only: bool, visibility: wgpu::ShaderStages| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("wo composite state"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            })
        };
        let state_rw = state_layout(false, wgpu::ShaderStages::COMPUTE);
        let state_ro = state_layout(true, wgpu::ShaderStages::FRAGMENT);
        let sampler = pass::linear_sampler(device, "wo composite");
        let pipeline_layout = |groups: &[Option<&wgpu::BindGroupLayout>]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("wo composite"),
                bind_group_layouts: groups,
                immediate_size: 0,
            })
        };
        let plain = pipeline_layout(&[Some(&layout)]);
        let exposed = pipeline_layout(&[Some(&layout), Some(&state_ro)]);
        let composed = pipeline_layout(&[Some(&layout), Some(&state_ro), Some(&bloom_layout)]);
        let stepped = pipeline_layout(&[Some(&layout), Some(&state_rw)]);
        let render = |label: &str,
                      entry: &str,
                      layout: &wgpu::PipelineLayout,
                      format: wgpu::TextureFormat| {
            pass::fullscreen_pipeline(
                device,
                &shader,
                layout,
                label,
                entry,
                pass::replacing(format),
            )
        };
        let compute = |label: &str, entry: &str| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(label),
                layout: Some(&stepped),
                module: &shader,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: oag_gpu::driver_cache::handle(device).as_ref(),
            })
        };
        let gate = render("wo composite gate", "fs_gate", &exposed, QUARTER_FORMAT);
        let blur_first = render("wo composite blur", "fs_blur_first", &plain, QUARTER_FORMAT);
        let blur_second = render(
            "wo composite blur",
            "fs_blur_second",
            &plain,
            QUARTER_FORMAT,
        );
        // The composite's square root is the encode, written as numbers, so it
        // targets the caller's format without the sRGB suffix - the same as
        // `hd_bloom`'s encode and `omega_tonemap`'s apply.
        let composite_format = surface_format.remove_srgb_suffix();
        let composite = pass::mesh_pipeline(
            device,
            &shader,
            &composed,
            "wo composite",
            "vs_vignette",
            "fs_composite",
            pass::replacing(composite_format),
        );
        let downsample = render(
            "wo scene blur downsample",
            "fs_downsample",
            &plain,
            QUARTER_FORMAT,
        );
        let scene_blur = render(
            "wo scene blur",
            "fs_scene_blur",
            &composed,
            composite_format,
        );
        let adapt = compute("wo composite adapt", "cs_adapt");
        let prime = compute("wo composite prime", "cs_prime");
        let uniform = pass::uniform_buffer::<Uniform>(device, "wo composite uniform");
        let window = Seat::new(device, &state_rw, &state_ro, params.exposure);
        let sized = Self::sized(device, &layout, &bloom_layout, &sampler, &uniform, size);
        Ok(Self {
            params,
            gate,
            blur_first,
            blur_second,
            composite,
            layered: std::cell::RefCell::new(None),
            next_rings: std::cell::RefCell::new(None),
            composite_shader: shader,
            downsample,
            scene_blur,
            composite_format,
            held: std::cell::RefCell::new(None),
            adapt,
            prime,
            layout,
            bloom_layout,
            sampler,
            uniform,
            window,
            right_eye: Default::default(),
            seats: SeatLanes::default(),
            state_rw,
            state_ro,
            glow: Glow::Drawn,
            sized,
            written: std::cell::Cell::new(None),
            zone: std::cell::Cell::new(None),
        })
    }

    fn sized(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        bloom_layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        uniform: &wgpu::Buffer,
        size: (u32, u32),
    ) -> Sized {
        let size = (size.0.max(1), size.1.max(1));
        let quarter_size = quarter_of(size);
        let scene = Target::new(device, "wo scene", SCENE_FORMAT, size);
        let quarter = ["wo gate", "wo blur", "wo bloom"]
            .map(|label| Target::new(device, label, QUARTER_FORMAT, quarter_size));
        let group = |label: &str, source: &wgpu::TextureView| {
            pass::source_group(device, label, layout, source, sampler, uniform)
        };
        let bloom_group = pass::group(
            device,
            "wo composite bloom",
            bloom_layout,
            &[wgpu::BindingResource::TextureView(&quarter[2].view)],
        );
        Sized {
            scene_group: group("wo composite scene", &scene.view),
            gated_group: group("wo composite gated", &quarter[0].view),
            blurred_group: group("wo composite blurred", &quarter[1].view),
            bloom_group,
            scene,
            size,
            quarter,
            quarter_size,
        }
    }

    /// The circuit's keys, as the chain was built with them.
    #[must_use]
    pub fn params(&self) -> Params {
        self.params
    }

    /// The float scene target the race pass draws into.
    #[must_use]
    pub fn scene_view(&self) -> &wgpu::TextureView {
        &self.sized.scene.view
    }

    /// The scene target's texture, for a test that writes pixels into it.
    #[cfg(test)]
    fn scene_texture(&self) -> &wgpu::Texture {
        &self.sized.scene.texture
    }

    /// The window's exposure state buffer, for a test that reads it back.
    #[cfg(test)]
    fn window_state(&self) -> &wgpu::Buffer {
        &self.window.state
    }

    /// Rebuilds the targets for a new viewport size. The exposure carries over:
    /// the luminance it tracks is the picture's, not the target's.
    pub fn resize(&mut self, device: &wgpu::Device, size: (u32, u32)) {
        self.sized = Self::sized(
            device,
            &self.layout,
            &self.bloom_layout,
            &self.sampler,
            &self.uniform,
            size,
        );
        self.held.replace(None);
        self.written.set(None);
    }

    /// Composites the next runs as a Zone race on one of 2048's own circuits does, or as a race
    /// does on `None`.
    pub fn set_zone(&self, zone: Option<Zone>) {
        if self.zone.replace(zone) != zone {
            self.written.set(None);
        }
    }

    /// Builds the rings' pass for a race that can raise one, or drops it: a chain without it draws
    /// no ring. `multisampled` is whether the scene's depth is.
    pub fn attach_rings(&self, device: &wgpu::Device, raised: bool, multisampled: bool) {
        *self.layered.borrow_mut() = raised.then(|| {
            let pipeline = pass::mesh_pipeline(
                device,
                &self.composite_shader,
                &device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("wo composite layered"),
                    bind_group_layouts: &[
                        Some(&self.layout),
                        Some(&self.state_ro),
                        Some(&self.bloom_layout),
                        Some(&self.bloom_layout),
                    ],
                    immediate_size: 0,
                }),
                "wo composite layered",
                "vs_vignette",
                "fs_composite_layered",
                pass::replacing(self.composite_format),
            );
            (pipeline, rings::Pass::new(device, multisampled))
        });
    }

    /// The rings the next run draws over its view, and no run after it.
    pub fn set_rings(&self, rings: Option<Rings>) {
        *self.next_rings.borrow_mut() = rings.filter(|rings| !rings.rings.is_empty());
    }

    /// Draws the glow as `glow` from the next run on. This chain has no reduced form, so
    /// [`Glow::Reduced`] draws as [`Glow::Drawn`]. `Suppressed` skips the two blurs and leaves
    /// the composite's bloom a target nothing has written; the gate still runs, because the
    /// exposure reads it.
    pub fn set_glow(&mut self, device: &wgpu::Device, glow: Glow) {
        let glow = match glow {
            Glow::Suppressed => Glow::Suppressed,
            Glow::Drawn | Glow::Reduced => Glow::Drawn,
        };
        if self.glow != glow {
            self.glow = glow;
            // Fresh targets, so the composite never reads a glow an earlier frame left.
            self.resize(device, self.sized.size);
        }
    }

    /// Gates, blurs and composites the frame into `view` at `origin`, over
    /// `viewport` - the rectangle the race pass drew - and steps the exposure.
    pub fn run(
        &self,
        device: &wgpu::Device,
        queue: &dyn oag_gpu::writes::Writes,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        origin: (f32, f32),
        viewport: (u32, u32),
    ) {
        self.forget_right_eye();
        self.run_placed(
            (device, queue),
            encoder,
            view,
            &self.window,
            ((0, 0), origin, viewport, (1.0, 1.0)),
            0.0,
        );
    }

    /// [`Chain::run`], then the scene blur over the finished picture at `amount` (`a`, from 0
    /// to 1; at 0 this is [`Chain::run`]): what 2048 draws while a pause screen's
    /// `<SceneBlur>` is on (`PostFx_RunFrame`, `0x81036800`, with `PostFx_SceneBlur`,
    /// `0x8103b632`). The race's composite goes into a held picture instead of `view`; that is
    /// downsampled into the first quarter target (`wo_blur_ds_fp`), blurred twice as the glow
    /// is, and blended back over it into `view` (`wo_composite_notonemap_fp`), see
    /// [`law::scene_blur`] (`docs/ghidra/functions/vita-2048-eu-v104/scene-blur.md`).
    pub fn run_blurred(
        &self,
        device: &wgpu::Device,
        queue: &dyn oag_gpu::writes::Writes,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        (origin, viewport): ((f32, f32), (u32, u32)),
        amount: f32,
    ) {
        if amount <= 0.0 {
            self.run(device, queue, encoder, view, origin, viewport);
            return;
        }
        self.forget_right_eye();
        self.run_blurred_seated(
            (device, queue),
            encoder,
            view,
            &self.window,
            (origin, viewport, (1.0, 1.0)),
            amount,
        );
    }

    /// [`Chain::run_blurred`] at an amount above 0, exposed by `seat`.
    fn run_blurred_seated(
        &self,
        (device, queue): (&wgpu::Device, &dyn oag_gpu::writes::Writes),
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        seat: &Seat,
        (origin, viewport, reach): ((f32, f32), (u32, u32), (f32, f32)),
        amount: f32,
    ) {
        let mut held = self.held.borrow_mut();
        let held = held.get_or_insert_with(|| {
            let target = Target::new(
                device,
                "wo scene blur held",
                self.composite_format,
                self.sized.size,
            );
            let uniform = pass::uniform_buffer::<Uniform>(device, "wo scene blur uniform");
            let group = |label: &str, source: &wgpu::TextureView| {
                pass::source_group(device, label, &self.layout, source, &self.sampler, &uniform)
            };
            Held {
                group: group("wo scene blur held", &target.view),
                gated_group: group("wo scene blur gated", &self.sized.quarter[0].view),
                blurred_group: group("wo scene blur blurred", &self.sized.quarter[1].view),
                target,
                uniform,
                written: std::cell::Cell::new(None),
            }
        });
        // The held picture is laid out as the scene target is, from its corner.
        let placement = self.run_placed(
            (device, queue),
            encoder,
            &held.target.view,
            seat,
            ((0, 0), (0.0, 0.0), viewport, reach),
            amount,
        );
        if held.written.get() != Some((placement, amount)) {
            let scene = self.sized.size;
            let quarter = self.sized.quarter_size;
            let constants = Uniform::new(self.params, scene, quarter, placement, amount)
                .for_scene_blur(scene, quarter, placement);
            queue.write_buffer(&held.uniform, 0, bytemuck::bytes_of(&constants));
            held.written.set(Some((placement, amount)));
        }
        let grid = scene_blur_grid(placement.viewport, placement.reach);
        draw(
            encoder,
            "wo scene blur downsample",
            &self.downsample,
            &[&held.group],
            &self.sized.quarter[0].view,
            (0.0, 0.0),
            grid,
        );
        self.blurs(encoder, grid, [&held.gated_group, &held.blurred_group]);
        draw(
            encoder,
            "wo scene blur",
            &self.scene_blur,
            &[&held.group, &seat.read, &self.sized.bloom_group],
            view,
            origin,
            placement.viewport,
        );
    }

    /// The two diagonal blurs over `quarter`, the first quarter target into the third through the
    /// second, reading them through `gated` and `blurred`.
    fn blurs(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        quarter: (u32, u32),
        [gated, blurred]: [&wgpu::BindGroup; 2],
    ) {
        draw(
            encoder,
            "wo composite blur",
            &self.blur_first,
            &[gated],
            &self.sized.quarter[1].view,
            (0.0, 0.0),
            quarter,
        );
        draw(
            encoder,
            "wo composite blur",
            &self.blur_second,
            &[blurred],
            &self.sized.quarter[2].view,
            (0.0, 0.0),
            quarter,
        );
    }

    /// [`Chain::run`] for a rectangle that starts at `placement.0` of the scene target and
    /// lands at `placement.1` of `view` over `placement.2`, exposed by `seat`, with the uniform carrying the scene
    /// blur's `amount`. Returns the placement it drew.
    fn run_placed(
        &self,
        (device, queue): (&wgpu::Device, &dyn oag_gpu::writes::Writes),
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        seat: &Seat,
        (source, origin, viewport, reach): Placed,
        scene_blur: f32,
    ) -> Placement {
        let scene = self.sized.size;
        let placement = Placement {
            source,
            viewport: (viewport.0.clamp(1, scene.0), viewport.1.clamp(1, scene.1)),
            reach,
        };
        if self.written.get() != Some((placement, scene_blur)) {
            queue.write_buffer(
                &self.uniform,
                0,
                bytemuck::bytes_of(
                    &Uniform::new(
                        self.params,
                        scene,
                        self.sized.quarter_size,
                        placement,
                        scene_blur,
                    )
                    .with_zone(self.zone.get()),
                ),
            );
            self.written.set(Some((placement, scene_blur)));
        }
        let quarter = quarter_of(placement.viewport);
        let adapting = self.params.exposure == Exposure::Adapting;
        let gate = |encoder: &mut wgpu::CommandEncoder| {
            draw(
                encoder,
                "wo composite gate",
                &self.gate,
                &[&self.sized.scene_group, &seat.read],
                &self.sized.quarter[0].view,
                (0.0, 0.0),
                quarter,
            );
        };
        if adapting && !seat.primed.get() {
            // The gate's alpha does not depend on `E`, so the first frame's
            // readback is the same before and after the exposure is set.
            gate(encoder);
            self.step(encoder, &self.prime, seat);
            seat.primed.set(true);
        }
        gate(encoder);
        if self.glow == Glow::Drawn {
            self.blurs(
                encoder,
                quarter,
                [&self.sized.gated_group, &self.sized.blurred_group],
            );
        }
        let mut layered = self.layered.borrow_mut();
        let layer = match (layered.as_mut(), self.next_rings.take()) {
            (Some((pipeline, pass)), Some(rings)) => {
                let sources = (&self.sized.scene.view, &self.bloom_layout, &self.sampler);
                let layer = pass.draw(device, queue, encoder, sources, placement, &rings);
                Some((&*pipeline, layer))
            }
            _ => None,
        };
        let mut groups = vec![&self.sized.scene_group, &seat.read, &self.sized.bloom_group];
        groups.extend(layer.map(|(_, read)| read));
        draw_mesh(
            encoder,
            "wo composite",
            layer.map_or(&self.composite, |(pipeline, _)| pipeline),
            &groups,
            view,
            origin,
            placement.viewport,
            VIGNETTE_VERTICES,
        );
        if adapting {
            self.step(encoder, &self.adapt, seat);
        }
        placement
    }

    /// One dispatch of the readback and a step over the gate target.
    fn step(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        pipeline: &wgpu::ComputePipeline,
        seat: &Seat,
    ) {
        let stamp = oag_gpu::timing::stamp("wo composite");
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("wo composite step"),
            timestamp_writes: stamp.as_ref().map(oag_gpu::timing::Stamp::compute_writes),
        });
        oag_gpu::perfprobe::marks::mark_compute(&mut pass, "wo composite step");
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.sized.gated_group, &[]);
        pass.set_bind_group(1, &seat.step, &[]);
        pass.dispatch_workgroups(1, 1, 1);
        oag_gpu::perfprobe::marks::close_compute(&mut pass);
    }

    /// Runs the chain over one view of a split: the view's own exposure (the seat's), the
    /// composite over the view's rectangle and nothing outside it. **Call it once per view
    /// with its own encoder, its writes landing ahead of it**: the constants are written
    /// with the queue, which lands before the submission that follows. **The per-seat
    /// exposure is this project's, chosen, not measured**: the original has no split screen.
    pub fn run_view(
        &self,
        device: &wgpu::Device,
        queue: &dyn oag_gpu::writes::Writes,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        run: View,
    ) {
        let lane = self.seats.get_or_build(run.seat, run.right, || {
            Seat::new(device, &self.state_rw, &self.state_ro, self.params.exposure)
        });
        let (x, y, w, h) = run.rect;
        if run.first {
            // A pass that clears and draws nothing: the composite loads.
            pass::clear(encoder, "wo composite clear", view);
        }
        self.run_placed(
            (device, queue),
            encoder,
            view,
            &lane,
            ((x, y), (x as f32, y as f32), (w, h), run.reach),
            0.0,
        );
    }

    /// How many seats hold an exposure of their own right now.
    #[must_use]
    pub fn seat_lanes(&self) -> usize {
        self.seats.built()
    }

    /// Forgets every seat's exposure, for the first whole-picture frame after a split.
    pub fn retire_seats(&self) {
        self.seats.clear();
    }

    /// Forgets every exposure, the window's included: the next frame sets its own, as a chain's
    /// first frame does. For a scene that starts another race over.
    pub fn settle_again(&self) {
        self.window.primed.set(false);
        self.forget_right_eye();
        self.retire_seats();
    }

    /// Forgets one seat's exposure, for a seat that was not drawn as a split view last frame.
    pub fn retire_seat(&self, seat: usize) {
        self.seats.retire(seat);
    }

    /// How many seat lanes have been built so far, a lane forgotten and built again counting
    /// twice (`hd_bloom::Chain::seat_lane_builds`).
    #[must_use]
    pub fn seat_lane_builds(&self) -> u64 {
        self.seats.builds()
    }
}

#[cfg(test)]
mod reach_tests;
mod stereo;
#[cfg(test)]
mod stereo_tests;
#[cfg(test)]
mod tests;
