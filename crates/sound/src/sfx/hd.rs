//! The race side of an authored mix: which state the groups chase. The groups,
//! law and loader are in [`crate::hd_mix`]; this hands the mix to `Audio` from
//! the race's banks when a race starts with no front end behind it (`--race`),
//! and says whether the grid or the race is running.

use super::super::Audio;
use super::super::hd_mix::{Law, Live, State};
use super::banks::Banks;

impl Audio {
    /// Chooses this tick's mix state from the race. A no-op on a title with no
    /// authored mix.
    ///
    /// Critical-energy, player-dead and post-race are not modelled on either
    /// title (the fly-over's `PreRace` is set when the race loads,
    /// [`Audio::enter_race_mix`]). Chosen, not measured, on HD, which plays
    /// `RaceNormal` throughout. 2048 picks Zone, its own event and named-mode
    /// rows as `FUN_8126507c`'s callers do
    /// (`docs/ghidra/functions/vita-2048-eu-v104/group-volumes.md`).
    pub(super) fn hd_race_mix(&mut self, banks: &Banks, gated: bool) {
        if self.hd.live.is_none()
            && let Some(maps) = banks.mix.as_deref()
        {
            self.hd.live = Some(Live::new(maps.clone()));
        }
        let linear = self
            .hd
            .live
            .as_ref()
            .is_some_and(|live| live.law() == Law::Linear);
        // Now, not at the next `tick`: a voice keeps the bus it was started on, and this
        // tick's cues are posted before that.
        if linear {
            self.output
                .with_mixer(|mixer| mixer.set_volume_group_routing(true));
        }
        self.hd.state = if gated {
            State::Countdown
        } else if linear && banks.zone {
            State::RaceNormalZone
        } else if linear && !banks.event {
            State::RaceNormalCrossPlay
        } else {
            State::RaceNormal
        };
    }
}
