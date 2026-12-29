//! The race's one secondary view: the scene from the camera through a mod's portal pair
//! (`Race::portal_shot`), drawn into one reused texture that every mod shader reads as
//! `engine_texture`.
//!
//! **It is a view like a split's, with no window**: [`Scene::prepare_view`] and
//! [`Recorder::record`] draw it, on a scene block of its own ([`SceneBlocks::portal`]) and a
//! camera history of its own, into attachments of its own. Three things differ.
//!
//! - **A submission of its own, ahead of the view that shows it.** A view's writes land before
//!   the next submission, not at their place in an encoder (`viewports`' module doc), and the
//!   effect pipelines hold one buffer: sharing a submission would draw one of the two pictures
//!   with the other's matrices.
//! - **It reads the frame's work, it does not do it**: last frame's animation tables and cards,
//!   except for the very first frame of a race, which has none to read (a `--screenshot`
//!   draws only that one). No post chain, no shadows, no jitter, and no PVS: both sets are keyed
//!   to the craft and the camera on this side of the portal. The main view's set decides only
//!   whether the view is drawn at all: it is skipped where those sets leave out every section
//!   (or, on a chunk partition, every draw) the portal's surface reaches, which is how a wall
//!   in between counts.
//! - **No mod shader draws in it**, or the texture it fills would be bound while it is a target,
//!   and a portal would show itself: that is the recursion the design leaves out.
//!
//! **One extra scene a frame at most, under a split too.** The first seat of the frame that asks
//! and has the portal in its view gets the texture. Every other view of that frame reads
//! `engine_texture_bound()` as false and draws the shader's own fallback, which is what keeps the
//! cost of a portal to one scene whatever the number of seats. A later window of a multi-window
//! race is one of those other views. `docs/architecture/wasm-extensions/mod-shaders.md`.

use oag_ext_abi::ViewUpdate;

use super::frame::{PortalPass, ViewSettings};
use super::record::{PassTarget, ViewHandles};
use super::viewports::Layer;
use super::*;
use crate::extensions::PortalRequest;

/// The texture's size, whatever the window's: a portal is a small part of the picture.
pub(super) const SIZE: (u32, u32) = (960, 540);

/// A view of the frame: the slot it follows and its rectangle.
pub(super) type SeatView = (usize, (f32, f32, f32, f32));

/// The snapshot a [`ViewUpdate::Once`] holds.
#[derive(Debug)]
struct Snapshot {
    slot: usize,
    request: PortalRequest,
    engine_view_projection: Mat4,
}

/// The reused target. Built the first time a view is drawn, so a race with no portal has none.
#[derive(Debug)]
pub(super) struct Target {
    colour: wgpu::TextureView,
    attachments: motion::Attachments,
    snapshot: Option<Snapshot>,
}

/// What the frame's secondary view looks from.
pub(super) struct SecondView {
    pub view: Mat4,
    /// The vertical field of view in radians, `None` for the main view's.
    pub fov: Option<f32>,
    pub pass: PortalPass,
}

impl Target {
    /// The picture, in the scene pass's format.
    pub(super) fn colour(&self) -> &wgpu::TextureView {
        &self.colour
    }

