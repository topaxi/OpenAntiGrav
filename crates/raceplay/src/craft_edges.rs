//! The edges of a craft's destruction, as rules: wrecked, out of the race, the big blast, and
//! whether the wreck is gone. What each one draws or sounds is the caller's
//! (`craft_flash` on the desktop); the timings are `Ship_SetState`'s and
//! `Ship_UpdateDestroyed`'s, see that module's head.

use oag_gameplay::MAX_SHIPS;
use oag_physics::CraftState;
use oag_title::destroyed::BlastAt;

use crate::RaceSim;

/// Seconds from the state 5 edge to the big explosion: `Ship_SetState` case
/// 5 writes `1.5` to the state timer and `Ship_UpdateDestroyed` counts it down.
pub const BLOWUP_DELAY: f32 = super::eliminator::DESTROYED_DWELL;

/// What one slot did on a tick.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Edges {
    /// The entry to state 4: the craft was wrecked.
    pub wrecked: bool,
    /// The state 4 to 5 edge: the explosion has ended and the craft is out.
    pub out_of_race: bool,
    /// The big explosion's timer ran out ([`BLOWUP_DELAY`] after `out_of_race`, where the title
    /// times it that way).
    pub blew_up: bool,
}

/// Per-craft edge state, stepped once a tick per slot.
#[derive(Debug, Clone, Default)]
pub struct CraftEdges {
    previous: [CraftState; MAX_SHIPS],
    /// Seconds left before the big explosion.
    blowup: [Option<f32>; MAX_SHIPS],
    /// Whether each craft's wreck has been squashed by the big blast and is no longer drawn
    /// (`DestroyedCraft::wreck_hidden_at_blast`). Beside the blast's own timer, so a world that
    /// stands still under the results (a Zone wreck) hides it on the same tick.
    wreck_gone: [bool; MAX_SHIPS],
}

impl CraftEdges {
    /// One tick of `slot`, after the destroyed-craft pass has settled its state.
    pub fn step(&mut self, sim: &RaceSim, slot: usize) -> Edges {
        let mut edges = Edges::default();
        let state = sim.world.ships[slot].physics.craft_state;
        let was = std::mem::replace(&mut self.previous[slot], state);
        if state != CraftState::Eliminated {
            self.wreck_gone[slot] = false;
        }
        // A Zone craft throws no blast, plume, node sparks, wash or shake: its end is the
        // shell and the debris (`zone-destroy.md`, row Z3).
        if sim.zone_end().is_some() {
            return edges;
        }
        edges.wrecked = was != CraftState::Destroyed && state == CraftState::Destroyed;
        edges.out_of_race = was == CraftState::Destroyed && state == CraftState::Eliminated;
        if edges.out_of_race && sim.destroyed.blast_at == BlastAt::DwellEnd {
            self.blowup[slot] = Some(BLOWUP_DELAY);
        }
        if let Some(left) = &mut self.blowup[slot] {
            // The edge tick's own `dt` is not counted: the timer is armed
            // by the case-5 write, and the first subtraction is next frame's.
            if !edges.out_of_race {
                *left -= sim.dt;
            }
            if *left <= 0.0 {
                self.blowup[slot] = None;
                self.wreck_gone[slot] = sim.destroyed.wreck_hidden_at_blast;
                edges.blew_up = true;
            }
        }
        edges
    }

    /// Whether `slot`'s wreck has been squashed by the big blast: its matrix is scaled `1e-4`
    /// and state 6 never rewrites it (Pulse `0x08841e50`, Pure `0x089233f0`,
    /// `docs/ghidra/functions/psp-pure-usa/ship-destroy.md`, row 22), so it is not drawn.
    #[must_use]
    pub fn wreck_gone(&self, slot: usize) -> bool {
        self.wreck_gone[slot]
    }
}
