//! The look-back HUD's markers: every craft behind a view's own, projected through that
//! view's look-back camera. The law is `oag_hud::reverse_view`; this is where the camera is.
//!
//! **Display only**, like the multiplayer tags: nothing here is read by the simulation.

use oag_hud::reverse_view::{FADE_DISTANCE, RearMarker, behind};

use crate::Race;

impl Race {
    /// Whether the view of the seat in `viewer` is looking back this frame.
    #[must_use]
    pub fn looks_back_from(&self, viewer: usize) -> bool {
        if viewer == self.core.player_slot() {
            self.view.looking_back(&self.core)
        } else {
            self.view.seat_looking_back(&self.core, viewer)
        }
    }

    /// The markers `viewer`'s look-back HUD draws: every other active craft behind it on the
    /// lap and in front of its camera. Empty while it does not look back.
    pub(super) fn rear_markers_for(&self, viewer: usize) -> Vec<RearMarker> {
        if !self.looks_back_from(viewer) {
            return Vec::new();
        }
        // Where looking back takes the HUD off the original draws no marker: ours are the
        // player's switch, against the computer alone. Several people keep the name tags.
        if self.view.look_back_hides_hud
            && (!self.core.single_player() || !self.view.huds[viewer].rear_markers_on)
        {
            return Vec::new();
        }
        let screen = self.sight_screen_of(viewer);
        let drawing = self.view.extra_viewpoint();
        if viewer == self.core.player_slot() {
            self.view.reset_viewpoint();
        } else {
            self.view.set_viewpoint(&self.core, viewer);
        }
        let world = &self.core.sim.world;
        let length = self
            .core
            .sim
            .course
            .as_deref()
            .map(oag_race::Course::length);
        let own = world.ships[viewer].standing.progress;
        let markers: Vec<RearMarker> = (0..usize::from(world.ship_count))
            .filter(|&target| target != viewer && world.ships[target].active)
            .filter(|&target| behind(own, world.ships[target].standing.progress, length))
            .filter_map(|target| {
                let body = self.view.body_between(&self.core, target);
                let projected = self.view.project_for_sight(
                    &self.core,
                    body.position,
                    screen,
                    FADE_DISTANCE,
                )?;
                Some(RearMarker {
                    slot: target,
                    screen: projected.screen,
                    distance: projected.distance,
                    armed: world.ships[target].pickup.weapon.is_some(),
                })
            })
            .collect();
        match drawing {
            Some(extra) => self.view.set_viewpoint(&self.core, extra),
            None => self.view.reset_viewpoint(),
        }
        markers
    }
}
