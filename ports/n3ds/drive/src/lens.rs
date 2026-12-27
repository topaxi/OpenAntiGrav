//! What the GRAPHICS rows do to a race's camera: the field of view, the boost's kick and whose
//! far chase camera flies. A picture's own state; the race never reads it.

use oag_display::display::{BoostFovKick, ChaseCamera, Fov};
use oag_raceplay::front::options::Graphics;

#[derive(Clone, Copy, Default)]
pub struct Lens {
    fov: Fov,
    chase: ChaseCamera,
    boost: BoostFovKick,
    /// The kick's level, `0..=1` (`oag_raceplay::step_boost_kick`).
    level: f32,
}

impl Lens {
    /// Takes the rows that apply to a race already running.
    pub fn follow(&mut self, graphics: &Graphics, title: &oag_title::Title) {
        self.fov = graphics.fov;
        self.chase = graphics
            .chase_camera
            .flown(title.looks.sinking_chase_camera.applies_everywhere());
    }

    /// Takes the rows a race reads once, as it loads.
    pub fn load(&mut self, graphics: &Graphics, title: &oag_title::Title) {
        self.follow(graphics, title);
        self.boost = graphics.boost_fov_kick;
        self.level = 0.0;
    }

    /// One tick of the kick, `boosting` while a pad's own timer runs.
    pub fn step(&mut self, boosting: bool, dt: f32) {
        if self.boost != BoostFovKick::OFF {
            self.level = oag_raceplay::step_boost_kick(self.level, boosting, dt);
        }
    }

    /// The vertical field of view `authored` (radians) as the player set it, widened by the
    /// boost.
    #[must_use]
    pub fn widen(&self, authored: f32) -> f32 {
        oag_raceplay::boost_kicked_fov(self.fov.apply(authored), self.level, self.boost.gain())
    }

    /// Whose far chase camera flies.
    #[must_use]
    pub fn chase_camera(&self) -> ChaseCamera {
        self.chase
    }
}
