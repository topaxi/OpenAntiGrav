//! The running race on a screen in a track file's scenery (`[art.screen]`): what the load found
//! of it, and the director that films it.
//!
//! **A director of its own.** It cuts between the track's cameras by the finish director's law
//! ([`FinishCamera`]) from the race's first tick, and only the screen is drawn from its pose:
//! the player's camera, the simulation, its hash and a replay never see it. The drawing is
//! `scene::big_screen`.
//!
//! **Drawn between two ticks like everything it films** ([`crate::between_ticks`]): a camera that
//! moved once a tick would have the craft it is bolted to swing against it on every frame between.

use crate::between_ticks::blend_view;
use crate::finish_camera::{FinishCamera, START_TICKS};
use crate::{CameraOverride, RaceView, SimRace};
use oag_core::math::{Mat4, Vec3};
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
    shot: Option<Shot>,
    /// [`Self::shot`] before the latest tick path.
    previous: Option<Shot>,
}

/// One tick's camera, and the director's count of cuts at it.
#[derive(Debug, Clone, Copy)]
struct Shot {
    pose: CameraOverride,
    cuts: u32,
}

/// The camera a frame's picture is taken from.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Lens {
    pub(crate) view: Mat4,
    /// The vertical field in degrees, `None` for the circuit's own.
    pub(crate) fov_deg: Option<f32>,
}

impl Director {
    /// A director over `stations`, `None` where the track has none: the screen then keeps its
    /// advert.
    pub(crate) fn new(stations: &[Station], smoothing: f32, race_seed: u64) -> Option<Self> {
        (!stations.is_empty()).then(|| {
            let mut camera = FinishCamera::new(stations.to_vec(), smoothing, SEED);
            camera.reseed(race_seed ^ SEED);
            Self {
                camera,
                shot: None,
                previous: None,
            }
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
        let pose = director
            .camera
            .step(START_TICKS, &live, core.player_slot(), None);
        director.shot = pose.map(|pose| Shot {
            pose,
            cuts: director.camera.cuts(),
        });
    }

    /// Keeps the screen's camera as the previous tick's: part of [`Self::capture_poses`], so a
    /// tick path that does not move the director leaves its picture still.
    pub(crate) fn keep_big_screen_shot(&mut self) {
        if let Some(director) = &mut self.big_screen {
            director.previous = director.shot;
        }
    }

    /// What the screen shows at the draw alpha, `None` before the first tick. The latest tick's
    /// own camera outside a draw and across a cut.
    pub(crate) fn big_screen_lens(&self) -> Option<Lens> {
        let director = self.big_screen.as_ref()?;
        let shot = director.shot?;
        let lens = Lens {
            view: shot.pose.view(),
            fov_deg: shot.pose.fov_deg,
        };
        let alpha = self.draw_alpha();
        let from = director.previous.filter(|from| from.cuts == shot.cuts);
        let Some(from) = from.filter(|_| alpha < 1.0 && self.has_previous_poses()) else {
            return Some(lens);
        };
        Some(Lens {
            view: blend_view(from.pose.view(), lens.view, alpha),
            fov_deg: match (from.pose.fov_deg, lens.fov_deg) {
                (Some(from), Some(to)) => Some(from + (to - from) * alpha),
                _ => lens.fov_deg,
            },
        })
    }
}

#[cfg(test)]
mod tests;
