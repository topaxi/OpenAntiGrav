//! Wipeout HD's LeachBeam strip in a race: every craft's anchor trail,
//! recorded each tick, and the strip built from the target's trail while a
//! locked beam lives. The law is `oag_fx::leach_strip`'s; this is the
//! ownership and the assets.
//!
//! Render-side state like the Rocket smoke's: nothing here reaches
//! [`oag_gameplay::World`] or a state hash. Only a title whose
//! [`RibbonTextures`](crate::rocket_smoke::RibbonTextures) carry
//! [`LeachStripAssets`] draws it, today HD alone - see
//! `oag_title::weapons::WeaponModels::leach_strip`. Where it draws, Pulse's own
//! ribbon does not.

use crate::RaceSim;
#[cfg(feature = "view")]
use crate::RaceView;
#[cfg(feature = "view")]
use crate::SimRace;
use oag_core::math::{Mat4, Vec3};
use oag_fx::exhaust::FlareTexture;
use oag_fx::leach_strip::{self as law, AnchorTrail, Phase};
use oag_gameplay::MAX_SHIPS;
use oag_mesh::mesh::GpuVertex;
use oag_title::weapons::WeaponModels;
use oag_weapons::projectile::leach_beam::Kind;

use crate::Race;

/// Vertices the strip's buffer holds: a full 299-sample path, three fins.
pub const VERTICES: usize = (law::RING - 2)
    * oag_fx::rocket_smoke::FINS
    * 6
    * oag_weapons::projectile::leach_beam::POOL_SIZE;

/// What the strip draws with: unit 1's glow and unit 0's noise.
#[derive(Debug, Clone)]
pub struct LeachStripAssets {
    pub glow: FlareTexture,
    pub noise: FlareTexture,
    /// [`oag_title::weapons::LeachStrip::alpha_gain`].
    pub alpha_gain: Option<f32>,
}

/// Reads the title's [`WeaponModels::leach_strip`] textures, reporting what it
/// found or why nothing draws.
pub(crate) fn load(
    archives: &mut oag_assets::Archives,
    models: &WeaponModels,
    report: &mut Vec<String>,
) -> Option<LeachStripAssets> {
    let strip = models.leach_strip?;
    let platform = archives.layout.platform;
    let mut read = |name: &str| {
        archives
            .read_name(name)
            .ok()
            .and_then(|blob| crate::load::magstrip_wake::decode(&blob, platform))
    };
    let (Some(glow), Some(noise)) = (read(strip.glow), read(strip.noise)) else {
        report.push(format!(
            "leach strip: {} or {} missing or unreadable - Pulse's beam ribbon draws instead",
            strip.glow, strip.noise
        ));
        return None;
    };
    report.push(format!(
        "leach strip: glow {} {}x{}, noise {} {}x{}",
        strip.glow, glow.width, glow.height, strip.noise, noise.width, noise.height
    ));
    Some(LeachStripAssets {
        glow,
        noise,
        alpha_gain: strip.alpha_gain,
    })
}

/// Every craft's trail, the hull locators the anchors are taken from, and the
/// wobble's three phases.
#[derive(Debug, Clone)]
pub(super) struct Strip {
    anchors: [Option<Mat4>; MAX_SHIPS],
    trails: Vec<AnchorTrail>,
    phases: [f32; 3],
    /// A path read off the original (`--leach-path`): drawn as it is in place
    /// of the walk, the bend and the wobble. A verification aid only.
    path: Option<Vec<Vec3>>,
}

impl Strip {
    pub(super) fn new(anchors: [Option<Mat4>; MAX_SHIPS]) -> Self {
        Self {
            anchors,
            trails: (0..MAX_SHIPS).map(|_| AnchorTrail::new()).collect(),
            phases: [0.0; 3],
            path: None,
        }
    }
}

impl Race {
    /// Whether this race draws HD's strip instead of Pulse's ribbon.
    #[must_use]
    pub(crate) fn has_leach_strip(&self) -> bool {
        self.view.leach_strip.is_some()
    }

