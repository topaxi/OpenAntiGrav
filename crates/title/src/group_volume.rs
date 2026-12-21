//! How a title's effects and speech volume groups reach the speakers.
//!
//! Pulse's commit helper `FUN_089957c0` multiplies a voice's volume by its group's volume
//! **squared**, so the SFX slider and the flyby's fade, which reach the group as one fraction,
//! act as the square of that fraction (`docs/gameplay/race-intro.md`, "What the original plays
//! under the flyby"). The Speech group (2) takes the same helper and is measured squared against
//! the SFX fraction too (same page, "The Speech group"). A title says which law each runs, and
//! where that came from, as [`crate::Title::effects_volume_law`] and
//! [`crate::Title::speech_volume_law`].

/// The curve from a group's volume fraction (for effects, slider times fade) to the gain on its bus.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum GroupVolumeLaw {
    /// The gain is the fraction itself.
    Linear,
    /// The gain is the fraction squared.
    #[default]
    Squared,
}

impl GroupVolumeLaw {
    /// The bus gain for `fraction`, `0..=1`.
    #[must_use]
    pub fn gain(self, fraction: f32) -> f32 {
        match self {
            Self::Linear => fraction,
            Self::Squared => fraction * fraction,
        }
    }
}

/// A title whose `GlobalAudioConfig.xml` `ParameterMaps` are played as Wipeout 2048 plays
/// them: every voice scaled by the group its cue record names, linearly, `userN` as group
/// `N + 2`, under the sliders
/// (`docs/ghidra/functions/vita-2048-eu-v104/group-volumes.md`).
///
/// HD's authored mix squares the group and assigns only two groups by hand
/// (`oag_sound::hd_mix`), so it is not declared here.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroupMix {
    /// The entry holding the file, in the title's archives.
    pub config: &'static str,
    /// The energy that takes the mix to its critical row.
    pub critical: CriticalEnergy,
}

/// The player's energy, in percent of the craft's maximum, that starts the critical row: the
/// alarm starts on the first value under [`Self::below`], and takes the row only where that
/// value is at least [`Self::from`]. The row holds until the energy is back to `below`.
/// Never in a Zone race.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CriticalEnergy {
    pub from: f32,
    pub below: f32,
}
