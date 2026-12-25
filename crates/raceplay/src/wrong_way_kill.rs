//! Which craft face back down the track, and the Eliminator's wrong-way kill.
//!
//! Pulse PSP's entity update `FUN_088418e0` ends (`0x088428a4`-`0x08842924`) with
//!
//! ```c
//! if (mode == 8 || mode == 18)            // Elimination, Multiplayer Elimination
//!     if (dot(node->forward, entity->tangent) < -0.4f) craft->flags |=  0x2000;
//!     else                                              craft->flags &= ~0x2000;
//! ```
//!
//! and the bit zeroes the engine and holds both airbrakes full
//! ([`oag_physics::ShipState::wrong_way_kill`]). In every other mode the block is skipped and
//! nothing else sets the bit. The warning on the HUD reads the same dot at the same threshold
//! (`PlayerStatus_Update`), so both ask [`RaceSim::facing_back`] here
//! (`docs/gameplay/wrong-way.md`).
//!
//! The original sets the bit at the end of a craft's update and the force law reads it in the
//! next; written here at the top of the tick from the same pose, which is the same value.

use oag_core::math::Vec3;
use oag_race::Mode;

use super::RaceSim;

/// `dot(forward, tangent)` below this is facing back (`0xbecccccd`, `0x088428dc`).
pub const WRONG_WAY_DOT: f32 = -0.4;

impl RaceSim {
    /// Writes [`oag_physics::ShipState::wrong_way_kill`] for every craft this tick: set only in
    /// an Eliminator race, on a title that has the law, for a craft facing back down the track.
    pub(super) fn set_wrong_way_kill(&mut self) {
        let armed = self.eliminator_wrong_way_kill && self.world.mode() == Mode::Eliminator;
        for slot in 0..self.world.ships.len() {
            let kill = armed && self.facing_back(slot);
            self.world.ships[slot].physics.wrong_way_kill = kill;
        }
    }

    /// Whether the craft in `slot` points back down the road it is on: the kill's test, the
    /// warning's before its delay, and on HD `craft+0x6ad8`, which turns the race line's marker
    /// (`docs/ghidra/functions/ps3-hdfury-eu/eliminator-flip.md`).
    #[must_use]
    pub fn facing_back(&self, slot: usize) -> bool {
        let forward = self.world.ships[slot].physics.body.forward();
        self.travel_direction(slot)
            .is_some_and(|along| forward.dot(along) < WRONG_WAY_DOT)
    }

    /// The direction of travel of the road the craft in `slot` is on.
    ///
    /// Searched near the place the craft is tracked at, never as the nearest sample of the
    /// whole track: where a circuit passes over or beside itself that sample can belong to a
    /// road that runs the other way (`docs/gameplay/wrong-way.md`, "Which road"). A track with
    /// no closed ring has no tracked place and does take the nearest sample.
    fn travel_direction(&self, slot: usize) -> Option<Vec3> {
        let ship = &self.world.ships[slot];
        let position = ship.physics.body.position;
        match self.course.as_deref() {
            Some(course) => {
                let hint = ship.standing.course_index.map(|index| index as usize);
                course.travel_direction(position, hint)
            }
            None => {
                let (_, sample, _) = self.spline.nearest(position)?;
                Vec3::from_array(sample.tangent).try_normalize()
            }
        }
    }
}
