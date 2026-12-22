//! Running the ported passes over a hand-built depth buffer and reading an
//! intermediate back, which is the only instrument this port has until
//! [`super::Pass::Accumulate`] lands and there is an actual output to look at.
//!
//! Its own file rather than more of `tests.rs`, under the 1,000-line rule in
//! `scripts/check-file-size.py` and because the harness below is a fixture the
//! next pass's tests will reuse rather than a test in itself.

use super::*;

/// Runs each named `fn(Formats)` test on the baseline formats, on upstream's own, and on
/// upstream's with half arithmetic, as `baseline::<name>`, `narrow::<name>` and `half::<name>`.
/// The latter two skip themselves on a device that cannot do what they ask.
macro_rules! on_both_formats {
    ($($name:ident),* $(,)?) => {
        mod baseline {
            $(#[test] fn $name() { super::$name(crate::fsr3::Formats::BASELINE) })*
        }
        mod narrow {
            $(#[test] fn $name() { super::$name(crate::fsr3::Formats::NARROW) })*
        }
        mod half {
            $(#[test] fn $name() { super::$name(crate::fsr3::Formats::NARROW.with_half()) })*
        }
    };
}
pub(super) use on_both_formats;

/// A depth buffer, and everything the passes need alongside it.
///
/// The device and queue are kept because a readback needs them after the
/// dispatch has already happened - the pass ran in [`Scene::run`], and every
/// `read_r32` after it is a second submission against the same device.
pub(super) struct Scene {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pub fsr3: Fsr3,
}

/// The camera the readbacks project through - the race's own near and far, so
/// that `get_view_space_depth` is exercised over the range it really sees.
pub(super) const CAMERA: Camera = Camera {
    near: 0.1,
    far: 1000.0,
    fov_y: std::f32::consts::FRAC_PI_4,
};

/// One frame of the fixture: a depth buffer and a colour buffer, both
/// row-major at the render extent.
///
/// The scene is otherwise still - the velocity attachment is left at zero -
/// so a two-frame run differs only in what these hold, which is what makes a
/// temporal pass's output attributable to one thing.
#[derive(Debug, Clone, Copy)]
pub(super) struct Input<'a> {
    pub depth: &'a [f32],
    /// Linear RGB per texel, three floats each.
    pub colour: &'a [[f32; 3]],
}

impl Scene {
    /// Runs every ported pass once per frame in `frames`, in order, on one
    /// device. `None` when there is no adapter.
    ///
    /// **More than one frame, because half of what this port does is temporal.**
    /// The first frame has no history, so a pass that compares against the
    /// previous frame reads whatever the ping-pong's unwritten half holds and
    /// nothing about its output is attributable. Two frames of a *still* scene
    /// is the sharpest fixture available: whatever the shading-change pyramid
    /// says then, it should say nothing changed.
    ///
    /// **The depth texture is a real `Depth32Float`,** not a colour format
    /// standing in for one: binding a depth view as an unfilterable float is
    /// exactly the arrangement that would fail, and a colour texture would not
    /// exercise it. It is filled by rendering rather than by `write_texture`,
    /// because WebGPU does not allow a buffer-to-texture copy into a depth
    /// format - the fill is a fullscreen pass writing `@builtin(frag_depth)`
    /// from a storage buffer, which is the same picture by a longer road.
    ///
    /// The colour texture is `Rgba32Float` where the game's scene target is an
    /// sRGB one. The binding is identical - every pass here `textureLoad`s it -
    /// and it means the fixture can write exact `f32`s rather than encode
    /// halves, so an expected value is a number rather than a rounding.
    pub(super) fn run(formats: Formats, render: (u32, u32), frames: &[Input<'_>]) -> Option<Self> {
        Self::run_with(formats, render, frames, false)
    }

    /// [`Scene::run`], with the real Halton offsets fed through
    /// `Dispatch::jitter` when `jittered`.
    ///
    /// **Only the resolve can use this.** Every other pass's fixture wants a
    /// scene that is genuinely still, and a moving sub-pixel offset makes
    /// consecutive frames differ for a reason that has nothing to do with what
    /// is being tested. `accumulate` is the opposite case: without jitter there
    /// is one sample per pixel per frame and there is nothing to reconstruct
    /// *from*, so a still fixture would report a temporal upscaler and a blit
    /// as identical.
    pub(super) fn run_with(
        formats: Formats,
        render: (u32, u32),
        frames: &[Input<'_>],
        jittered: bool,
    ) -> Option<Self> {
        Self::run_resetting(formats, render, frames, jittered, |index| index == 0)
    }

    /// [`Scene::run_with`], with `reset` deciding which frames throw the
    /// history away rather than only the first.
    ///
    /// **One `Fsr3` and one set of targets across every frame**, which is the
    /// point: a reset into targets that still hold a previous sequence is the
    /// race-restart case, and a fresh allocation - zero-initialised by wgpu -
    /// cannot show what a reset fails to wipe.
    pub(super) fn run_resetting(
        formats: Formats,
        render: (u32, u32),
        frames: &[Input<'_>],
        jittered: bool,
        reset: impl Fn(usize) -> bool,
    ) -> Option<Self> {
        Self::run_moving(formats, render, frames, jittered, [0.0, 0.0], reset)
    }

    /// [`Scene::run_resetting`] with every texel of the velocity attachment set to `velocity`
    /// (this renderer's own units: a UV delta). Zero leaves it as allocated; a sub-pixel value
    /// is what makes the history's bicubic reproject between texels rather than onto one.
    pub(super) fn run_moving(
        formats: Formats,
        render: (u32, u32),
        frames: &[Input<'_>],
        jittered: bool,
        velocity: [f32; 2],
        reset: impl Fn(usize) -> bool,
    ) -> Option<Self> {
        let sizes = (render, (render.0 * 2, render.1 * 2));
        Self::run_sized(formats, sizes, frames, jittered, velocity, reset)
    }

    /// [`Scene::run_moving`] at a presentation extent of the caller's, `(render, upscale)`: a
    /// render extent above the presentation one is a render scale above 100.
    pub(super) fn run_sized(
        formats: Formats,
        (render, upscale): ((u32, u32), (u32, u32)),
        frames: &[Input<'_>],
        jittered: bool,
        velocity: [f32; 2],
        reset: impl Fn(usize) -> bool,
    ) -> Option<Self> {
        let texels = (render.0 * render.1) as usize;

        let instance = wgpu::Instance::default();
        let adapter = oag_gpu::test_adapter::request(&instance)?;
        // What the game's own device asks for, so the narrow set has somewhere to run.
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_features: adapter.features()
                & (wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES
                    | wgpu::Features::SHADER_F16),
            ..Default::default()
        }))
        .ok()?;
        // A narrow run on a device that cannot store the narrow formats is not a run.
        let probed = Formats::probe(&device);
        if (formats.is_narrow() && !probed.is_narrow()) || (formats.is_half() && !probed.is_half())
        {
            eprintln!("this device cannot run {}; skipping", formats.name());
            return None;
        }

        let make = |label, format, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: render.0,
                    height: render.1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let depth_texture = make(
            "fsr3 test depth",
            wgpu::TextureFormat::Depth32Float,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
        );
        let depth_view = depth_texture.create_view(&Default::default());
        let colour_texture = make(
            "fsr3 test colour",
            wgpu::TextureFormat::Rgba32Float,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        let colour = colour_texture.create_view(&Default::default());
        let velocity_view = make(
            "fsr3 test velocity",
            oag_gpu::formats::VELOCITY_FORMAT,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
        )
        .create_view(&Default::default());
        if velocity != [0.0, 0.0] {
            let mut encoder = device.create_command_encoder(&Default::default());
            drop(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("fsr3 test velocity fill"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &velocity_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: f64::from(velocity[0]),
                            g: f64::from(velocity[1]),
                            b: 0.0,
                            a: 0.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            }));
            queue.submit([encoder.finish()]);
        }
        let velocity = velocity_view;

        let mut fsr3 =
            Fsr3::with_formats(&device, formats).expect("the FSR 3.1 shaders must compile");

        for (index, input) in frames.iter().enumerate() {
            assert_eq!(input.depth.len(), texels);
            assert_eq!(input.colour.len(), texels);

            fill_depth(&device, &queue, &depth_view, render, input.depth);
            let rgba: Vec<f32> = input
                .colour
                .iter()
                .flat_map(|[r, g, b]| [*r, *g, *b, 1.0])
                .collect();
            queue.write_texture(
                colour_texture.as_image_copy(),
                bytemuck::cast_slice(&rgba),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(render.0 * 16),
                    rows_per_image: Some(render.1),
                },
                colour_texture.size(),
            );

            let mut encoder = device.create_command_encoder(&Default::default());
            fsr3.render(
                &device,
                &queue,
                &mut encoder,
                Frame {
                    colour: &colour,
                    depth: &depth_view,
                    velocity: &velocity,
                    dispatch: Dispatch {
                        render,
                        input_offset: (0, 0),
                        max_render: render,
                        upscale,
                        // Zero unless asked for, so that nothing in a fixture
                        // depends on which phase of the sequence it happened to
                        // land on - and so that a still scene really is still,
                        // where a moving offset would make consecutive frames
                        // differ.
                        jitter: if jittered {
                            crate::jitter::offset_pixels(
                                index as u32,
                                crate::jitter::phases(render.0, upscale.0),
                            )
                        } else {
                            (0.0, 0.0)
                        },
                        phase_count: crate::jitter::phases(render.0, upscale.0),
                        camera: CAMERA,
                        delta_time: 1.0 / 60.0,
                        reset: reset(index),
                        sample_count: 1,
                        sharpness: crate::fsr1::Sharpness::DEFAULT,
                    },
                },
                None,
            );
            queue.submit([encoder.finish()]);
            device
                .poll(wgpu::PollType::wait_indefinitely())
                .expect("draining the queue");
        }

        Some(Self {
            device,
            queue,
            fsr3,
        })
    }

    /// A mip level of `texture`, copied back and unpadded to `bytes` per
    /// texel, row-major.
    ///
    /// The one place the row-alignment dance lives, because getting it wrong
    /// reads a texel from the padding and produces a plausible wrong number
    /// rather than an error.
    fn read_bytes(&self, texture: &wgpu::Texture, mip: u32, bytes: usize) -> Vec<u8> {
        let size = texture
            .size()
            .mip_level_size(mip, wgpu::TextureDimension::D2);
        let unpadded = size.width as usize * bytes;
        let padded =
            oag_gpu::texture::padded_bytes_per_row(&self.device, unpadded as u32, bytes as u32)
                as usize;
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("fsr3 readback"),
            size: (padded * size.height as usize) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: mip,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded as u32),
                    rows_per_image: Some(size.height),
                },
            },
            size,
        );
        self.queue.submit([encoder.finish()]);
        readback.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("draining the queue");
        let mapped = readback.slice(..).get_mapped_range().expect("mapping");
        let mut out = Vec::with_capacity(size.height as usize * unpadded);
        for y in 0..size.height as usize {
            out.extend_from_slice(&mapped[y * padded..y * padded + unpadded]);
        }
        drop(mapped);
        readback.unmap();
        out
    }

    /// A scalar intermediate's first channel, read back as `f32`s row-major: `R32Float` or `R16Float`.
    pub(super) fn read_r32(&self, texture: &wgpu::Texture) -> Vec<f32> {
        match texture.format() {
            wgpu::TextureFormat::R32Float => self
                .read_bytes(texture, 0, 4)
                .as_chunks::<4>()
                .0
                .iter()
                .map(|bytes| f32::from_le_bytes(*bytes))
                .collect(),
            _ => self
                .read_halves(texture, 0)
                .into_iter()
                .map(|texel| texel[0])
                .collect(),
        }
    }

    /// All four channels of an `Rgba8Unorm` intermediate - which for
    /// `dilated_reactive_masks` is four independent answers, not a colour.
    pub(super) fn read_rgba_unorm(&self, texture: &wgpu::Texture) -> Vec<[f32; 4]> {
        self.read_bytes(texture, 0, 4)
            .as_chunks::<4>()
            .0
            .iter()
            .map(|texel| texel.map(|byte| f32::from(byte) / 255.0))
            .collect()
    }

    /// One unorm intermediate's red channel, back as `0..1` floats: `R8Unorm` or `Rgba8Unorm`.
    ///
    /// The three targets that live in this format - `accumulation`,
    /// `shading_change`, `new_locks` - are the ones upstream holds at
    /// `R8_UNORM`, so a readback here is quantised to the same 256 levels
    /// upstream's is, and an expectation has to be given a tolerance
    /// accordingly.
    pub(super) fn read_unorm(&self, texture: &wgpu::Texture) -> Vec<f32> {
        let stride = if texture.format() == wgpu::TextureFormat::R8Unorm {
            1
        } else {
            4
        };
        self.read_bytes(texture, 0, stride)
            .into_iter()
            .step_by(stride)
            .map(|byte| f32::from(byte) / 255.0)
            .collect()
    }

    /// Every channel of a half-float intermediate (`R16Float`, `Rg16Float` or `Rgba16Float`) at
    /// `mip`, row-major, with the channels the format lacks as zero. For `luma_history` the four
    /// channels are four *frames*, N-1 through N-4, not a colour.
    fn read_halves(&self, texture: &wgpu::Texture, mip: u32) -> Vec<[f32; 4]> {
        let channels = match texture.format() {
            wgpu::TextureFormat::R16Float => 1,
            wgpu::TextureFormat::Rg16Float => 2,
            wgpu::TextureFormat::Rgba16Float => 4,
            other => panic!("not a half-float intermediate: {other:?}"),
        };
        self.read_bytes(texture, mip, channels * 2)
            .chunks(channels * 2)
            .map(|texel| {
                std::array::from_fn(|channel| {
                    if channel < channels {
                        let at = channel * 2;
                        f16_to_f32(u16::from_le_bytes(texel[at..at + 2].try_into().unwrap()))
                    } else {
                        0.0
                    }
                })
            })
            .collect()
    }

    /// [`Self::read_halves`] at mip 0.
    pub(super) fn read_rgba16(&self, texture: &wgpu::Texture) -> Vec<[f32; 4]> {
        self.read_halves(texture, 0)
    }

    /// A half-float intermediate's first two channels at `mip` as pairs, row-major - what the
    /// pyramid holds.
    pub(super) fn read_rg16(&self, texture: &wgpu::Texture, mip: u32) -> Vec<(f32, f32)> {
        self.read_halves(texture, mip)
            .into_iter()
            .map(|texel| (texel[0], texel[1]))
            .collect()
    }

    /// `GetViewSpaceDepthInMeters` on the CPU, from the same two constants the
    /// shader reads - so the check is against the transform this frame was
    /// dispatched with rather than against a second derivation of it.
    pub(super) fn view_space_metres(&self, device_depth: f32) -> f32 {
        let c = self.fsr3.constants().expect("a dispatched frame");
        let metres = c.device_to_view_depth[1] / (device_depth - c.device_to_view_depth[0]);
        metres.min(65504.0)
    }
}

