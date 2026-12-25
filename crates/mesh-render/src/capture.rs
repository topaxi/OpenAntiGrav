//! Headless capture: renders a [`Model`] offscreen and reads the frame back,
//! for the asset viewer's `--screenshot` and for tests that need a picture
//! without a window.
//!
//! Split out of `mesh_render` on 2026-08-17 so a ground-truth test could add
//! a pixel-returning entry point without pushing that module past its
//! frozen file-size ceiling - see `scripts/check-file-size.py`.

use anyhow::{Context, Result};
use oag_mesh::tex_anims::TexAnims;
use std::path::Path;

use oag_core::math::Mat4;

use crate::mesh_render::{
    Anisotropy, BuildOptions, Built, DEPTH_FORMAT, Light, NodeAnims, Scene, UNIFORMS_SIZE, build,
    write_uniforms, write_uniforms_raw,
};
use oag_mesh::mesh::Model;
use oag_mesh::orbit::Orbit;

/// Makes every pixel opaque, in place, before a frame is encoded as a PNG.
///
/// **The alpha channel of a rendered frame is not coverage; it is the bloom
/// mask.** `mesh_render::GlowMask::Protected` binds `ColorWrites::COLOR`, so
/// such geometry leaves the channel at the pass's clear - zero - while a
/// `Stamped` model (every `.vex` model of a Pulse PSP race) writes its batch's
/// stamp, `4` under an ordinary surface, and a `Written` one its own alpha.
/// `post::bloom`'s `fs_bright` reads exactly that (`texel.rgb * texel.a`). The
/// window never presents the channel, so nothing on screen depends on it.
///
/// A PNG does present it. Encoding a race frame straight from the readback
/// buffer therefore writes a **fully transparent image**: correct bytes, and
/// every viewer shows nothing. This is the one line that turns a frame into a
/// picture of a frame.
///
/// Takes `[r, g, b, a]` rows as `capture_pixels_from` returns them; a length
/// that is not a multiple of four leaves its tail alone rather than panicking,
/// because a truncated readback is already a reported error elsewhere.
pub fn make_opaque(pixels: &mut [u8]) {
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel[3] = 0xff;
    }
}

/// The environment variable that asks [`dump_glow_mask_if_asked`] for a PNG
/// of a frame's glow mask, and names the path.
pub const DUMP_GLOW_MASK_VAR: &str = "OAG_DUMP_GLOW_MASK";

/// Writes the frame's alpha channel - the bloom's glow mask - as a greyscale
/// PNG when [`DUMP_GLOW_MASK_VAR`] names a path, before [`make_opaque`]
/// erases it. The comparison `docs/rendering/glow-mask.md` makes against the
/// original's EDRAM needs exactly this channel.
///
/// # Errors
///
/// A path that cannot be written.
pub fn dump_glow_mask_if_asked(width: u32, height: u32, pixels: &[u8]) -> anyhow::Result<()> {
    let Some(path) = std::env::var_os(DUMP_GLOW_MASK_VAR) else {
        return Ok(());
    };
    let grey: Vec<u8> = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| [p[3], p[3], p[3], 0xff])
        .collect();
    std::fs::write(&path, oag_texture::png::encode_rgba(width, height, &grey))?;
    println!(
        "wrote the glow mask to {}",
        std::path::Path::new(&path).display()
    );
    Ok(())
}

/// Renders one frame of `model` to a PNG from a given orbit angle.
///
/// `pitch` near zero looks along the ground; near `PI / 2` looks straight down,
/// which is what a track wants and a model does not.
///
/// `seconds` is where on their authored loops the model's texture-transform
/// tracks are sampled - `0.0` for the first frame of every one of them. It is
/// a parameter rather than a fixed zero because this is the **only** headless
/// way to see an animated surface move: two captures at two times, differenced.
#[allow(clippy::too_many_arguments)]
pub fn capture_from(
    model: &Model,
    path: &Path,
    width: u32,
    height: u32,
    yaw: f32,
    pitch: f32,
    anisotropy: Anisotropy,
    seconds: f32,
) -> Result<()> {
    let pixels = capture_pixels_from(model, width, height, yaw, pitch, anisotropy, seconds)?;
    std::fs::write(path, oag_texture::png::encode_rgba(width, height, &pixels))
        .with_context(|| format!("writing {}", path.display()))
}

