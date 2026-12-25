//! The start countdown's `<Mode3D>` models, `ReadyGo` and `Cockpit321Go`, each
//! drawn through the mesh pipeline in a perspective pass of its own, because they
//! carry node and texture animation that a baked sprite
//! ([`oag_hud::draw`]'s `model_draw`) cannot. What is shown when is
//! `oag_hud::start_countdown`'s; the pass is the title's
//! [`oag_title::hud::CountdownPass`]; the screen position is the block's own
//! `OriginX`/`OriginY` from the centre, `y` up
//! (`docs/rendering/start-gantry.md`, "The start countdown on the original").

use oag_core::math::{Mat4, Vec3, camera};
use oag_mesh::mesh::{GpuVertex, Model};
use oag_mesh::tex_anims::TexAnims;
use oag_mesh_render::mesh_render::{
    Anisotropy, BuildOptions, Built, DEPTH_FORMAT, NodeAnims, ShadowReceiver, UNIFORMS_SIZE, build,
    draw_cutout_then_transparent, write_uniforms_raw,
};

use oag_display::space::SCREEN;
use oag_title::hud::CountdownPass;

/// Where a resume countdown sits in a view of a split. **Chosen, not measured.**
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Anchor {
    /// Fraction of the way across the view the widget's centre is.
    pub across: f32,
    /// Fraction of the way down.
    pub down: f32,
}

/// One frame of one model.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    /// Seconds on the model's animation clock.
    pub seconds: f32,
    /// A colour replacing the model's own, `None` to keep it.
    pub tint: Option<[f32; 4]>,
    /// Added to the widget's authored depth.
    pub advance: f32,
    /// `None` puts the widget where its layout does, in a screen stretched over
    /// the viewport.
    pub anchor: Option<Anchor>,
}

/// What a frame is drawn into.
#[derive(Debug, Clone, Copy)]
pub struct Surface<'a> {
    pub view: &'a wgpu::TextureView,
    /// `(x, y, width, height)` of the presentation surface's aspect rectangle.
    pub viewport: (f32, f32, f32, f32),
    /// `view`'s own full pixel size, which this pass's depth attachment matches.
    pub target_size: (u32, u32),
}

/// The views the window being drawn shows, as rectangles of `viewport`: one of
/// the whole of it for a single view.
#[must_use]
pub fn view_rects(
    race: &oag_raceplay::Race,
    window: usize,
    viewport: (f32, f32, f32, f32),
) -> Vec<(f32, f32, f32, f32)> {
    let (views, cut) = if race.windowed() {
        (
            race.window_drawn(window).len().max(1),
            race.window_cut(window),
        )
    } else {
        (race.view_state().viewport_count(), race.cut())
    };
    oag_render::viewport::layout(views, viewport, cut)
}

/// The two models of a title's start countdown, built for the GPU.
#[derive(Debug)]
pub struct StartModels {
    pub digits: Option<Box<Countdown>>,
    pub ring: Option<Box<Countdown>>,
}

impl StartModels {
    /// # Errors
    ///
    /// As [`Countdown::new`].
    pub fn new(
        (device, queue, format): (&wgpu::Device, &wgpu::Queue, wgpu::TextureFormat),
        art: oag_raceplay::StartArt,
        pass: CountdownPass,
    ) -> anyhow::Result<Self> {
        let build = |model: Option<(Model, oag_hud::Model)>| {
            model
                .map(|(model, widget)| {
                    Countdown::new(device, queue, format, model, &widget, pass).map(Box::new)
                })
                .transpose()
        };
        Ok(Self {
            digits: build(art.digits)?,
            ring: build(art.ring)?,
        })
    }

    /// Draws `shown`: the ring first, the digits over it. `true` if either drew.
    /// `split` says `surface` is one view of a split, where each model sits at
    /// its layout's fraction of the view without being stretched with it, as the
    /// start's words do.
    pub fn draw(
        &mut self,
        gpu: (&wgpu::Device, &wgpu::Queue),
        encoder: &mut wgpu::CommandEncoder,
        surface: Surface<'_>,
        shown: &oag_hud::start_countdown::Shown,
        split: bool,
    ) -> bool {
        let mut drew = false;
        if let (Some(model), Some(ring)) = (&mut self.ring, shown.ring) {
            let anchor = split.then(|| model.own_anchor());
            let [r, g, b] = ring.rgb.map(|c| f32::from(c) / 255.0);
            model.draw(
                gpu,
                encoder,
                surface,
                Pose {
                    seconds: ring.seconds,
                    tint: Some([r, g, b, ring.alpha]),
                    advance: ring.advance,
                    anchor,
                },
            );
            drew = true;
        }
        if let (Some(model), Some(seconds)) = (&mut self.digits, shown.digits) {
            let anchor = split.then(|| model.own_anchor());
            model.draw(
                gpu,
                encoder,
                surface,
                Pose {
                    seconds,
                    tint: None,
                    advance: 0.0,
                    anchor,
                },
            );
            drew = true;
        }
        drew
    }
}