/// An IEEE binary16 back to an `f32`.
///
/// Written out rather than pulled in as a dependency: `half` is already in the
/// lock file under wgpu, but adding it to this crate's manifest for eleven
/// lines of test-only decoding is a dependency the build would carry forever.
///
/// Every case is handled because the pyramid legitimately holds all of them - a
/// zero where nothing changed, a subnormal where the change is tiny, and an
/// infinity if a later pass ever writes one.
fn f16_to_f32(bits: u16) -> f32 {
    let sign = u32::from(bits & 0x8000) << 16;
    let exponent = u32::from((bits >> 10) & 0x1f);
    let mantissa = u32::from(bits & 0x3ff);
    match exponent {
        0 if mantissa == 0 => f32::from_bits(sign),
        // Subnormal: renormalise by shifting the mantissa up until its leading
        // one falls out, decrementing the exponent as it goes.
        0 => {
            let shift = mantissa.leading_zeros() - 21;
            let exponent = 127 - 15 - shift;
            let mantissa = (mantissa << (shift + 1)) & 0x3ff;
            f32::from_bits(sign | (exponent << 23) | (mantissa << 13))
        }
        0x1f => f32::from_bits(sign | 0x7f80_0000 | (mantissa << 13)),
        _ => f32::from_bits(sign | ((exponent + 127 - 15) << 23) | (mantissa << 13)),
    }
}

