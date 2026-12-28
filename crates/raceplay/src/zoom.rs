//! HD/Fury's boost and damage zoom-streak ring, on the race's side of the seam.
//!
//! The pass itself is [`oag_post::hd_zoom`] and its numbers are
//! `oag_title::ZoomRing`, HD's own title data. What lives here is the race's part:
//! the pulses [`oag_post::hd_zoom::Pulse`] steps once a tick, **fired by the
//! player's speed pad and Turbo** - the two sources measured on the original (a
//! pad's pulse on Talon's Junction at the start line's pad, a Turbo pickup) - and
//! read by the scene as a [`oag_post::hd_zoom::Frame`].
//!
//! **Borrowed on Pulse and Pure.** Neither draws a ring of its own (nothing in their
//! executables or data does; `docs/ghidra/functions/ps3-hdfury-eu/funklayer-zoom.md`,
//! "Back-ported to Pulse and Pure"). With the player's `graphics.boost_zoom` on, the race runs HD's
//! numbers on the same two triggers and the scene's host pass
//! ([`oag_post::hd_zoom::Host`]) draws it over the finished frame. **Chosen, not
//! measured**: no original shows it on those titles.
//!
//! **Not wired, and why:**
//!
//! - **The start boost.** The original did not fire the pulse at `GO` in three
//!   runs, but none of them was shown to have had a start boost at all, so it
//!   stays unfired rather than guessed either way.
//! - **A barrel roll.** Untested on the original.
//! - **Damage `P`.** The pass draws it and the tint is the live one, but the unit
//!   `Ship_ApplyDamage` hands `Hud_RaiseDamagePulse` (`1.8 * damage`) is not
//!   related to a hit of ours anywhere a page establishes, so nothing raises it.
//! - **An opponent's boost.** The original's pulse is the viewing craft's: a local person's
//!   other seat fires its own pulse for its own view, and nobody else's draws in it.

#[cfg(feature = "view")]
use crate::RaceView;
use crate::SimRace;
use crate::stage::Stage;
use oag_post::hd_zoom::{Frame, Tuning};

use crate::Race;

/// `oag_title::ZoomRing` as the pass reads it.
#[must_use]
pub(crate) fn tuning(ring: &oag_title::ZoomRing) -> Tuning {
    Tuning {
        history_weight: ring.history_weight,
        history_weight_cap: ring.history_weight_cap,
        history_crop: ring.history_crop,
        inner_radius: ring.inner_radius,
        outer_radius: ring.outer_radius,
        segments: ring.segments,
        tap_pull: ring.tap_pull,
        boost_start: ring.boost.start,
        boost_fall_rate: ring.boost.fall_rate,
        boost_slope: ring.boost.slope,
        boost_offset: ring.boost.offset,
        boost_gain: ring.boost.gain,
        boost_decay_per_update: ring.boost.decay_per_update,
        damage_tint: ring.damage.tint,
        damage_decay_per_second: ring.damage.decay_per_second,
        jitter_retain: ring.jitter.retain,
        jitter_step: ring.jitter.step,
        jitter_range: ring.jitter.range,
    }
}

impl Race {
    /// The pulses for the tick last stepped, or `None` on a title with no ring.
    ///
    /// The one read the scene takes; the frame carries the tick, so the history
    /// draw runs once per tick however fast frames render.
    #[must_use]
    pub fn hd_zoom_frame(&self) -> Option<Frame> {
        if let Some((_, frame)) = self.picture_speed_blur() {
            return Some(frame);
        }
        self.viewed_zoom().map(oag_post::hd_zoom::Pulse::frame)
    }

    /// The pulse of the view being drawn: the player's, or the extra seat's own.
    fn viewed_zoom(&self) -> Option<&oag_post::hd_zoom::Pulse> {
        match self.view.extra_viewpoint() {
            Some(slot) => self.view.viewpoints.zoom[slot].as_ref(),
            None => self.view.zoom.as_ref(),
        }
    }

    /// The tuning of a ring borrowed from HD, or `None` for a title with its own
    /// (HD's, drawn inside its bloom chain) or none. The scene's host pass reads it.
    #[must_use]
    pub fn borrowed_zoom_tuning(&self) -> Option<Tuning> {
        let borrowed = self
            .view
            .zoom_borrowed
            .then(|| {
                self.view
                    .zoom
                    .as_ref()
                    .map(oag_post::hd_zoom::Pulse::tuning)
            })
            .flatten();
        // Photo mode's speed blur draws the ring wherever no chain of the scene's own does
        // (`Scene::run_boost_zoom` leaves it to HD's chain when there is one).
        borrowed.or_else(|| Some(self.picture_speed_blur()?.0))
    }

    /// The speed blur's ring and pulse from photo mode, or from the controls a saved shot is
    /// drawn again with.
    fn picture_speed_blur(&self) -> Option<(oag_post::hd_zoom::Tuning, oag_post::hd_zoom::Frame)> {
        match &self.view.photo {
            Some(photo) => photo.speed_blur(),
            None => self.view.picture.as_ref()?.speed_blur(),
        }
    }
}

#[cfg(feature = "view")]
impl Stage<'_> {
    /// The boost pulse, for a person's own speed pad or Turbo: the player's, or the local seat
    /// flying `slot` in a split or a window. A pulse is a view's own, so it only draws in the
    /// view that follows the craft that fired it.
    pub(super) fn fire_zoom_boost(&mut self, core: &SimRace, slot: usize) {
        if !self.draws() {
            return;
        }
        let pulse = if slot == core.player_slot() {
            if !self.view.on_a_craft_camera() {
                return;
            }
            self.view.zoom.as_mut()
        } else if core.sim.world.person_flown(slot) {
            self.view.viewpoints.zoom[slot].as_mut()
        } else {
            None
        };
        if let Some(pulse) = pulse {
            pulse.fire_boost();
        }
    }
}

#[cfg(feature = "view")]
impl RaceView {
    /// Whether the player's picture is a craft's own view, the chase or the cockpit camera, and
    /// not a flyby, a station of the spectator director or of the destroy camera. The speed pad's
    /// zoom (the ring and the field-of-view kick) shows only in a craft's own view
    /// (`docs/ui/attract-demo.md`, "Speed-pad zoom").
    pub(super) fn on_a_craft_camera(&self) -> bool {
        !self.in_intro()
            && self.destroy_camera_now().is_none()
            && !self
                .rig
                .director
                .as_ref()
                .is_some_and(|director| self.spectates_from_start || director.is_imposed())
    }

    /// One tick of the pulses.
    pub(super) fn advance_zoom(&mut self, core: &SimRace) {
        let dt = core.sim.dt;
        for pulse in std::iter::once(&mut self.zoom)
            .chain(self.viewpoints.zoom.iter_mut())
            .flatten()
        {
            pulse.advance(dt);
        }
    }
}