/// [`capture_from`], stopped short of the PNG encode: raw `[r, g, b, a]`
/// rows, row-major, top to bottom - what a test asserts on without a decoder
/// this crate does not otherwise need.
pub fn capture_pixels_from(
    model: &Model,
    width: u32,
    height: u32,
    yaw: f32,
    pitch: f32,
    anisotropy: Anisotropy,
    seconds: f32,
) -> Result<Vec<u8>> {
    capture_pixels(
        model,
        width,
        height,
        Camera::Orbit { yaw, pitch },
        anisotropy,
        seconds,
    )
}

/// [`capture_pixels_from`] through a caller's own view-projection matrix (world space is the
/// model's own recentred space, as in the orbit capture) instead of the orbit that frames the
/// model: what a test needs to draw under a portal view's oblique projection.
///
/// # Errors
///
/// No GPU adapter, or a failed device request or readback.
pub fn capture_pixels_through(
    model: &Model,
    width: u32,
    height: u32,
    view_projection: Mat4,
    anisotropy: Anisotropy,
    seconds: f32,
) -> Result<Vec<u8>> {
    capture_pixels(
        model,
        width,
        height,
        Camera::Matrix(view_projection),
        anisotropy,
        seconds,
    )
}

/// Where a capture looks from.
#[derive(Clone, Copy)]
enum Camera {
    Orbit { yaw: f32, pitch: f32 },
    Matrix(Mat4),
}

fn capture_pixels(
    model: &Model,
    width: u32,
    height: u32,
    camera: Camera,
    anisotropy: Anisotropy,
    seconds: f32,
) -> Result<Vec<u8>> {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        compatible_surface: None,
        ..Default::default()
    }))
    .context("no GPU adapter available")?;
    let (device, queue) = pollster::block_on(adapter.request_device(
        &crate::mesh_render::device_descriptor("oag-view mesh", &adapter),
    ))
    .context("requesting the device")?;
    let target = Target {
        width,
        height,
        light: None,
    };
    let views = [(camera, [0.06, 0.07, 0.09])];
    let device = (&device, &queue);
    capture_on(device, model, target, &views, anisotropy, seconds)?
        .pop()
        .context("no frame")
}

/// The device and queue a capture renders on.
pub type On<'a> = (&'a wgpu::Device, &'a wgpu::Queue);

/// What [`capture_on`] draws into.
struct Target {
    width: u32,
    height: u32,
    /// The rig in place of `mesh.wesl`'s stand-in.
    light: Option<Light>,
}

/// The model through each of the caller's matrices over the colour beside it, on the caller's
/// device, unshaded (its textures as they are): a menu's flat pictures of a hull. The camera sees
/// the model centred on its own centre. One frame per view, in order.
///
/// # Errors
///
/// A pipeline that will not build or a readback that fails.
pub fn capture_flat_on(
    device: On<'_>,
    model: &Model,
    (width, height): (u32, u32),
    views: &[(Mat4, [f64; 3])],
) -> Result<Vec<Vec<u8>>> {
    let target = Target {
        width,
        height,
        light: Some(Light {
            enabled: 1.0,
            ambient: [1.0; 3],
            ..Light::stand_in()
        }),
    };
    let views: Vec<_> = views
        .iter()
        .map(|&(matrix, clear)| (Camera::Matrix(matrix), clear))
        .collect();
    capture_on(device, model, target, &views, Anisotropy::default(), 0.0)
}

