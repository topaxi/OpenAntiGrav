//! How this driver's contact push ([`super::Driver::contact_push`]) reaches
//! its aim: through the original's lane ring, not at once.
//!
//! The original adds the push to its lane *target* (`Ai_PlanLane`), and the
//! lane it steers along is the ring filled slot by slot toward that target,
//! rate-limited, 80 slots of `1/4000` lap ahead of the craft
//! (`docs/ghidra/functions/psp-pulse-usa/ai-controls.md`, "`Ai_PlanLane`").
//! So a push changes the steered lane only where the ring is appended, and
//! reaches the craft as it travels toward those slots. This keeps the ring
//! ([`crate::original::Ring`]) and its fill law; the target is the push alone,
//! since this driver chooses its line by its own terms
//! (`docs/gameplay/ai.md`, "The two rules (what keeps the original's craft apart)").

use crate::original::{RING_RATE, Ring};

/// The ring carrying the push, idle until the first push and after
/// [`Self::forget`].
#[derive(Debug, Clone, Copy, Default)]
pub struct ContactLane {
    ring: Ring,
    /// The ring's lateral velocity, lane units a slot (the original's
    /// `driver+0x3b4`).
    velocity: f32,
    /// The line the ring's slots are progress along (`Branching::route`): a
    /// route line's progress is not the ring line's.
    route: u16,
    /// Whether a push has started the ring. An idle ring delivers nothing and
    /// is not hashed, so a race without craft contact is unchanged by it.
    engaged: bool,
}

impl ContactLane {
    /// One tick of the ring, the original's order: drop the slots the craft
    /// has passed (`progress`, its lap fraction on line `route`), then append
    /// toward `push` clamped to the corridor's `[-1, 1]`.
    ///
    /// The first push finds a ring that has planned the line (`0`) its whole
    /// length, so it shows first at the ring's far end. A change of line keeps
    /// the lane under the craft and plans it forward again from there.
    pub fn advance(&mut self, push: f32, progress: f32, route: u16) {
        if !self.engaged {
            if push == 0.0 {
                return;
            }
            self.engaged = true;
            self.route = route;
            self.ring.advance(progress);
            self.ring.level(0.0);
        } else if route != self.route {
            let held = self.ring.head_lane();
            self.route = route;
            self.ring.advance(progress);
            self.ring.level(held);
        } else {
            self.ring.advance(progress);
        }
        self.ring
            .fill_toward(&mut self.velocity, push.clamp(-1.0, 1.0), RING_RATE);
    }

    /// The planned lane at `progress`, the nearest queued slot (`AiLane_At`);
    /// `0` while idle.
    #[must_use]
    pub fn at(&self, progress: f32) -> f32 {
        if self.engaged {
            self.ring.at(progress)
        } else {
            0.0
        }
    }

    /// Back to idle: a craft put back on the track, or flown by another driver.
    pub fn forget(&mut self) {
        *self = Self::default();
    }

    /// The state as words for a state hash, or `None` while idle.
    pub fn words(&self) -> Option<impl Iterator<Item = u32> + '_> {
        self.engaged.then(|| {
            self.ring
                .words()
                .chain([self.velocity.to_bits(), u32::from(self.route)])
        })
    }
}

impl PartialEq for ContactLane {
    /// Bitwise, so the [`super::Driver`] holding it keeps its `Eq`.
    fn eq(&self, other: &Self) -> bool {
        self.engaged == other.engaged
            && self.velocity.to_bits() == other.velocity.to_bits()
            && self.route == other.route
            && self.ring.words().eq(other.ring.words())
    }
}

impl Eq for ContactLane {}
