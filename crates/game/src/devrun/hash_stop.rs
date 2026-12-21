//! `--hash-at-tick N`: a session's own race stepped to tick `N`, its state hash printed and
//! the run ended, so the window's path can be compared by hash with a headless run
//! (`docs/tools/oag-game.md`, "Proving the window by hash").
//!
//! While it is armed the race's input comes from `--hold`, `--press` and `--input-script`,
//! through the same [`HeldButtons`] a headless run uses, and the devices are ignored.

use log::error;
use oag_gameplay::PlayerInputs;
use oag_raceplay::{HeldButtons, Race};

/// The state of one `--hash-at-tick` run.
#[derive(Debug, Clone)]
pub struct HashStop {
    at: u64,
    pressed: u32,
    held: u32,
    script: Option<oag_trace::script::Script>,
    buttons: HeldButtons,
}

impl HashStop {
    /// Stops at tick `at`, driving the race with the headless run's input switches.
    #[must_use]
    pub fn new(
        at: u32,
        held: u32,
        pressed: u32,
        script: Option<oag_trace::script::Script>,
    ) -> Self {
        Self {
            at: u64::from(at),
            pressed,
            held,
            script,
            buttons: HeldButtons::new(held),
        }
    }

    /// The input for the tick `race` is about to step.
    pub fn inputs(&mut self, race: &Race) -> PlayerInputs {
        let tick = u32::try_from(race.core.sim.world.tick).unwrap_or(u32::MAX);
        self.buttons
            .advance(self.script.as_ref(), self.pressed, self.held, tick);
        let mut inputs = PlayerInputs::none();
        inputs.set(race.core.sim.world.primary_slot(), self.buttons.snapshot());
        inputs
    }

    /// Whether the run is over: at the tick asked for, where the hash is printed, or at a
    /// finish short of it, after which the window stops stepping the way a headless run
    /// does not, so there is nothing comparable to print.
    #[must_use]
    pub fn done(&self, race: &Race) -> bool {
        let tick = race.core.sim.world.tick;
        if tick == self.at {
            println!("{}", hash_line(race));
            return true;
        }
        if race.core.sim.finished() {
            error!(
                "--hash-at-tick {}: the race finished on tick {tick}; no hash",
                self.at
            );
            return true;
        }
        false
    }
}

/// The one line a headless capture and `--hash-at-tick` both print.
#[must_use]
pub fn hash_line(race: &Race) -> String {
    format!(
        "tick {} final_state_hash {:016x}",
        race.core.sim.world.tick,
        race.core.sim.state_hash()
    )
}