    fn new(device: &wgpu::Device, format: wgpu::TextureFormat, sample_count: u32) -> Self {
        let colour = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("portal view"),
            size: wgpu::Extent3d {
                width: SIZE.0,
                height: SIZE.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | motion::readable_in_tests(),
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let depth = frame::depth_texture(device, SIZE, sample_count);
        let velocity = motion::velocity_texture(device, SIZE, sample_count);
        let msaa = frame::msaa_color_texture(
            device,
            format,
            SIZE,
            sample_count,
            frame::transient_saves_memory(device),
        );
        Self {
            colour: colour.create_view(&Default::default()),
            attachments: motion::Attachments::new(&depth, &velocity, msaa.as_ref()),
            snapshot: None,
        }
    }
}

impl Scene {
    /// Draws the frame's secondary view, if a view of `views` (slot and rectangle, in view order)
    /// wants one, into a submission of its own. Nothing at all, not a pass, when none does.
    /// Before the views themselves, and only by the view that does the frame's work.
    pub(super) fn draw_portal_view(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        race: &Race,
        views: &[SeatView],
        settings: &ViewSettings<'_>,
    ) {
        self.portal_engine.set(None);
        // Only a mod's shader reads the picture.
        if self.mod_shaders.borrow().is_none() || !race.mod_shaders_drawn() {
            return;
        }
        let drawing = race.view.viewed_slot(&race.core);
        let wanted = views.iter().find_map(|&(slot, rect)| {
            let request = race.core.sim.extension_portal_view(slot)?;
            if let Some(held) = self.held_snapshot(slot, &request) {
                self.portal_engine.set(Some((slot, held)));
                return None;
            }
            race.view.set_viewpoint(&race.core, slot);
            let aspect = self.view_aspect(rect.2, rect.3);
            let projection = race
                .view
                .projection(&race.core, aspect, self.far, settings.fov);
            let shot = race.portal_shot(&request, projection)?;
            if self.reach_masked_out(race, &shot.reach, projection, settings) {
                return None;
            }
            let pass = PortalPass {
                aspect,
                projection,
                exit_plane: Some(shot.exit_plane),
            };
            Some((slot, request, shot, pass))
        });
        if self.portal_engine.get().is_none()
            && let Some((slot, request, shot, pass)) = wanted
        {
            race.view.set_viewpoint(&race.core, slot);
            let camera = shot.view.inverse();
            log::debug!(
                "portal view from {} forward {} up {}",
                camera.w_axis.truncate(),
                -camera.z_axis.truncate(),
                camera.y_axis.truncate(),
            );
            let second = SecondView {
                view: shot.view,
                fov: None,
                pass,
            };
            self.encode_second_view(device, queue, race, second, settings);
            self.portal_engine
                .set(Some((slot, shot.engine_view_projection)));
            if let Some(target) = self.portal.borrow_mut().as_mut() {
                target.snapshot = (request.update == ViewUpdate::Once).then_some(Snapshot {
                    slot,
                    request,
                    engine_view_projection: shot.engine_view_projection,
                });
            }
        }
        race.view.set_viewpoint(&race.core, drawing);
    }

    /// Whether the viewed seat's own visible sets (the ones its scene pass is masked with) leave
    /// out all of the track the portal's surface reaches: a wall or terrain stands between the
    /// camera and the portal, so nothing of it can be on the screen. Where the circuit
    /// partitions by section, the sections of the road inside the surface's sphere; where it
    /// partitions by chunk, the track's draws that sphere meets. A track with no partition, a
    /// section the spline does not name, a sphere that meets no draw and a view that does not
    /// cull by partition never mask.
    fn reach_masked_out(
        &self,
        race: &Race,
        reach: &crate::portal_view::Reach,
        projection: Mat4,
        settings: &ViewSettings<'_>,
    ) -> bool {
        let Some(visibility) = self.visibility.as_ref().filter(|_| settings.pvs_cull) else {
            return false;
        };
        if visibility.has_sections() {
            let visible = race.visible_set(visibility, &(projection * race.view.view(&race.core)));
            if !visible.allows(reach.sections) {
                return true;
            }
        }
        let Some(chunks) = self.chunk_set(race, settings.pvs_cull) else {
            return false;
        };
        let mut draws = self
            .track
            .draws_within(reach.centre, reach.radius)
            .peekable();
        draws.peek().is_some() && !draws.any(|draw| chunks.allows(draw))
    }

    /// The matrix of the snapshot that answers `request`, if the target holds it.
    fn held_snapshot(&self, slot: usize, request: &PortalRequest) -> Option<Mat4> {
        let portal = self.portal.borrow();
        let snapshot = portal.as_ref()?.snapshot.as_ref()?;
        (request.update == ViewUpdate::Once
            && snapshot.slot == slot
            && snapshot.request == *request)
            .then_some(snapshot.engine_view_projection)
    }

