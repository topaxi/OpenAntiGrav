//! The lock brackets on a console: the desktop's reticle and law ([`oag_race::sight`]) over
//! the port's own camera.

use oag_race::sight::{self, Sight};
use oag_raceplay::{Race, Sighting};

/// The person's reticle, advanced once a tick.
#[derive(Debug)]
pub struct Reticle {
    sight: Sight,
    /// The view depth of the craft the brackets stand on, where they stand on one.
    depth: Option<f32>,
}

impl Reticle {
    #[must_use]
    pub fn new(hud: &oag_hud::Assets) -> Self {
        Self {
            sight: Sighting::of(hud).view_sight(),
            depth: None,
        }
    }

    /// After a tick: the law runs over the camera a picture of this tick draws with.
    pub fn follow(&mut self, race: &Race, fov: oag_display::display::Fov) {
        let [width, height] = self.sight.screen();
        let aspect = width / height;
        let picture = race.camera_picture(fov, aspect);
        let projected =
            oag_mesh::camera::projection(picture.fov, aspect, 1.0, 4000.0) * picture.view;
        let slot = race.core.player_slot();
        let (aim, _) = race
            .core
            .sim
            .follow_sight(slot, &mut self.sight, |world, screen| {
                sight::project(picture.view, projected, world, screen, sight::DRAW_RANGE)
            });
        self.depth = aim.map(|(target, _)| {
            let at = race.core.sim.world.ships[usize::from(target)]
                .physics
                .body
                .position;
            -picture.view.transform_point3(at).z
        });
    }

    #[must_use]
    pub fn sight(&self) -> &Sight {
        &self.sight
    }

    /// How far in front of the camera the marked craft is, for a picture drawn as two eyes.
    /// `None` while the brackets stand on none.
    #[must_use]
    pub fn depth(&self) -> Option<f32> {
        self.depth
    }
}
