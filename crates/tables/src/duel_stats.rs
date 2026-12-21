//! `Data\XML\DuelStats.xml`: Zone Battle's tuning.
//!
//! The originals call the mode `NitroBattle`; this engine calls it Zone Battle. HD/Fury ships the
//! file in `DATA00` (`/data/xml/duelstats.xml`), and 2048's copy is byte-identical
//! (`docs/ghidra/functions/ps3-hdfury-eu/zone-battle-rules.md`, "The structure").
//!
//! ```text
//! <DuelStats>
//!   <NoviceStats/> <SkilledStats/> <EliteStats/>       the AI's skill rows, not read here
//!   <GamePlayStats>
//!     <Values MaxZoneAttackBarLevel ... ShieldTime/>
//!     <BarriersPerShip Ships Barriers/>                 x8
//!     <DeathPenalty Pos ZoneDecrease/>                  x8
//!     <LightBarrierPenalty Pos ZoneDecrease/>           x8
//!     <RespawnInitialShield Pos Shield/>                x8
//!   </GamePlayStats>
//! </DuelStats>
//! ```
//!
//! **A missing attribute keeps the executable's own default**: `DuelStats_Construct`
//! (`0x000bf3c0`) fills the block before `DuelStats_ParseGamePlayStats` (`0x000be530`) overwrites
//! what the file names, so [`GamePlay::default`] is that block. The four tables are indexed by a
//! 1-based `Pos`/`Ships` in the file and read 0-based by place (`Pos="1"` is first place).

use crate::fexml;

/// Entries in each of the four per-place or per-field tables.
pub const TABLE_LEN: usize = 8;

/// `<GamePlayStats>`: every number a Zone Battle race reads.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GamePlay {
    /// `MaxZoneAttackBarLevel`: the bar's points when full.
    pub max_bar: u32,
    /// `AttackBarReductionMultiplier`: bar points lost per point of damage.
    pub bar_reduction_multiplier: f32,
    /// `ScoreSpeedPad`: bar points for a speed pad.
    pub score_speed_pad: u32,
    /// `ScoreBarrelRoll`: bar points for a barrel roll.
    pub score_barrel_roll: u32,
    /// `ScorePerfectLap`: bar points for a perfect lap.
    pub score_perfect_lap: u32,
    /// `ScorePerfectZone`: bar points for a whole zone crossed without a boost or a hit.
    pub score_perfect_zone: u32,
    /// `ZoneTriggerPercent`: the fill a spend needs, as a fraction.
    pub zone_trigger: f32,
    /// `LightBarrierTriggerPercent`: the fill a boost needs to drop a barrier.
    pub light_barrier_trigger: f32,
    /// `MaxZoneIncrease`: zones a boost on a full bar adds.
    pub max_zone_increase: f32,
    /// `SecondsPerZone`: seconds of thrust per passive zone.
    pub seconds_per_zone: f32,
    /// `SecondsPerZoneCountDown`: seconds per target zone before the target starts to fall.
    pub seconds_per_zone_count_down: f32,
    /// `IncreaseAttackBarScale`.
    pub increase_attack_bar_scale: f32,
    /// `DecreaseDamageScale`.
    pub decrease_damage_scale: f32,
    /// `EnergyDamageWall`: what a wall hit costs in this mode.
    pub energy_damage_wall: f32,
    /// `EnergyDamageShip`: what a craft contact costs.
    pub energy_damage_ship: f32,
    /// `EnergyDamageBarrier`: what a barrier hit costs.
    pub energy_damage_barrier: f32,
    /// `BarrierNitroBarDecrease`: bar points a barrier hit takes.
    pub barrier_bar_decrease: f32,
    /// `ShieldTime`: seconds of shield an absorb gives.
    pub shield_time: f32,
    /// `BarriersPerShip`, by field size (index `ships - 1`).
    pub barriers_per_ship: [u32; TABLE_LEN],
    /// `DeathPenalty`'s `ZoneDecrease`, by place (index 0 is first).
    pub death_penalty: [f32; TABLE_LEN],
    /// `LightBarrierPenalty`'s `ZoneDecrease`, by place.
    pub light_barrier_penalty: [f32; TABLE_LEN],
    /// `RespawnInitialShield`'s `Shield`, a fraction of the maximum energy, by place.
    pub respawn_initial_shield: [f32; TABLE_LEN],
}

