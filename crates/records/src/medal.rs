//! [`Medal`] and [`Difficulty`], a race result's campaign tier and rung.

use serde::{Deserialize, Serialize};

#[cfg(doc)]
use super::{CampaignRecord, Observation, Store};

/// A campaign medal tier, [`oag_tables::race_campaign::Cell::evaluate_medal`]'s
/// own three-value law restated here rather than imported - see that
/// function's doc for `Cell_EvaluateMedal` (`0x088bf620`) and
/// [`oag_tables::race_campaign::Medal::points`] for `Cell_MedalPoints`
/// (`0x088bf530`), gold 3 / silver 2 / bronze 1.
///
/// **Its own type, not an import of that one**: this is the file's spelling of a medal, and a
/// caller converts at the boundary.
///
/// Serialized as a lowercase word (`medal = "gold"`), never the bare
/// ordinal: the in-race HUD carries a *different* medal-tier ordinal running
/// the opposite direction (`0 = BRONZE`, per
/// `docs/ghidra/functions/psp-pulse-usa/race-campaign.md`'s "what is not
/// determined" section), so a bare integer in this file would be a standing
/// invitation to misread which convention it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Medal {
    /// The best tier. Declared first so `Ord`'s derived order makes `Gold`
    /// the smallest value - `Medal::better` relies on this to pick the
    /// better of two medals with a plain `min`.
    Gold,
    /// The middle tier.
    Silver,
    /// The worst tier a race can still be awarded.
    Bronze,
}

impl Medal {
    /// `Cell_MedalPoints`'s own table: gold 3, silver 2, bronze 1.
    #[must_use]
    pub fn points(self) -> u32 {
        match self {
            Self::Gold => 3,
            Self::Silver => 2,
            Self::Bronze => 1,
        }
    }

    /// The word a campaign's tier list names this class by: `gold`, `silver`, `bronze`.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Gold => "gold",
            Self::Silver => "silver",
            Self::Bronze => "bronze",
        }
    }

    /// The better of two medals. Named rather than inlined as `self.min(other)`
    /// at the call site, so a reader of [`Store::record`] does not have to
    /// work out for themselves why `min` means "best" here - see this type's
    /// own doc for the `Ord` direction that makes it true.
    #[must_use]
    pub(super) fn better(self, other: Self) -> Self {
        self.min(other)
    }
}

/// **Wipeout HD/Fury only.** The rung a [`CampaignRecord::best_medal`] was
/// earned at - `oag_tables::race_campaign::Cell::targets_for_difficulty`'s
/// own three rungs, as the file's own type for the same reason [`Medal`] is.
///
/// **Serialized as a lowercase word for the identical reason [`Medal`]'s
/// own doc gives, not merely by analogy**: `Cell::targets_for_difficulty`'s
/// own index convention (`0` easy .. `2` hard) is a plain `u8` everywhere
/// else in this codebase (`CellSelection::difficulty`,
/// `Cell::skill_for_difficulty`, `oag_ui_screens::campaign::hd::hd_medal_frame`) -
/// deliberately left that way there, since changing an established,
/// widely-used index convention to chase type safety in code that already
/// bounds-checks it (`difficulty.min(2)`) would be exactly the abstraction
/// this project's own house rules say not to add. A saved file is a
/// different case: nothing bounds-checks a hand-edited `records.toml`
/// against a comment, and this project already has one HUD ordinal that
/// runs a different direction from the one this rung's own name suggests
/// (see [`Medal`]'s own doc) - a bare `0`/`1`/`2` here would be the same
/// standing invitation to misread it, for a file meant to outlive any one
/// session's memory of which convention was live when it was written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Difficulty {
    /// `0` - Novice on `Elimination`/`NitroBattle` cells.
    Easy,
    /// `1` - Skilled. Also what [`oag_tables::race_campaign::Cell::gold`]/
    /// `silver`/`bronze` themselves mean on a cell with no per-difficulty
    /// targets at all - see that field's own doc.
    Medium,
    /// `2` - Elite. What
    /// `docs/ghidra/functions/ps3-hdfury-eu/race-campaign.md`'s
    /// `SaveData_MigrateCellMedalsToHardElite` credits a pre-existing,
    /// difficulty-less medal at.
    Hard,
}

impl Difficulty {
    /// `Cell::targets_for_difficulty`'s own index, `0` easy .. `2` hard -
    /// the inverse of [`Self::from_index`]. Declared in ascending
    /// easy-to-hard order, so `Ord`'s derived direction already makes
    /// `Hard` the greatest [`Difficulty`] with no inversion trick - unlike
    /// `Medal::better`, which needs one.
    #[must_use]
    pub fn index(self) -> u8 {
        match self {
            Self::Easy => 0,
            Self::Medium => 1,
            Self::Hard => 2,
        }
    }

    /// [`Self::index`]'s own inverse, clamping `2` and up to [`Self::Hard`]
    /// the same way `Cell::targets_for_difficulty` itself clamps any index
    /// past its own three rungs.
    #[must_use]
    pub fn from_index(index: u8) -> Self {
        match index {
            0 => Self::Easy,
            1 => Self::Medium,
            _ => Self::Hard,
        }
    }
}
