//! What a title's Zone Battle race loads: its tuning file, its handling, its barrier models.
//!
//! The originals call the mode `NitroBattle`; in this engine it is Zone Battle
//! (`docs/ghidra/functions/ps3-hdfury-eu/zone-battle-rules.md`). A title offers the mode only
//! where [`crate::RaceDefaults::zone_battle`] is `Some`.

use crate::zone_handling::ZoneHandling;

/// A title's Zone Battle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZoneBattle {
    /// `DuelStats.xml`: the bar, the spends, the penalties, the count-down
    /// (`oag_tables::duel_stats`).
    pub duel_stats: &'static str,
    /// The handling file every craft flies in place of its team's
    /// (`Team_LoadHandlingStats`, mode `0xd`), or `None` where a title's is not located.
    pub handling: Option<ZoneHandling>,
    /// The barrier and its shockwave (`LightBarrier_Construct`).
    pub barrier_models: [&'static str; 2],
    /// What the player's boost stage counter wraps to past fourteen: `0` on HD, `1` on 2048.
    pub stage_wrap_to: u8,
    /// The team-variant suffix every craft flies, whatever the pick ([`crate::TeamVariant`]):
    /// Fury's nitro hull, the one that carries the outline material
    /// (`docs/gameplay/race-modes.md`, "Zone Battle"). A team with no such variant keeps its own.
    pub hull_variant: &'static str,
    /// The zone target a Racebox race runs to, the `ZONE TARGET` row's default.
    pub default_target: u16,
    /// The front-end file whose `NitroTarget` slider the `ZONE TARGET` row steps through, or
    /// `None` where the title has no Racebox to pick the target on.
    pub target_slider: Option<&'static str>,
    /// The steps the `ZONE TARGET` row offers where no slider of this title's authors them: a
    /// guest's rules in a mixed room. `None` elsewhere.
    pub target_range: Option<crate::eliminator::ScoreTarget>,
}