    /// Draws the live beam along `samples` (the walked end first, as the
    /// original's strip stores them at `+0x150`) instead of the path this race
    /// would walk: a verification aid (`--leach-path`) that puts the original's
    /// own dumped path under this renderer's nodes, fins and material, so a
    /// matched frame isolates the draw. `false` when the title has no strip.
    pub fn force_leach_path(&mut self, samples: Vec<Vec3>) -> bool {
        match self.view.leach_strip.as_mut() {
            Some(strip) => {
                strip.path = Some(samples);
                true
            }
            None => false,
        }
    }
}

impl RaceSim {
    /// The craft's progress along the course, unwrapped across laps: **this
    /// engine's equivalent** of the original's 0..1 lap fraction with a lap fix
    /// (`craft + 0x7020`), the same ordering.
    fn leach_progress(&self, slot: usize) -> f32 {
        let standing = &self.world.ships[slot].standing;
        standing.lap.saturating_sub(1) as f32 * self.leach_course_length()
            + standing.progress.unwrap_or(0.0)
    }
}

impl RaceSim {
    /// The beams the strip draws: locked and not broken, in pool order.
    fn leach_beams_live(&self) -> impl Iterator<Item = oag_weapons::projectile::leach_beam::Beam> {
        self.world
            .leach_beams_iter()
            .copied()
            .filter(|beam| beam.kind == Kind::Locked && beam.disconnected_at.is_none())
    }
}

impl Race {
    /// The strip's triangle list for this frame, empty while there is no
    /// live beam, while the ball still flies, or once the link broke (HD draws
    /// states 3 and 4 only: no linger fade).
    ///
    /// The path is walked on the trail of whichever of the two craft is
    /// **ahead** (`0x001179c8` swaps the pair by the sign of a progress
    /// difference), back to the other's progress.
    #[must_use]
    pub(crate) fn leach_strip_vertices(&self) -> Vec<GpuVertex> {
        let Some(strip) = &self.view.leach_strip else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for beam in self.core.sim.leach_beams_live() {
            let Some((reveal, window)) = Phase::at(beam.age).reveal() else {
                continue;
            };
            let nodes = match &strip.path {
                Some(path) => law::nodes(&RaceSim::path_records(path), reveal, window),
                None => self.walked_nodes(strip, beam, reveal, window),
            };
            law::extend_vertices(&mut out, &nodes);
        }
        out
    }
}

impl RaceSim {
    /// A forced path as records: only the positions reach the nodes.
    fn path_records(path: &[Vec3]) -> Vec<law::Record> {
        path.iter()
            .map(|&anchor| law::Record {
                anchor,
                progress: 0.0,
                row0: Vec3::ZERO,
                row1: Vec3::ZERO,
            })
            .collect()
    }
}

impl Race {
    /// The race's own path: walk, bend and wobble, then the nodes.
    fn walked_nodes(
        &self,
        strip: &Strip,
        beam: oag_weapons::projectile::leach_beam::Beam,
        reveal: f32,
        window: f32,
    ) -> Vec<law::Node> {
        law::nodes(&self.walked_path(strip, beam).samples, reveal, window)
    }

    /// `BeamPath_Rebuild`: the walk on the trail of whichever craft is ahead,
    /// the bend, the length table the bend leaves, then the wobble.
    fn walked_path(
        &self,
        strip: &Strip,
        beam: oag_weapons::projectile::leach_beam::Beam,
    ) -> WalkedPath {
        let (shooter, target) = (usize::from(beam.owner), usize::from(beam.target));
        let (shooter_record, target_record) = (
            self.view.leach_record(&self.core, &strip.anchors, shooter),
            self.view.leach_record(&self.core, &strip.anchors, target),
        );
        let shooter_walked = target_record.progress < shooter_record.progress;
        let (leader, leader_record, trailer_record) = if shooter_walked {
            (shooter, shooter_record, target_record)
        } else {
            (target, target_record, shooter_record)
        };
        let mut samples = law::walk(
            &strip.trails[leader],
            leader_record,
            trailer_record.anchor,
            trailer_record.progress,
        );
        law::bend(&mut samples, trailer_record.anchor);
        let cumulative = law::cumulative(&samples);
        law::wobble(
            &mut samples,
            &strip.phases,
            self.core.sim.leach_course_length(),
        );
        WalkedPath {
            samples,
            cumulative,
            shooter_walked,
        }
    }

