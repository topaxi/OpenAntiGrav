//! What the drawn airbrake flaps do: held fully out on the grid, folded from GO, and after
//! that following the airbrakes of a craft a person flies (`docs/physics/grid-state.md`,
//! "The flaps on the grid"). A law over the simulation with no picture in it, so a renderer
//! of its own moves its flaps by the same one.
//!
//! Levels are on the airbrake's own `0..=100` scale, left then right; a flap's angle is
//! `AirbrakeGraphics::amount * level / 100`.

use oag_gameplay::{AirbrakeGraphics, MAX_SHIPS};

use crate::{GRID_FLAP_LEVEL, SimRace};

/// What the grid does to the drawn flaps at a race tick: [`Grid`](Self::Grid) holds them out,
/// the [`Fold`](Self::Fold) after GO takes them down at the hull's `down_speed`, and in the
/// [`Race`](Self::Race) after it they follow the airbrakes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlapPhase {
    Grid,
    Fold,
    Race,
}

/// The phase at race tick `tick` (a `World::tick`).
#[must_use]
pub fn phase(core: &SimRace, graphics: &AirbrakeGraphics, tick: u64) -> FlapPhase {
    if oag_race::RaceState::thrust_gated(tick) {
        return FlapPhase::Grid;
    }
    let step = graphics.down_speed * core.sim.dt;
    let since_go = tick - (oag_race::COUNTDOWN_TICKS - 1);
    if step > 0.0 && (since_go as f32) * step < GRID_FLAP_LEVEL {
        FlapPhase::Fold
    } else {
        FlapPhase::Race
    }
}

/// The levels `slot`'s flaps chase: its airbrakes for a craft a person flies, zero for every
/// other, so a seat handed to the AI does not keep its last deflection.
#[must_use]
pub fn targets(core: &SimRace, slot: usize) -> [f32; 2] {
    let ship = &core.sim.world.ships[slot].physics;
    let flown = core.sim.world.person_flown(slot);
    [ship.airbrake_left, ship.airbrake_right]
        .map(|level| if flown { level } else { 0.0 }.clamp(0.0, 100.0))
}

/// One tick of every craft's flaps, from the levels of the tick before.
pub fn advance(
    core: &SimRace,
    graphics: &AirbrakeGraphics,
    phase: FlapPhase,
    levels: &mut [[f32; 2]; MAX_SHIPS],
) {
    for (slot, levels) in levels.iter_mut().enumerate() {
        // The grid state forces both flaps fully out, every craft, whoever flies it.
        // Written, not chased, so the first tick already draws them full; once the state
        // ends the chase below folds them back at `down_speed`. The state is the countdown
        // clock's, as `ShipState::on_grid` is (`Race::tick` writes it from `tick + 1` before
        // the tick that has since advanced `world.tick`), so a craft rebuilt mid-countdown
        // by a rescue keeps them out.
        if phase == FlapPhase::Grid {
            *levels = [GRID_FLAP_LEVEL; 2];
            continue;
        }
        for (flap, target) in levels.iter_mut().zip(targets(core, slot)) {
            let (rate, rising) = if target > *flap {
                (graphics.up_speed, true)
            } else {
                (graphics.down_speed, false)
            };
            let step = rate * core.sim.dt;
            *flap = if rising {
                (*flap + step).min(target)
            } else {
                (*flap - step).max(target)
            };
        }
    }
}