fn capture_on(
    (device, queue): On<'_>,
    model: &Model,
    target: Target,
    views: &[(Camera, [f64; 3])],
    anisotropy: Anisotropy,
    seconds: f32,
) -> Result<Vec<Vec<u8>>> {
    let Target {
        width,
        height,
        light,
    } = target;

    // **Raw, because the shader now writes gamma-space values and nothing may
    // encode them a second time.** See
    // [ADR-0020](../../../docs/architecture/adr/0020-gamma-authoritative-colour-space.md).
    //
    // This was `Rgba8UnormSrgb`, and the reasoning that put it there is
    // superseded rather than wrong: given a texture upload that *linearised*,
    // `mesh.wesl` multiplied linear light by the light rig and only an
    // encode-on-write target matched the window. That premise is gone - the
    // upload below is raw now - so the multiply happens in gamma space, the
    // window no longer encodes either, and an encoding target here would be the
    // double-encode. The old measurement (mean ~2.4/255, up to 57/255 against
    // the window) is exactly the error a *partial* migration reintroduces,
    // which is why the format here and the format of `make`'s upload move
    // together or not at all.
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let size = wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };

    let colour = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("colour"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let depth = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("depth"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });

    let Built {
        pipeline,
        alpha_test_pipeline,
        cutout_pipelines,
        blend_pipeline,
        additive_pipeline,
        unblended_pipeline,
        authored_pipelines,
        bind_group,
        geometry,
        index_buffer,
        texture_binds,
        materials: _,
        bindless: _,
        fog_bind,
        fog_buffer,
        zone_vis_texture: _,
        zone_rebind: _,
        anim_bind,
        anim_buffer,
        node_anim_buffer,
        emissive_buffer: _,
        stamp_pipeline: _,
        foliage: _,
        foliage_later: _,
        stepped: _,
        plain_draws: _,
        plain_blend: _,
        prepass: _,
        culled: _,
        unwritten: _,
        uniform_layout: _,
        anim_layout: _,
    } = build(
        device,
        queue,
        model,
        BuildOptions {
            anisotropy,
            // No Zone stage: the offscreen helper draws one model, not a race.
            zone: &crate::mesh_render::zone::StageArt::NONE,
            receives_shadow: crate::mesh_render::ShadowReceiver::Never,
            // The offscreen helper has no bloom behind it, so the glow mask is moot.
            ..BuildOptions::new(format)
        },
    )?;
    if let Some(light) = light {
        let scene = Scene {
            light,
            ..Scene::off()
        };
        queue.write_buffer(&fog_buffer, 0, bytemuck::bytes_of(&scene));
    }

    let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("uniforms"),
        size: UNIFORMS_SIZE,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut frames = Vec::with_capacity(views.len());
    for &(camera, clear) in views {
        match camera {
            Camera::Orbit { yaw, pitch } => {
                write_uniforms(
                    queue,
                    &uniform_buffer,
                    model,
                    width as f32 / height as f32,
                    // The capture path frames the whole model from its centre; panning is
                    // an interactive affordance and there is no cursor here.
                    Orbit {
                        yaw,
                        pitch,
                        ..Orbit::default()
                    },
                );
            }
            Camera::Matrix(view_projection) => write_uniforms_raw(
                queue,
                &uniform_buffer,
                view_projection,
                Mat4::from_translation(-oag_core::math::Vec3::from_array(model.centre)),
            ),
        }

        queue.write_buffer(
            &anim_buffer,
            0,
            bytemuck::bytes_of(&TexAnims::sample(model, seconds)),
        );
        // The same clock moves the scenery. A capture of a track at `seconds` has
        // to place its `Anim Transform` nodes at `seconds` too, or the still is of
        // a circuit that never existed.
        queue.write_buffer(
            &node_anim_buffer,
            0,
            bytemuck::bytes_of(&NodeAnims::sample(model, seconds)),
        );

        // The bind group must reference the buffer we just filled.
        let bind_group_layout = pipeline.get_bind_group_layout(0);
        let bind_group = {
            let _ = bind_group;
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("uniforms"),
                layout: &bind_group_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buffer.as_entire_binding(),
                }],
            })
        };

        let colour_view = colour.create_view(&Default::default());
        let depth_view = depth.create_view(&Default::default());

        let unpadded = width as usize * 4;
        let padded = oag_gpu::texture::padded_bytes_per_row(device, unpadded as u32, 4) as usize;
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: (padded * height as usize) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("mesh"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &colour_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: clear[0],
                            g: clear[1],
                            b: clear[2],
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            // `Buffer::slice` panics on a zero-length buffer, so a model with no
            // geometry has to skip every command below rather than binding one. The
            // pass still runs, so the clear above lands and a valid frame comes out;
            // deciding whether an empty model is worth capturing at all belongs to
            // the caller, not here.
            if !model.vertices.is_empty() && !model.indices.is_empty() {
                pass.set_pipeline(&pipeline);
                pass.set_bind_group(0, &bind_group, &[0]);
                // Group 2 never changes within a pass and survives `set_pipeline`, so it
                // is bound once here rather than per draw call. The capture path leaves
                // it at `Fog::off`.
                pass.set_bind_group(2, &fog_bind, &[0]);
                pass.set_bind_group(3, &anim_bind, &[]);
                let mut cursor = geometry.cursor(&mut pass);
                pass.set_index_buffer(index_buffer.slice(..), wgpu::IndexFormat::Uint32);

                // One draw per material run. Slot 0 is the white fallback, so a texture
                // index of n binds slot n + 1 - and an index past the end **falls back
                // to slot 0** rather than to the last bind.
                //
                // Clamping to `len - 1` is what this did until finding R2 of the
                // 2026-08-18 review, and it painted an inconsistent model with
                // whichever texture happened to be last instead of with the
                // documented, visible white. An arbitrary texture reads as a
                // deliberate one; white reads as "this slot is missing", which is
                // the honest answer and the one every other path here gives.
                let bind = |draw: &oag_mesh::mesh::DrawCall| {
                    let slot = draw.texture.map_or(0, |t| t + 1);
                    &texture_binds[if slot < texture_binds.len() { slot } else { 0 }]
                };

                for draw in &model.draws {
                    pass.set_bind_group(1, bind(draw), &[]);
                    cursor.draw(&mut pass, &draw.range);
                }

                // Cutout draws want `fs_main_alpha_test`, not a hardcoded alpha of
                // 1.0; transparent draws are blended and last so opaque and cutout
                // depth is already resolved (`crate::exhaust::Pipeline` pairs an
                // opaque and a blended pipeline the same way).
                crate::mesh_render::draw_cutout_then_transparent(
                    &mut pass,
                    &mut cursor,
                    model,
                    crate::mesh_render::CutoutPipelines {
                        default: &alpha_test_pipeline,
                        by_reference: &cutout_pipelines,
                    },
                    crate::mesh_render::TransparentPipelines {
                        alpha_over: &blend_pipeline,
                        additive: &additive_pipeline,
                        unblended: &unblended_pipeline,
                        authored: &authored_pipelines,
                    },
                    bind,
                );
            }
        }
        encoder.copy_texture_to_buffer(
            colour.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded as u32),
                    rows_per_image: Some(height),
                },
            },
            size,
        );
        queue.submit(Some(encoder.finish()));

        let slice = readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .context("waiting for the GPU")?;
        let mapped = slice.get_mapped_range().context("mapping readback")?;
        let mut pixels = Vec::with_capacity(unpadded * height as usize);
        for row in mapped.chunks(padded).take(height as usize) {
            pixels.extend_from_slice(&row[..unpadded]);
        }
        drop(mapped);
        readback.unmap();

        frames.push(pixels);
    }
    Ok(frames)
}
