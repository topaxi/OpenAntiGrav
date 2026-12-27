//! The running race on a screen in a track file's scenery (`[art.screen]`): what the load found
//! of it, and the director that films it.
//!
//! **A director of its own.** It cuts between the track's cameras by the finish director's law
//! ([`FinishCamera`]) from the race's first tick, and only the screen is drawn from its pose:
//! the player's camera, the simulation, its hash and a replay never see it. The drawing is
//! `scene::big_screen`.

use crate::finish_camera::{FinishCamera, START_TICKS};
use crate::{CameraOverride, RaceView, SimRace};
use oag_core::math::Vec3;
use oag_mesh::camera::destroy::Station;

/// The director's own random stream, apart from the finish camera's: the two do not cut alike.
const SEED: u64 = 0xb165_c2ee;

/// A screen in the track's own scenery.
#[derive(Debug, Clone, PartialEq)]
pub struct Setup {
    /// The track model's texture slot only the screen's mesh reads.
    pub slot: usize,
    /// The middle of the picture.
    pub centre: Vec3,
    /// Out of the picture, towards who looks at it.
    pub normal: Vec3,
    /// The sphere about [`Self::centre`] that holds it.
    pub radius: f32,
    /// The mesh's `v` runs up the picture, as the originals' own meshes have it.
    pub v_up: bool,
}

/// The screen's camera work.
#[derive(Debug, Clone)]
pub(crate) struct Director {
    camera: FinishCamera,
    pose: Option<CameraOverride>,
}

impl Director {
    /// A director over `stations`, `None` where the track has none: the screen then keeps its
    /// advert.
    pub(crate) fn new(stations: &[Station], smoothing: f32, race_seed: u64) -> Option<Self> {
        (!stations.is_empty()).then(|| {
            let mut camera = FinishCamera::new(stations.to_vec(), smoothing, SEED);
            camera.reseed(race_seed ^ SEED);
            Self { camera, pose: None }
        })
    }
}

impl RaceView {
    /// One tick of the screen's director.
    pub(crate) fn advance_big_screen(&mut self, core: &SimRace) {
        let Some(director) = &mut self.big_screen else {
            return;
        };
        let live = core.sim.spectator_subjects();
        director.pose = director
            .camera
            .step(START_TICKS, &live, core.player_slot(), None);
    }

    /// What the screen shows this frame, `None` before the first tick.
    pub(crate) fn big_screen_pose(&self) -> Option<&CameraOverride> {
        self.big_screen.as_ref()?.pose.as_ref()
    }
}
