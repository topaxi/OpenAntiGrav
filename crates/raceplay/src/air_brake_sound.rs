//! When an air brake sounds, and from which side
//! (`docs/ghidra/functions/psp-pulse-usa/air-brake-sound.md`).
//!
//! `PlayerInput_Update` opens one handle a side on the first frame the side is down in a running
//! race and lets go of it on the first frame it is up. An output only: nothing here is
//! [`crate::RaceSim`]'s, so no hash and no restored state knows of it.

use oag_display::display::CameraView;
use oag_gameplay::{MAX_SHIPS, PlayerInputs};

use crate::{Race, SimRace};

/// Each slot's sides, left then right: the angle a side's handle was opened at, in degrees.
pub(crate) type Sides = [[Option<i32>; 2]; MAX_SHIPS];

/// How far from straight ahead a side's sound is placed, in degrees: the further the camera
/// stands behind the craft, the narrower.
fn spread(view: CameraView, looking_back: bool) -> i32 {
    match view {
        _ if looking_back => 45,
        CameraView::Internal => 45,
        CameraView::Close => 30,
        CameraView::Far => 15,
    }
}

/// One side after a tick: a handle keeps the angle it was opened at, and a side that is down
/// while the race does not run opens one as soon as it does.
fn step(open: Option<i32>, down: bool, running: bool, angle: i32) -> Option<i32> {
    if down {
        open.or(running.then_some(angle))
    } else {
        None
    }
}

impl Race {
    /// Follows the air brakes of everyone heard at this machine, on what they held this tick.
    /// Any pull of an analogue trigger counts as down: the original's is a button.
    pub(crate) fn follow_air_brakes(&mut self, inputs: &PlayerInputs) {
        let gated = oag_race::RaceState::thrust_gated(self.core.sim.world.tick);
        for slot in 0..MAX_SHIPS {
            let world = &self.core.sim.world;
            if gated || !world.person_flown(slot) || !self.core.heard_here(slot) {
                self.core.air_brakes[slot] = [None; 2];
                continue;
            }
            let finished = world.race[slot].finished;
            let running = !finished;
            let controls = oag_gameplay::ship_controls(inputs.get(slot), self.core.sim.scheme);
            let spread = self.air_brake_spread(slot);
            let [left, right] = &mut self.core.air_brakes[slot];
            let held = self.core.pad_brakes[slot].map(|down| finished && down);
            let left_down = controls.airbrake_left > 0.0 || held[0];
            let right_down = controls.airbrake_right > 0.0 || held[1];
            *left = step(*left, left_down, running, 360 - spread);
            *right = step(*right, right_down, running, spread);
        }
    }

    /// What the pads hold under the end screens, whose ticks are stepped without them: a
    /// brake down since before the line sounds on until the person lets go, as the original's
    /// does (`docs/ghidra/functions/psp-pulse-usa/air-brake-sound.md`, "Pause and end screens").
    pub fn note_brakes_under_the_end_screens(&mut self, inputs: &PlayerInputs) {
        for slot in 0..MAX_SHIPS {
            let controls = oag_gameplay::ship_controls(inputs.get(slot), self.core.sim.scheme);
            self.core.pad_brakes[slot] =
                [controls.airbrake_left > 0.0, controls.airbrake_right > 0.0];
        }
    }

    /// [`spread`] of the view `slot`'s person has: a second person at this machine always
    /// flies the far one (`RaceView::viewpoints`).
    fn air_brake_spread(&self, slot: usize) -> i32 {
        #[cfg(feature = "camera")]
        {
            if slot == self.core.player_slot() {
                spread(self.rig().picked(), self.looking_back())
            } else {
                spread(CameraView::Far, self.rig().look_back[slot])
            }
        }
        #[cfg(not(feature = "camera"))]
        {
            let _ = slot;
            spread(CameraView::default(), false)
        }
    }
}

impl SimRace {
    /// The air brakes that sound. None once the world stands still under the end screens, where
    /// no tick is left to let go of one.
    pub(crate) fn sounding_air_brakes(&self) -> Sides {
        if self.stands_still_under_the_end_screens() {
            return Sides::default();
        }
        self.air_brakes
    }

    /// Whether an Autopilot sounds. None once the world stands still under the end screens,
    /// where its timer would never run out.
    pub(crate) fn sounding_autopilot(&self) -> bool {
        !self.stands_still_under_the_end_screens() && self.autopilot_is_active()
    }

    fn stands_still_under_the_end_screens(&self) -> bool {
        self.sim.finished() && !self.runs_on_after_the_end()
    }
}