/// Fills a depth attachment from a storage buffer of per-texel values.
///
/// A fullscreen triangle writing `@builtin(frag_depth)`, because WebGPU has no
/// buffer-to-texture copy into a depth format. `DepthCompare::Always` and a
/// write mask, so the value written is exactly the one in the buffer.
fn fill_depth(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    view: &wgpu::TextureView,
    size: (u32, u32),
    depth: &[f32],
) {
    let module = crate::pass::shader(
        device,
        "fsr3 test depth fill",
        include_str!(concat!(env!("OUT_DIR"), "/fill_depth.wgsl")),
    );
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("fsr3 test depth fill"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
        ],
    });
    let values = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("fsr3 test depth values"),
        size: (depth.len() * 4) as u64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&values, 0, bytemuck::cast_slice(depth));
    let extent = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("fsr3 test depth extent"),
        size: 16,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&extent, 0, bytemuck::cast_slice(&[size.0, size.1, 0, 0]));
    let group = crate::pass::group(
        device,
        "fsr3 test depth fill",
        &layout,
        &[values.as_entire_binding(), extent.as_entire_binding()],
    );
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("fsr3 test depth fill"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("fsr3 test depth fill"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs_main"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs_main"),
            targets: &[],
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        multiview_mask: None,
        cache: oag_gpu::driver_cache::handle(device).as_ref(),
    });

    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("fsr3 test depth fill"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, Some(&group), &[]);
        pass.draw(0..3, 0..1);
    }
    queue.submit([encoder.finish()]);
}
