//! What a craft shows when it absorbs a pickup, on the desktop: the `ABSORB` window of the
//! hull overlay, HD's shell timer and the `WO_WEAPON_ABSORB` burst, whose schedule is
//! [`crate::weapon_fx::absorb`], shared with the ports.
//!
//! The sound (`Cue::Absorb`) is raised by the callers. Both absorb paths call
//! [`crate::RaceView::play_absorb_feedback`]: `Race::spend_pickup`'s absorb arm and the
//! Eliminator lap refill.

use super::*;
use oag_title::Burst;

/// Each slot's locators for `burst`, model space: the `Ship Collision Fx` set
/// for a [`Burst::Sequential`] title, the `absorb` set for HD's
/// [`Burst::MirroredPairs`], and nothing for a title with no burst.
pub(super) fn anchors(burst: Option<Burst>, liveries: &[oag_livery::Livery]) -> Vec<Vec<Vec3>> {
    liveries
        .iter()
        .map(|livery| match burst {
            Some(Burst::Sequential { .. }) => {
                livery.collision_fx.iter().map(|a| a.position).collect()
            }
            Some(Burst::MirroredPairs { .. }) => livery.absorb.clone(),
            None => Vec::new(),
        })
        .collect()
}

impl Race {
    /// The hull overlay's pulse on `slot` this tick - see
    /// [`oag_fx::hull_overlay::pulse`] - or `None` when it draws nothing.
    #[must_use]
    pub fn absorb_overlay_pulse(&self, slot: usize) -> Option<f32> {
        self.view
            .absorb_overlay
            .get(slot)
            .and_then(|window| window.elapsed())
            .and_then(oag_fx::hull_overlay::pulse)
    }

    /// HD's absorb shell fade on `slot` this tick - the `ShieldColour` its
    /// material reads - or `None` while the original hides the shell. See
    /// [`oag_fx::absorb_shell::AbsorbShell::fader`].
    #[must_use]
    pub fn absorb_shell_fader(&self, slot: usize) -> Option<f32> {
        self.view.absorb_shell.get(slot)?.fader()
    }

    /// How many absorb bursts have ever started, for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn absorb_started_for_tests(&self) -> u32 {
        self.view.absorb.started
    }

    /// How many absorb bursts are emitting on the stage right now, for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn absorb_playing_for_tests(&self) -> usize {
        self.view
            .absorb
            .playing_on(|_| true)
            .into_iter()
            .filter(|playing| self.view.stage.is_emitting(*playing))
            .count()
    }
}

#[cfg(feature = "view")]
impl RaceView {
    /// `Ship_PlayAbsorbFeedback`: the `ABSORB` cue, then the staggered burst.
    ///
    /// The cue is raised unconditionally, as it was before the burst existed;
    /// only the picture depends on the hull carrying locators.
    ///
    /// `pickup` is the absorb handler's own call, which also starts the hull
    /// overlay: `FUN_08844ec4` stores the craft's clock into `+0x878` just
    /// before it calls the feedback (`0x088455ac..b4`), and the Eliminator's
    /// `Ship_RefillLapShield` does not - so a lap refill bursts and never
    /// lights the hull. See `oag_fx::hull_overlay`.
    ///
    /// HD's shell timer is stamped on **every** call, the lap refill included:
    /// `FUN_000d9398` stores `craft+0x7a5c` after all of its branches. It only
    /// draws on a craft whose livery loaded a shell, so the stamp is harmless
    /// on every other title.
    pub(super) fn play_absorb_feedback(&mut self, slot: usize, pickup: bool) {
        if pickup && let Some(window) = self.absorb_overlay.get_mut(slot) {
            window.start();
        }
        if let Some(shell) = self.absorb_shell.get_mut(slot) {
            shell.stamp();
        }
        self.absorb.schedule(slot);
    }

    /// Counts every scheduled burst down, starts the ones that are due, and
    /// keeps every started one on its locator.
    ///
    /// Before `Stage::advance`, so a burst started this tick emits this tick
    /// from where its locator is now.
    pub(super) fn advance_absorb_bursts(&mut self, core: &SimRace) {
        // The craft's own clock, `+0x830 += dt` in `FUN_088418e0`, read
        // against the stamp; past the window there is nothing left to draw.
        for window in &mut self.absorb_overlay {
            window.advance(core.sim.dt);
        }
        for shell in &mut self.absorb_shell {
            shell.advance(core.sim.dt);
        }
        let effect = self.handles.get(Trigger::ShieldAbsorb).cloned();
        let shockwaves = &mut self.shockwaves;
        self.absorb
            .advance(core, &mut self.stage, effect.as_ref(), |slot, node, at| {
                if let Some(pool) = shockwaves {
                    pool.raise_absorb(slot, node, at);
                }
            });
    }
}

#[cfg(feature = "view")]
impl RaceView {
    /// Whether `slot` is inside its one-second absorb window this tick -
    /// `HullOverlay_AbsorbWindowActive(craft)`, `0.0 <= elapsed <= 1.0` on the
    /// same clock the hull overlay reads.
    ///
    /// Reuses [`crate::Race::absorb_overlay_pulse`]'s own state
    /// (`self.absorb_overlay`) rather than a second timer: each window
    /// is open exactly while `0.0 <= elapsed <= WINDOW`
    /// ([`advance_absorb_bursts`](Self::advance_absorb_bursts) advances it),
    /// and `HullOverlay_AbsorbFade`/`HullOverlay_AbsorbWindowActive` were
    /// read as the same window test in a float and a bool shape - see
    /// `docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md`,
    /// "Absorb". `Hud_UpdateEnergyBar` calls the bool form on the player's
    /// own craft every frame; this is that call.
    #[must_use]
    pub fn absorb_window_active(&self, slot: usize) -> bool {
        self.absorb_overlay
            .get(slot)
            .is_some_and(|window| window.is_open())
    }
}
