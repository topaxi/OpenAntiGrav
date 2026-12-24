//! A seat's wall-contact effects: the collision sparks ([`crate::wall_sparks`]) and the
//! camera shake a hit arms.
//!
//! One [`ContactFx`] per seat that has its own view. The player's lives in
//! [`RaceView::contact`](super::view::RaceView::contact); in a split screen or a multi-window
//! race, every other person's seat has one beside its chase camera
//! ([`Viewpoints`](super::viewpoint::Viewpoints)), stepped by the same
//! [`ContactFx::advance`] from that seat's own craft and wall contact, so a second, third or
//! fourth local person sees sparks at their own craft and shakes on their own camera.

use super::*;
use crate::handles::EffectHandles;
use crate::wall_sparks::{Struck, Touch, WallSpark};

/// The effects one seat's wall hits raise.
#[derive(Debug, Clone)]
pub(super) struct ContactFx {
    /// The seat's camera shake, armed by a hard wall hit. Render-only, for
    /// the same reason [`RaceView::camera`] is - see
    /// `oag_render::camera::shake`'s module doc comment for what is confirmed
    /// against the original and what this module chose on its own.
    pub(super) shake: oag_render::camera::shake::Shake,
    /// The shake's phase draw, deliberately **not** `world.rng` - see
    /// [`RaceView::exhaust`].
    pub(super) shake_rng: Rng,
    /// The seat's collision sparks.
    pub(super) wall: WallSpark,
}

impl ContactFx {
    /// A seat that has not been hit.
    pub(super) fn new() -> Self {
        Self {
            shake: oag_render::camera::shake::Shake::new(),
            shake_rng: Rng::new(SHAKE_SEED),
            wall: WallSpark::new(),
        }
    }

    /// The collision sparks and the shake a hit arms, for the seat's wall contact this tick.
    /// Everything [`Race::tick`] draws on a wall contact, in one place so
    /// [`Race::tick_sim_only`] can skip it whole. The contact sounds and the shield edge are
    /// not here: they are cues, raised by the tick.
    pub(super) fn advance(
        &mut self,
        handles: &EffectHandles,
        collision_fx: &[oag_mesh::locators::SparkAnchor],
        ship: &Ship,
        model_matrix: Mat4,
        dt: f32,
        touch: Touch,
    ) {
        let struck = self.wall.advance(
            handles
                .get(Trigger::CollisionSpark)
                .map(std::sync::Arc::as_ref),
            collision_fx,
            ship,
            model_matrix,
            dt,
            touch,
        );
        // `mode = 3` (ahead) vs `mode = 1` (elsewhere) is a dot product of the contact
        // point against the craft's forward, exactly as
        // `docs/ghidra/functions/ps2-pulse-eu/collision-shake.md` records it.
        //
        // Armed on the same cooldown gate as the spark burst rather than every tick a
        // contact is live: the original re-arms once per collision-function call on a fresh
        // contact, which this project's own contact evaluation does not expose as a
        // separate edge, and pairing the shake's cadence with the visible spark burst is the
        // natural substitute.
        if let Some(Struck { ahead, severity }) = struck {
            let side = if ahead {
                oag_render::camera::shake::Side::Ahead
            } else {
                oag_render::camera::shake::Side::Elsewhere
            };
            self.shake.arm(severity, side, &mut self.shake_rng);
        }
    }
}
