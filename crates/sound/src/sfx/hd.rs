//! The race side of an authored mix: which state the groups chase. The groups,
//! law and loader are in [`crate::hd_mix`]; this hands the mix to `Audio` from
//! the race's banks when a race starts with no front end behind it (`--race`),
//! and says whether the grid or the race is running.

use super::super::Audio;
use super::super::hd_mix::{Law, Live, State};
use super::banks::Banks;

impl Audio {
    /// Chooses this tick's mix state from the race: `energy` is the player's, in percent of
    /// the craft's maximum, `finished` that the race is over. A no-op on a title with no
    /// authored mix.
    ///
    /// HD plays `RaceNormal` throughout (chosen, not measured; the fly-over's `PreRace` is
    /// set when the race loads, [`Audio::enter_race_mix`]). 2048 picks its rows as
    /// `FUN_8126507c`'s callers do
    /// (`docs/ghidra/functions/vita-2048-eu-v104/group-volumes.md`); its player-dead and
    /// results rows are not played.
    pub(super) fn hd_race_mix(&mut self, banks: &Banks, gated: bool, energy: f32, finished: bool) {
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
        if gated {
            self.hd.alarm = Default::default();
        } else if let Some(band) = banks.critical {
            self.hd.alarm.update(energy, band);
        }
        let critical = self.hd.alarm.critical && !banks.zone;
        self.hd.state = if gated {
            State::Countdown
        } else if linear && finished && energy > 0.0 {
            // A wreck's finish is the player-dead row, not this one.
            State::PostRace
        } else if linear && critical {
            State::CriticalEnergy
        } else if linear && banks.zone {
            State::RaceNormalZone
        } else if linear && !banks.event {
            State::RaceNormalCrossPlay
        } else {
            State::RaceNormal
        };
    }
}
