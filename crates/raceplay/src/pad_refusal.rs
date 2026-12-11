//! A weapon pad that refuses a craft, as the person flying it hears and sees it
//! (`docs/ghidra/functions/vita-2048-eu-v104/weapon-pad-sets.md`, "The refusal").

use oag_gameplay::cue::{Cue, CueEvent};

use crate::RaceSim;

/// Seconds the flash lasts, and for which a second refusal says nothing.
const FLASH_SECONDS: f32 = 1.0;

/// One craft's running flash.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct PadRefusal {
    /// Seconds left, `0.0` with none running.
    pub(crate) left: f32,
    /// Whether the refused pad was a red one.
    pub(crate) offensive: bool,
}

impl RaceSim {
    /// Pad `index` did not answer `slot`: the cue and the flash, for a person's craft with no
    /// flash already running.
    pub(crate) fn refuse_pad(&mut self, slot: usize, index: usize) {
        if !self.world.controllers[slot].is_human() || self.pad_refusals[slot].left > 0.0 {
            return;
        }
        self.pad_refusals[slot] = PadRefusal {
            left: FLASH_SECONDS,
            offensive: self
                .weapon_pads
                .get(index)
                .is_some_and(|pad| pad.set.class == oag_vex::pads::PadClass::Offensive),
        };
        self.cues.push(CueEvent::new(Cue::PadRefused, slot));
    }

    /// Counts each flash down. A held weapon ends it at once, as the pickup icon takes over.
    pub(crate) fn tick_pad_refusals(&mut self) {
        for (slot, refusal) in self.pad_refusals.iter_mut().enumerate() {
            refusal.left = if self.world.ships[slot].pickup.weapon.is_some() {
                0.0
            } else {
                (refusal.left - self.dt).max(0.0)
            };
        }
    }
}