    /// Where the LeachBall is `fraction` of the way through its trip on this
    /// beam's drawn strip: `BeamPath_PointAt` (`0x00116308`) on the same path
    /// the strip is drawn along, 0 at the target and 1 at the shooter. `None`
    /// when the title has no strip.
    #[must_use]
    pub(crate) fn leach_ball_on_strip(
        &self,
        beam: oag_weapons::projectile::leach_beam::Beam,
        fraction: f32,
    ) -> Option<Vec3> {
        let strip = self.view.leach_strip.as_ref()?;
        let path = match &strip.path {
            Some(forced) => {
                let samples = RaceSim::path_records(forced);
                WalkedPath {
                    cumulative: law::cumulative(&samples),
                    samples,
                    shooter_walked: self.core.sim.leach_progress(usize::from(beam.owner))
                        > self.core.sim.leach_progress(usize::from(beam.target)),
                }
            }
            None => self.walked_path(strip, beam),
        };
        law::point_at(
            &path.samples,
            &path.cumulative,
            fraction,
            path.shooter_walked,
        )
    }
}

/// A beam's path as `BeamPath_Rebuild` leaves it: the wobbled samples, walked
/// end first, the length table taken before the wobble, and whether the walked
/// craft is the shooter.
struct WalkedPath {
    samples: Vec<law::Record>,
    cumulative: Vec<f32>,
    shooter_walked: bool,
}

#[cfg(test)]
mod tests;

#[cfg(feature = "view")]
impl RaceView {
    /// `LeachTrail_RecordAnchor`, every tick, every craft; and the wobble's
    /// phases, which step once a tick while a beam lives and **carry over to the
    /// next beam**: read live: the original's phases
    /// start at 0 with the race, stand still between beams and go on from where
    /// the last beam left them (0.133 at one fire, then 0.15, 0.583, 0.917
    /// through states 2, 3 and 4), never reset at a fire.
    pub(crate) fn advance_leach_strip(&mut self, core: &SimRace) {
        let Some(mut strip) = self.leach_strip.take() else {
            return;
        };
        for slot in 0..usize::from(core.sim.world.ship_count).min(MAX_SHIPS) {
            if !core.sim.ship_active(slot) {
                continue;
            }
            let record = self.leach_record(core, &strip.anchors, slot);
            strip.trails[slot].record(record);
        }
        // One set of phases for the whole race, stepped once a tick while any beam
        // lives (chosen: the original has one beam to read them off).
        if core.sim.leach_beams_live().next().is_some() {
            law::advance_wobble(&mut strip.phases);
        }
        self.leach_strip = Some(strip);
    }
}

#[cfg(feature = "view")]
impl RaceView {
    /// The craft's anchor this tick: its `arc_anchor_point` node's position
    /// pushed [`law::ANCHOR_OFFSET`] along the node's row 1, unnormalised: the
    /// model matrix carries the craft scale, as the original's world matrix
    /// does (row length 0.75, read live). A hull with no
    /// locator takes the body the same way, as the original's own fallback
    /// does (`0x001169f8`).
    fn leach_anchor(
        &self,
        core: &SimRace,
        anchors: &[Option<Mat4>; MAX_SHIPS],
        slot: usize,
    ) -> Vec3 {
        let model = self.ship_model_matrix_of(core, slot);
        match anchors[slot] {
            Some(anchor) => {
                let node = model * anchor;
                law::anchor_point(node.w_axis.truncate(), node.y_axis.truncate())
            }
            // The body's own rows are unit length, unlike a node's scaled ones.
            None => law::anchor_point(
                model.w_axis.truncate(),
                model.y_axis.truncate().normalize_or_zero(),
            ),
        }
    }

    /// The craft's trail record as of now: anchor, progress and the body's
    /// rows 0 and 1 (`+0x1d0`, `+0x1e0`), here the physics body's own axes.
    fn leach_record(
        &self,
        core: &SimRace,
        anchors: &[Option<Mat4>; MAX_SHIPS],
        slot: usize,
    ) -> law::Record {
        let orientation = core.sim.world.ships[slot].physics.body.orientation;
        law::Record {
            anchor: self.leach_anchor(core, anchors, slot),
            progress: core.sim.leach_progress(slot),
            row0: orientation * Vec3::X,
            row1: orientation * Vec3::Y,
        }
    }
}