impl Default for GamePlay {
    /// `DuelStats_Construct`'s defaults (`zone-battle-rules.md`, "The structure").
    fn default() -> Self {
        Self {
            max_bar: 0,
            bar_reduction_multiplier: 0.0,
            score_speed_pad: 0,
            score_barrel_roll: 0,
            score_perfect_lap: 0,
            score_perfect_zone: 0,
            zone_trigger: 0.2,
            light_barrier_trigger: 1.0,
            max_zone_increase: 10.0,
            seconds_per_zone: 10.0,
            seconds_per_zone_count_down: 7.0,
            increase_attack_bar_scale: 0.15,
            decrease_damage_scale: 0.15,
            energy_damage_wall: 1.0,
            energy_damage_ship: 1.0,
            energy_damage_barrier: 1.0,
            barrier_bar_decrease: 0.0,
            shield_time: 5.0,
            barriers_per_ship: [2; TABLE_LEN],
            death_penalty: [10.0; TABLE_LEN],
            light_barrier_penalty: [5.0; TABLE_LEN],
            respawn_initial_shield: [0.5; TABLE_LEN],
        }
    }
}

impl GamePlay {
    /// The barrier cap for an owner in a field of `ships`, clamped to the table.
    #[must_use]
    pub fn barriers_for_field(&self, ships: usize) -> u32 {
        self.barriers_per_ship[ships.clamp(1, TABLE_LEN) - 1]
    }
}

fn int(node: &fexml::Node, name: &str) -> Option<u32> {
    let text = node.attr(name)?.trim();
    // `atoi`: digits up to the first other byte.
    let end = text
        .bytes()
        .position(|b| !b.is_ascii_digit())
        .unwrap_or(text.len());
    text[..end].parse().ok()
}

fn float(node: &fexml::Node, name: &str) -> Option<f32> {
    node.attr(name)?
        .trim()
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite())
}

/// One per-place row into `table`, at its 1-based `index_attr`.
fn place_row<T: Copy>(
    node: &fexml::Node,
    index_attr: &str,
    value: Option<T>,
    table: &mut [T; TABLE_LEN],
) {
    let (Some(index), Some(value)) = (int(node, index_attr), value) else {
        return;
    };
    if let Some(slot) = (index as usize)
        .checked_sub(1)
        .and_then(|i| table.get_mut(i))
    {
        *slot = value;
    }
}

fn first<'a>(node: &'a fexml::Node, name: &str) -> Option<&'a fexml::Node> {
    if node.name.eq_ignore_ascii_case(name) {
        return Some(node);
    }
    node.children.iter().find_map(|child| first(child, name))
}