/// The GPU half of the countdown overlay: one model, one small pass with its
/// own depth buffer, drawn after the HUD's ordinary sprite pass.
pub struct Countdown {
    model: Model,
    built: Built,
    uniform_buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    /// The widget's centre as fractions of the screen, `y` down.
    centre: [f32; 2],
    /// The widget's authored depth.
    depth_z: f32,
    pass: CountdownPass,
    /// This pass's own depth attachment, sized to the last viewport drawn -
    /// recreated on resize rather than shared with the scene's, since this
    /// draws well after the scene has resolved and composited.
    depth: Option<(wgpu::TextureView, u32, u32)>,
}

impl std::fmt::Debug for Countdown {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Countdown")
            .field("triangles", &(self.model.indices.len() / 3))
            .field("centre", &self.centre)
            .finish()
    }
}

impl Countdown {
    /// Builds the pipelines for an already-loaded countdown model.
    ///
    /// # Errors
    ///
    /// Propagates pipeline creation, the same as [`super::Overlay::new`], and
    /// [`Self::screen_centre`]'s own error for a widget this file cannot place.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        model: Model,
        widget: &oag_hud::Model,
        pass: CountdownPass,
    ) -> anyhow::Result<Self> {
        let built = build(
            device,
            queue,
            &model,
            BuildOptions {
                anisotropy: Anisotropy::default(),
                zone: &oag_mesh_render::mesh_render::zone::StageArt::NONE,
                shadow_maps: oag_mesh_render::mesh_render::ShadowMaps::NONE,
                receives_shadow: ShadowReceiver::Never,
                ..BuildOptions::new(format)
            },
        )?;

        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("countdown uniforms"),
            size: UNIFORMS_SIZE,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group_layout = built.pipeline.get_bind_group_layout(0);
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("countdown uniforms"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            }],
        });

        Ok(Self {
            model,
            built,
            uniform_buffer,
            bind_group,
            centre: Self::screen_centre(widget)?,
            depth_z: widget.position[2],
            pass,
            depth: None,
        })
    }

    /// The layout's own place, as an [`Anchor`] of a view.
    fn own_anchor(&self) -> Anchor {
        Anchor {
            across: self.centre[0],
            down: self.centre[1],
        }
    }

    /// Where the widget's origin lands, as fractions of the screen.
    ///
    /// An orthographic block's `x`/`y` are literal HUD pixels. A countdown block
    /// is not orthographic and authors `(0, 0)`, the optical axis of its pass,
    /// which sits `OriginX` right and `OriginY` **up** from the screen's centre.
    /// A nonzero `x`/`y` there is unread, so it is refused.
    fn screen_centre(widget: &oag_hud::Model) -> anyhow::Result<[f32; 2]> {
        let [x, y, _z] = widget.position;
        if widget.orthographic {
            return Ok([x / SCREEN.0, y / SCREEN.1]);
        }
        anyhow::ensure!(
            x == 0.0 && y == 0.0,
            "countdown widget {:?} authors a nonzero position ({x}, {y}) outside the \
             orthographic <Mode3D> dialect",
            widget.name,
        );
        let [origin_x, origin_y] = widget.origin;
        Ok([0.5 + origin_x / SCREEN.0, 0.5 - origin_y / SCREEN.1])
    }

    /// The matrix the pass projects with: the title's perspective at the HUD
    /// screen's aspect, moved so its axis lands on the widget's centre.
    fn view_projection(&self, anchor: Option<Anchor>, viewport: (f32, f32, f32, f32)) -> Mat4 {
        let projection = camera::perspective(
            self.pass.fov_y,
            SCREEN.0 / SCREEN.1,
            self.pass.near,
            self.pass.far,
        );
        let (across, down, size) = match anchor {
            None => (self.centre[0], self.centre[1], [1.0, 1.0]),
            // The screen is fitted into the view with one scale on both axes, so
            // a split's strip does not stretch the glyph. **Chosen.**
            Some(Anchor { across, down }) => {
                let unit = (viewport.2 / SCREEN.0).min(viewport.3 / SCREEN.1);
                (
                    across,
                    down,
                    [unit * SCREEN.0 / viewport.2, unit * SCREEN.1 / viewport.3],
                )
            }
        };
        Mat4::from_translation(Vec3::new(2.0 * across - 1.0, 1.0 - 2.0 * down, 0.0))
            * Mat4::from_scale(Vec3::new(size[0], size[1], 1.0))
            * projection
    }

    /// (Re)builds the depth attachment if the viewport has changed size since
    /// the last frame - the presentation surface resizes with the window, and
    /// this pass's own depth buffer has to track it.
    fn depth_view(&mut self, device: &wgpu::Device, width: u32, height: u32) -> &wgpu::TextureView {
        let stale = !matches!(&self.depth, Some((_, w, h)) if *w == width && *h == height);
        if stale {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("countdown depth"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: DEPTH_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            self.depth = Some((
                texture.create_view(&wgpu::TextureViewDescriptor::default()),
                width,
                height,
            ));
        }
        &self.depth.as_ref().expect("just set above").0
    }

    /// Draws one frame, compositing over whatever `surface` already holds
    /// (`LoadOp::Load`).
    pub fn draw(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        encoder: &mut wgpu::CommandEncoder,
        surface: Surface<'_>,
        pose: Pose,
    ) {
        if self.model.vertices.is_empty() || self.model.indices.is_empty() {
            return;
        }
        let Surface {
            view,
            viewport,
            target_size,
        } = surface;
        if let Some(colour) = pose.tint {
            let tinted: Vec<GpuVertex> = self
                .model
                .vertices
                .iter()
                .map(|vertex| GpuVertex {
                    colour,
                    lit: 0.0,
                    ..*vertex
                })
                .collect();
            self.built.geometry.write_all(queue, &tinted);
        }
        write_uniforms_raw(
            queue,
            &self.uniform_buffer,
            self.view_projection(pose.anchor, viewport),
            Mat4::from_translation(Vec3::new(0.0, 0.0, self.depth_z + pose.advance)),
        );

        queue.write_buffer(
            &self.built.anim_buffer,
            0,
            bytemuck::bytes_of(&TexAnims::sample(&self.model, pose.seconds)),
        );
        queue.write_buffer(
            &self.built.node_anim_buffer,
            0,
            bytemuck::bytes_of(&NodeAnims::sample(&self.model, pose.seconds)),
        );

        let (width, height) = (target_size.0.max(1), target_size.1.max(1));
        let depth_view = self.depth_view(device, width, height).clone();

        let stamp = oag_gpu::timing::stamp("hud countdown");
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("countdown"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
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
            timestamp_writes: stamp.as_ref().map(oag_gpu::timing::Stamp::render_writes),
            occlusion_query_set: None,
            multiview_mask: None,
        });

        // The same aspect rectangle every other HUD pass restricts itself to.
        let (x, y, width, height) = oag_gpu::fit::viewport(viewport);
        pass.set_viewport(x, y, width, height, 0.0, 1.0);

        pass.set_bind_group(0, &self.bind_group, &[0]);
        pass.set_bind_group(2, &self.built.fog_bind, &[0]);
        pass.set_bind_group(3, &self.built.anim_bind, &[]);
        let mut cursor = self.built.geometry.cursor(&mut pass);
        pass.set_index_buffer(self.built.index_buffer.slice(..), wgpu::IndexFormat::Uint32);

        let bind = |draw: &oag_mesh::mesh::DrawCall| {
            let slot = draw.texture.map_or(0, |t| t + 1);
            &self.built.texture_binds[if slot < self.built.texture_binds.len() {
                slot
            } else {
                0
            }]
        };

        // Walking all three lists, in the same order `capture.rs` does, so a future
        // asset that *does* author an opaque batch draws correctly rather
        // than silently through the wrong pipeline.
        pass.set_pipeline(&self.built.pipeline);
        for draw in &self.model.draws {
            pass.set_bind_group(1, bind(draw), &[]);
            cursor.draw(&mut pass, &draw.range);
        }
        draw_cutout_then_transparent(
            &mut pass,
            &mut cursor,
            &self.model,
            self.built.cutout_set(),
            self.built.transparent_set(),
            bind,
        );
    }
}

#[cfg(test)]
mod tests;