    /// Whether the target holds a [`ViewUpdate::Once`] picture a mod still shows.
    pub(super) fn holds_snapshot(&self) -> bool {
        let portal = self.portal.borrow();
        portal.as_ref().is_some_and(|t| t.snapshot.is_some())
    }

    /// Draws `second` into the reused target, built here on first use, in a submission of its
    /// own.
    pub(super) fn encode_second_view(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        race: &Race,
        SecondView { view, fov, pass }: SecondView,
        settings: &ViewSettings<'_>,
    ) {
        let mut portal = self.portal.borrow_mut();
        let target = portal.get_or_insert_with(|| {
            let target = Target::new(device, self.pass_format, self.sample_count());
            if let Some(stage) = self.mod_shaders.borrow_mut().as_mut() {
                stage.set_engine_texture(device, Some(&target.colour));
            }
            target
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("portal view"),
        });
        let uploads = Uploads::begin(
            queue,
            &self.uniform_blocks,
            SceneBlocks::portal(),
            std::mem::take(&mut *self.upload_staging.borrow_mut()),
        );
        let (layer, reuse, history) = (
            self.layer.replace(Layer::Window),
            // The very first frame has no main view's work to read.
            self.reuse_frame_work
                .replace(self.frame_work.get().scenery_clocks > 0),
            self.history.replace(motion::PORTAL_HISTORY),
        );
        race.set_second_camera(Some(view), fov);
        let pass_settings = ViewSettings {
            pvs_cull: false,
            shadows: oag_display::display::Shadows::Off,
            camera_jitter: None,
            portal: Some(pass),
            ..*settings
        };
        let rect = (0.0, 0.0, SIZE.0 as f32, SIZE.1 as f32);
        let plan = self.plan_view(
            race,
            rect,
            &pass_settings,
            oag_display::display::MotionBlur::Off,
        );
        let (view_pass, handles) = self.prepare_view(
            &uploads,
            &mut encoder,
            PassTarget {
                view: &target.colour,
                timestamps: None,
            },
            race,
            plan.view(0),
            &pass_settings,
        );
        let view_pass = view_pass.without_view_surfaces();
        if plan.view(0).next_scene().is_some() {
            let stamp = oag_gpu::timing::stamp("portal view");
            let handles = ViewHandles {
                timestamps: stamp.as_ref().map(oag_gpu::timing::Stamp::render_writes),
                ..handles
            };
            self.recorder()
                .into_attachments(&target.attachments)
                .record(&view_pass, &handles, &mut encoder);
            super::frame_plan::note_recorded(super::frame_plan::PassKind::View);
        }
        plan.finish();
        drop(view_pass);
        race.set_second_camera(None, None);
        self.layer.set(layer);
        self.reuse_frame_work.set(reuse);
        self.history.set(history);
        *self.upload_staging.borrow_mut() = uploads.into_staging();
        queue.submit(Some(encoder.finish()));
        self.frame_work.update(|w| FrameWork {
            portal_views: w.portal_views + 1,
            ..w
        });
    }

    /// This scene over `visibility` instead of the one it was built with.
    #[cfg(test)]
    #[allow(dead_code)]
    pub(crate) fn with_visibility(mut self, visibility: crate::TrackVisibility) -> Self {
        self.visibility = Some(visibility);
        self
    }

    /// Whether a target was ever built.
    #[cfg(test)]
    #[allow(dead_code)]
    pub(crate) fn has_portal_target(&self) -> bool {
        self.portal.borrow().is_some()
    }

    /// The matrix `engine_uv` projects with in the view being drawn, `None` where the frame's
    /// texture is not this view's.
    pub(crate) fn portal_engine_of(&self, race: &Race) -> Option<[[f32; 4]; 4]> {
        let (slot, matrix) = self.portal_engine.get()?;
        (slot == race.view.viewed_slot(&race.core)).then(|| matrix.to_cols_array_2d())
    }
}