/// Reads `DuelStats.xml`'s `<GamePlayStats>`, or `None` when the document has none.
#[must_use]
pub fn parse(xml: &str) -> Option<GamePlay> {
    let root = fexml::parse(xml);
    let block = first(&root, "GamePlayStats")?;
    let mut out = GamePlay::default();
    if let Some(values) = block.children_named("Values").next() {
        let set_u = |slot: &mut u32, name: &str| {
            if let Some(v) = int(values, name) {
                *slot = v;
            }
        };
        set_u(&mut out.max_bar, "MaxZoneAttackBarLevel");
        set_u(&mut out.score_speed_pad, "ScoreSpeedPad");
        set_u(&mut out.score_barrel_roll, "ScoreBarrelRoll");
        set_u(&mut out.score_perfect_lap, "ScorePerfectLap");
        set_u(&mut out.score_perfect_zone, "ScorePerfectZone");
        let set_f = |slot: &mut f32, name: &str| {
            if let Some(v) = float(values, name) {
                *slot = v;
            }
        };
        set_f(
            &mut out.bar_reduction_multiplier,
            "AttackBarReductionMultiplier",
        );
        set_f(&mut out.zone_trigger, "ZoneTriggerPercent");
        set_f(&mut out.light_barrier_trigger, "LightBarrierTriggerPercent");
        set_f(&mut out.max_zone_increase, "MaxZoneIncrease");
        set_f(&mut out.seconds_per_zone, "SecondsPerZone");
        set_f(
            &mut out.seconds_per_zone_count_down,
            "SecondsPerZoneCountDown",
        );
        set_f(&mut out.increase_attack_bar_scale, "IncreaseAttackBarScale");
        set_f(&mut out.decrease_damage_scale, "DecreaseDamageScale");
        set_f(&mut out.energy_damage_wall, "EnergyDamageWall");
        set_f(&mut out.energy_damage_ship, "EnergyDamageShip");
        set_f(&mut out.energy_damage_barrier, "EnergyDamageBarrier");
        set_f(&mut out.barrier_bar_decrease, "BarrierNitroBarDecrease");
        set_f(&mut out.shield_time, "ShieldTime");
    }
    for row in block.children_named("BarriersPerShip") {
        place_row(
            row,
            "Ships",
            int(row, "Barriers"),
            &mut out.barriers_per_ship,
        );
    }
    for row in block.children_named("DeathPenalty") {
        place_row(
            row,
            "Pos",
            float(row, "ZoneDecrease"),
            &mut out.death_penalty,
        );
    }
    for row in block.children_named("LightBarrierPenalty") {
        place_row(
            row,
            "Pos",
            float(row, "ZoneDecrease"),
            &mut out.light_barrier_penalty,
        );
    }
    for row in block.children_named("RespawnInitialShield") {
        place_row(
            row,
            "Pos",
            float(row, "Shield"),
            &mut out.respawn_initial_shield,
        );
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"<DuelStats><NoviceStats/><GamePlayStats>
        <Values MaxZoneAttackBarLevel="3500" ScoreSpeedPad="325" ZoneTriggerPercent="0.1"
                MaxZoneIncrease="8" SecondsPerZone="20" ShieldTime="5"/>
        <BarriersPerShip Ships="2" Barriers="8"/>
        <DeathPenalty Pos="1" ZoneDecrease="5.0"/>
        <DeathPenalty Pos="9" ZoneDecrease="7.0"/>
        <RespawnInitialShield Pos="8" Shield="1.0"/>
    </GamePlayStats></DuelStats>"#;

    #[test]
    fn named_attributes_overwrite_the_constructor_defaults() {
        let stats = parse(SAMPLE).unwrap();
        assert_eq!(stats.max_bar, 3500);
        assert_eq!(stats.score_speed_pad, 325);
        assert_eq!(stats.zone_trigger, 0.1);
        assert_eq!(stats.max_zone_increase, 8.0);
        assert_eq!(stats.seconds_per_zone, 20.0);
        // Unnamed: the executable's own default stays.
        assert_eq!(stats.seconds_per_zone_count_down, 7.0);
        assert_eq!(stats.light_barrier_trigger, 1.0);
    }

    #[test]
    fn a_table_row_lands_at_its_one_based_index_and_an_out_of_range_row_is_dropped() {
        let stats = parse(SAMPLE).unwrap();
        assert_eq!(stats.barriers_per_ship[1], 8);
        assert_eq!(stats.barriers_for_field(2), 8);
        assert_eq!(stats.barriers_for_field(8), 2);
        assert_eq!(stats.death_penalty[0], 5.0);
        assert_eq!(stats.death_penalty[7], 10.0, "Pos 9 is outside the table");
        assert_eq!(stats.respawn_initial_shield[7], 1.0);
        assert_eq!(stats.respawn_initial_shield[0], 0.5);
    }

    #[test]
    fn a_document_without_gameplay_stats_is_none() {
        assert!(parse("<DuelStats><NoviceStats/></DuelStats>").is_none());
    }
}
