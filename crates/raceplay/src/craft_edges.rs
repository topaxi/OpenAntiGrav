//! The edges of a craft's destruction, as rules: wrecked, out of the race, the big blast, and
//! whether the wreck is gone. What each one draws or sounds is the caller's
//! (`craft_flash` on the desktop); the timings are `Ship_SetState`'s and
//! `Ship_UpdateDestroyed`'s, see that module's head.

use oag_gameplay::MAX_SHIPS;
use oag_physics::CraftState;
use oag_title::destroyed::{BlastAt, WreckFrom};

use crate::RaceSim;

/// Which of a craft's two models is the live one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Live {
    Hull,
    Wreck,
}

/// The model a craft in `state` draws, for a craft that has a wreck.
///
/// State 4 keeps the hull (`Ship_SetState` case 4 never calls
/// `Ship_SelectWreckModel`); case 5 is the one caller that does.
fn live_model(state: CraftState) -> Live {
    match state {
        CraftState::Racing | CraftState::Destroyed => Live::Hull,
        CraftState::Eliminated => Live::Wreck,
    }
}

/// [`live_model`] on a title whose wreck is selected at `from`: HD's `Ship_SetState` case 4
/// calls `Ship_SelectWreckModel` (`docs/ghidra/functions/ps3-hdfury-eu/ship-destroy.md`, row 1),
/// so its wreck is live through the explosion.
#[must_use]
pub fn live_model_for(state: CraftState, from: WreckFrom) -> Live {
    match (state, from) {
        (CraftState::Destroyed, WreckFrom::Explosion) => Live::Wreck,
        _ => live_model(state),
    }
}

/// Whether `slot` shows its wreck: the craft is in the race, out of it, and has a wreck
/// (`present`) to show. A craft with none keeps its hull.
#[must_use]
pub fn wrecked(present: bool, sim: &RaceSim, slot: usize) -> bool {
    present
        && sim.world.ships[slot].in_world()
        && live_model_for(
            sim.world.ships[slot].physics.craft_state,
            sim.destroyed.wreck_from,
        ) == Live::Wreck
}

/// What is still drawn around a craft's model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dressing {
    /// The engine flare. A wreck shows none on a running original (`scene::wreck`).
    pub flare: bool,
    /// The trail ribbon, which a wreck keeps.
    pub ribbon: bool,
    /// The shield's shell, when the shield is up.
    pub shield: bool,
    /// The air brake flaps, which a wreck model has none of.
    pub flaps: bool,
}

/// The [`Dressing`] of `slot`, which has a wreck to show when `present`.
#[must_use]
pub fn dressing(present: bool, sim: &RaceSim, slot: usize) -> Dressing {
    let here = sim.world.ships[slot].in_world();
    let whole = here && !wrecked(present, sim, slot);
    Dressing {
        flare: whole,
        ribbon: here,
        shield: here,
        flaps: whole,
    }
}

/// What a port draws for a craft.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CraftModel {
    Hull,
    Wreck,
    /// The wreck the big blast squashed: nothing.
    Gone,
}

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

#[cfg(test)]
mod tests {
    use super::*;

    /// The hull is the live model until the craft is `Eliminated`, which is
    /// `Ship_SetState`'s case 5 - the one caller of `Ship_SelectWreckModel`.
    #[test]
    fn the_wreck_is_live_from_state_5_and_not_before() {
        assert_eq!(live_model(CraftState::Racing), Live::Hull);
        assert_eq!(live_model(CraftState::Destroyed), Live::Hull);
        assert_eq!(live_model(CraftState::Eliminated), Live::Wreck);
    }

    /// HD's wreck is live from state 4; Pulse's is not.
    #[test]
    fn hds_wreck_is_live_from_state_4_and_pulses_is_not() {
        for (from, destroyed) in [
            (WreckFrom::Explosion, Live::Wreck),
            (WreckFrom::OutOfRace, Live::Hull),
        ] {
            assert_eq!(live_model_for(CraftState::Racing, from), Live::Hull);
            assert_eq!(live_model_for(CraftState::Destroyed, from), destroyed);
            assert_eq!(live_model_for(CraftState::Eliminated, from), Live::Wreck);
        }
    }
}
