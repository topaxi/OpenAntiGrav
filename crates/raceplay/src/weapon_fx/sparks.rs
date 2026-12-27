//! The hit and contact sparks riding a craft's `Ship Collision Fx` locators, for the desktop's
//! view and a port alike. Which locators fire is the race's (`crate::contact_gates`);
//! `crate::hit_sparks` carries the evidence.

use oag_core::math::Vec3;
use oag_fx::psys;
use oag_mesh::locators::SparkAnchor;
use oag_title::Trigger;

use crate::SimRace;
use crate::handles::EffectHandles;
use crate::hull_pose::model_matrix_of;

/// The severity every hit spark plays at: `ShipCollisionFx_Trigger`'s
/// `intensity * 2.0 + 0.4` at the hardcoded intensity `1.0`.
pub const HIT_SPARK_SEVERITY: f32 = oag_fx::sparks::SEVERITY_SLOPE + oag_fx::sparks::SEVERITY_FLOOR;

/// The scale `ShipCollisionFx_Trigger` spawns a contact spark at: `intensity * 2 + 0.4` for the
/// damaged variant only; the no-damage spark spawns without it, at the file's own scale `1.0`
/// (`docs/ghidra/functions/psp-pulse-usa/contact-response.md`, "`ShipCollisionFx_Trigger`",
/// point 3).
pub(crate) fn spark_severity(damaged: bool, impulse: f32) -> f32 {
    if damaged {
        oag_fx::sparks::severity(impulse)
    } else {
        1.0
    }
}

/// One spark riding its locator.
#[derive(Debug, Clone, Copy)]
struct Riding {
    slot: usize,
    node: usize,
    playing: psys::Playing,
}

/// The instances riding the hulls.
#[derive(Debug, Clone, Default)]
pub(crate) struct Sparks {
    /// Model-space locators per slot; empty on a title whose weapon-hit path is not read.
    pub(crate) anchors: Vec<Vec<SparkAnchor>>,
    riding: Vec<Riding>,
    /// How many have started, ever - for tests.
    #[cfg_attr(
        not(feature = "view"),
        allow(dead_code, reason = "read by the desktop's test accessors")
    )]
    pub(crate) started: u32,
}

impl Sparks {
    pub(crate) fn new(anchors: Vec<Vec<SparkAnchor>>) -> Self {
        Self {
            anchors,
            ..Self::default()
        }
    }

    /// The spark at `slot`'s locator `node`, played on `stage` and ridden from then on: nothing
    /// where the title's effect did not load, or the slot has no such locator.
    pub(crate) fn draw(
        &mut self,
        stage: &mut psys::Stage,
        handles: &EffectHandles,
        core: &SimRace,
        (slot, node): (usize, usize),
        trigger: Trigger,
        severity: f32,
    ) {
        let Some(effect) = handles.get(trigger).cloned() else {
            return;
        };
        let Some(&anchor) = self.anchors.get(slot).and_then(|nodes| nodes.get(node)) else {
            return;
        };
        let model = model_matrix_of(&core.sim.world.ships[slot]);
        let at = model.transform_point3(anchor.position);
        let up = model.transform_vector3(anchor.up).normalize_or(Vec3::Y);
        let Some(playing) = stage.play_riding(&effect, at, severity) else {
            return;
        };
        stage.orient(playing, up);
        self.riding.push(Riding {
            slot,
            node,
            playing,
        });
        self.started += 1;
    }

    /// Keeps every emitting spark on its locator, letting go once it stops emitting. Before
    /// `Stage::advance`, like the absorb bursts.
    pub(crate) fn advance(&mut self, stage: &mut psys::Stage, core: &SimRace) {
        let anchors = &self.anchors;
        self.riding.retain(|spark| {
            let ship = &core.sim.world.ships[spark.slot];
            if !ship.in_world() || !stage.is_emitting(spark.playing) {
                stage.detach(spark.playing);
                return false;
            }
            let anchor = anchors[spark.slot][spark.node];
            let model = model_matrix_of(ship);
            stage.follow(spark.playing, model.transform_point3(anchor.position));
            stage.orient(
                spark.playing,
                model.transform_vector3(anchor.up).normalize_or(Vec3::Y),
            );
            true
        });
    }

    /// How many sparks are still riding their locator.
    #[cfg(all(test, feature = "view"))]
    pub(crate) fn riding_len(&self) -> usize {
        self.riding.len()
    }
}
