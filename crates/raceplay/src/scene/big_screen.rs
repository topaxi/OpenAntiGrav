//! The big screen of a track file ([`crate::big_screen`]): the race from the screen's own
//! director, drawn through the one secondary view a frame may have ([`super::portal_view`]),
//! laid on a wall of lamps the screen's mesh samples in place of its advert.
//!
//! **A mod's portal goes first.** The frame's secondary view is the portal's while one is in
//! view, and the screen holds its last picture. Nothing is drawn while no view of the frame can
//! have the screen on it.

use oag_core::math::frustum::Frustum;
use oag_post::led_wall::{self, LedWall};

use super::frame::{PortalPass, ViewSettings};
use super::portal_view::{SIZE, SeatView, SecondView};
use super::*;
use crate::big_screen::Setup;

/// How far off the screen is still redrawn: past it the picture is a few dozen pixels wide.
const FAR: f32 = 900.0;

/// The screen's texture, bound to the track, and where it hangs.
#[derive(Debug)]
pub(super) struct BigScreen {
    wall: LedWall,
    setup: Setup,
}

impl Scene {
    /// Hangs the screen `setup` describes on the track, showing the mesh's own advert until the
    /// first picture is drawn; a no-op on `None`.
    pub fn attach_big_screen(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        setup: Option<&Setup>,
    ) {
        self.big_screen = setup.and_then(|setup| {
            let advert = self.track.albedo_of(setup.slot)?.clone();
            let camera = led_wall::Camera {
                decodes: self.pass_format != self.pass_format.remove_srgb_suffix(),
                v_up: setup.v_up,
            };
            let wall = LedWall::new(device, SIZE, camera);
            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("big screen"),
            });
            wall.show_advert(device, &mut encoder, &advert);
            queue.submit(Some(encoder.finish()));
            let rest = crate::drawable::Rest::Kept;
            self.track
                .set_albedo(device, queue, setup.slot, wall.view(), rest);
            Some(BigScreen {
                wall,
                setup: setup.clone(),
            })
        });
    }

    /// Films the race for the screen, if a view of `views` can see it and the frame's secondary
    /// view is free. Before the views themselves, in submissions of its own.
    pub(super) fn draw_big_screen(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        race: &Race,
        views: &[SeatView],
        settings: &ViewSettings<'_>,
    ) {
        let (Some(screen), Some(pose)) = (&self.big_screen, race.view.big_screen_pose()) else {
            return;
        };
        if self.portal_engine.get().is_some() || self.holds_snapshot() {
            return;
        }
        let drawing = race.view.viewed_slot(&race.core);
        let seen = views.iter().any(|&(slot, rect)| {
            race.view.set_viewpoint(&race.core, slot);
            let aspect = self.view_aspect(rect.2, rect.3);
            self.sees_screen(race, &screen.setup, aspect, settings)
        });
        race.view.set_viewpoint(&race.core, drawing);
        if !seen {
            return;
        }
        let aspect = SIZE.0 as f32 / SIZE.1 as f32;
        self.encode_second_view(
            device,
            queue,
            race,
            SecondView {
                view: pose.view(),
                fov: pose.fov_deg.map(f32::to_radians),
                pass: PortalPass {
                    aspect,
                    projection: Mat4::IDENTITY,
                    exit_plane: None,
                },
            },
            settings,
        );
        let portal = self.portal.borrow();
        let Some(target) = portal.as_ref() else {
            return;
        };
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("big screen"),
        });
        screen
            .wall
            .show_camera(device, &mut encoder, target.colour());
        queue.submit(Some(encoder.finish()));
    }

    /// Whether the viewed seat stands before the screen, near enough, with it in its view.
    fn sees_screen(
        &self,
        race: &Race,
        screen: &Setup,
        aspect: f32,
        settings: &ViewSettings<'_>,
    ) -> bool {
        let towards = race.view.camera_position(&race.core) - screen.centre;
        if towards.dot(screen.normal) <= 0.0 || towards.length() > FAR {
            return false;
        }
        let projection = race
            .view
            .projection(&race.core, aspect, self.far, settings.fov);
        Frustum::from_view_projection(projection * race.view.view(&race.core))
            .intersects_sphere(screen.centre, screen.radius)
    }
}
