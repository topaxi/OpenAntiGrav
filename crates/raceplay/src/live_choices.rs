//! The rows a player may change while a race is held, handed to that race as it goes on: the
//! one route from a settings row to a running race, for the desktop and both consoles
//! (`docs/ui/pause-menu.md`, "Rows that take effect as the race goes on").

use oag_display::display::{CameraView, ChaseCamera, Fov};
use oag_gameplay::ControlScheme;
use oag_physics::pilot_assist::Level;

use crate::{Race, RaceSim};

impl RaceSim {
    /// Which scheme this race is being driven with.
    #[must_use]
    pub fn control_scheme(&self) -> ControlScheme {
        self.scheme
    }
}

/// What the player's rows hold now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LiveChoices {
    /// SIDESHIFT: how a sideshift and the airbrakes are asked for.
    pub scheme: ControlScheme,
    /// PILOT ASSIST, for every person-flown seat.
    pub pilot_assist: Level,
    /// CAMERA VIEW.
    pub camera_view: CameraView,
    /// CHASE CAMERA, as picked; the title decides what it flies.
    pub chase_camera: ChaseCamera,
    /// The field of view the lock-on sights project through.
    pub fov: Fov,
    /// Whether the race belongs to a network room, which fixes the rows that change the
    /// simulation: only the ones that change the picture are taken.
    pub in_room: bool,
}

impl Race {
    /// Puts the race on `choices`. Only what differs from the race's own changes anything, so a
    /// race nobody touched keeps its state hash; a changed simulation row is recorded as a
    /// replay event.
    pub fn take_live_choices(&mut self, choices: &LiveChoices, title: &oag_title::Title) {
        self.set_camera_view(choices.camera_view);
        let offered = title.looks.sinking_chase_camera.applies_everywhere();
        self.set_chase_camera(choices.chase_camera.flown(offered));
        // Only the desktop's build draws lock-on sights.
        #[cfg(feature = "view")]
        self.set_sight_fov(choices.fov);
        if choices.in_room {
            return;
        }
        if self.core.sim.control_scheme() != choices.scheme {
            self.change_control_scheme(choices.scheme);
        }
        if self.core.sim.pilot_assist_level() != choices.pilot_assist {
            self.change_pilot_assist(choices.pilot_assist);
        }
    }
}
