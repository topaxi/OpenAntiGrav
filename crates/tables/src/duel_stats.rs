//! `Data\XML\DuelStats.xml`: Zone Battle's tuning.
//!
//! The originals call the mode `NitroBattle`; this engine calls it Zone Battle. HD/Fury ships the
//! file in `DATA00` (`/data/xml/duelstats.xml`), and 2048's copy is byte-identical
//! (`docs/ghidra/functions/ps3-hdfury-eu/zone-battle-rules.md`, "The structure").
//!
//! ```text
//! <DuelStats>
//!   <NoviceStats> <SkilledStats> <EliteStats>          the AI's skill rows
//!     <Values UseBarMinPercentage ... UseBarWaitTime/>
//!     <Input Zone LookAheadSecs turnMul/>               up to x10
//!   </...>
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
//! what the file names, so [`GamePlay::default`] and [`Skill::default`] are that block. The four tables are indexed by a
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

/// `<Input>` rows a skill block holds.
pub const INPUT_ROWS: usize = 10;

/// `<Input>`: the original driver's steering from a zone up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Input {
    /// `Zone`: the zone the row starts at; `0` is an unused row.
    pub zone: f32,
    /// `LookAheadSecs`, in place of the controller's.
    pub look_ahead_secs: f32,
    /// `TurnMul`, in place of the controller's `SteerMul`.
    pub turn_mul: f32,
}

impl Default for Input {
    fn default() -> Self {
        Self {
            zone: 0.0,
            look_ahead_secs: 0.3,
            turn_mul: 1.0,
        }
    }
}

/// One skill's row (`<NoviceStats>`, `<SkilledStats>`, `<EliteStats>`): how an AI craft spends its
/// bar and what the original's driver changes in a Zone Battle
/// (`zone-battle-rules.md`, "The AI's bar law").
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Skill {
    /// `UseBarMinPercentage`: the least fill a boost waits for, as a fraction.
    pub use_bar_min: f32,
    /// `AttackPercentage`: the chance a try at a boost passes.
    pub attack: f32,
    /// `AbsorbPercentage`: the chance a try at an absorb passes.
    pub absorb: f32,
    /// `AttackBarMultiplier`: the factor on every bar award.
    pub bar_multiplier: f32,
    /// `UseBarWaitTime`: seconds between tries.
    pub use_bar_wait: f32,
    /// `TurnOffSplineClampSecs`: seconds on the rail between tries at leaving it.
    pub clamp_off_after: u32,
    /// `TurnOffSplineClampPercentage`: the chance such a try passes.
    pub clamp_off_chance: f32,
    /// `TurnOffSplineClampDuration`: seconds off the rail.
    pub clamp_off_for: f32,
    /// The `<Input>` rows, in file order.
    pub input: [Input; INPUT_ROWS],
}

impl Default for Skill {
    /// `DuelStats_Construct`'s defaults (`zone-battle-rules.md`, "For the wire").
    fn default() -> Self {
        Self {
            use_bar_min: 0.1,
            attack: 0.5,
            absorb: 0.0,
            bar_multiplier: 1.0,
            use_bar_wait: 1.0,
            clamp_off_after: 10,
            clamp_off_chance: 0.5,
            clamp_off_for: 10.0,
            input: [Input::default(); INPUT_ROWS],
        }
    }
}

impl Skill {
    /// The `<Input>` row a craft at `zone` steers by: the last of the leading rows whose zone it
    /// has reached, the walk ending at the first it has not. `None` below them all.
    #[must_use]
    pub fn input_at(&self, zone: f32) -> Option<&Input> {
        self.input
            .iter()
            .take_while(|row| row.zone != 0.0 && row.zone <= zone)
            .last()
    }
}

/// The whole file.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DuelStats {
    /// `<GamePlayStats>`.
    pub game_play: GamePlay,
    /// `<NoviceStats>`, `<SkilledStats>`, `<EliteStats>`, indexed by the race's rung (0 Easy).
    pub skills: [Skill; 3],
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

/// One skill's block; a document without it keeps the defaults.
fn skill(root: &fexml::Node, name: &str) -> Skill {
    let mut out = Skill::default();
    let Some(block) = first(root, name) else {
        return out;
    };
    if let Some(values) = block.children_named("Values").next() {
        let set = |slot: &mut f32, name: &str| {
            if let Some(v) = float(values, name) {
                *slot = v;
            }
        };
        set(&mut out.use_bar_min, "UseBarMinPercentage");
        set(&mut out.attack, "AttackPercentage");
        set(&mut out.absorb, "AbsorbPercentage");
        set(&mut out.bar_multiplier, "AttackBarMultiplier");
        set(&mut out.use_bar_wait, "UseBarWaitTime");
        set(&mut out.clamp_off_chance, "TurnOffSplineClampPercentage");
        set(&mut out.clamp_off_for, "TurnOffSplineClampDuration");
        if let Some(secs) = int(values, "TurnOffSplineClampSecs") {
            out.clamp_off_after = secs;
        }
    }
    for (slot, row) in out.input.iter_mut().zip(block.children_named("Input")) {
        *slot = Input {
            zone: float(row, "Zone").unwrap_or(slot.zone),
            look_ahead_secs: float(row, "LookAheadSecs").unwrap_or(slot.look_ahead_secs),
            turn_mul: float(row, "TurnMul").unwrap_or(slot.turn_mul),
        };
    }
    out
}

/// Reads `DuelStats.xml`, or `None` when the document has no `<GamePlayStats>`.
#[must_use]
pub fn parse(xml: &str) -> Option<DuelStats> {
    let root = fexml::parse(xml);
    Some(DuelStats {
        game_play: game_play(&root)?,
        skills: ["NoviceStats", "SkilledStats", "EliteStats"].map(|name| skill(&root, name)),
    })
}

fn game_play(root: &fexml::Node) -> Option<GamePlay> {
    let block = first(root, "GamePlayStats")?;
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

    const SAMPLE: &str = r#"<DuelStats><NoviceStats/>
        <SkilledStats>
            <Values UseBarMinPercentage="0.3" AttackPercentage="0.9" AbsorbPercentage="0.4"
                    AttackBarMultiplier="1.5" UseBarWaitTime="2.0" TurnOffSplineClampSecs="7"
                    TurnOffSplineClampPercentage="0.25" TurnOffSplineClampDuration="15"/>
            <Input Zone="20" LookAheadSecs="0.31" turnMul="0.4"/>
            <Input Zone="30" LookAheadSecs="0.32"/>
        </SkilledStats><GamePlayStats>
        <Values MaxZoneAttackBarLevel="3500" ScoreSpeedPad="325" ZoneTriggerPercent="0.1"
                MaxZoneIncrease="8" SecondsPerZone="20" ShieldTime="5"/>
        <BarriersPerShip Ships="2" Barriers="8"/>
        <DeathPenalty Pos="1" ZoneDecrease="5.0"/>
        <DeathPenalty Pos="9" ZoneDecrease="7.0"/>
        <RespawnInitialShield Pos="8" Shield="1.0"/>
    </GamePlayStats></DuelStats>"#;

    #[test]
    fn named_attributes_overwrite_the_constructor_defaults() {
        let stats = parse(SAMPLE).unwrap().game_play;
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
        let stats = parse(SAMPLE).unwrap().game_play;
        assert_eq!(stats.barriers_per_ship[1], 8);
        assert_eq!(stats.barriers_for_field(2), 8);
        assert_eq!(stats.barriers_for_field(8), 2);
        assert_eq!(stats.death_penalty[0], 5.0);
        assert_eq!(stats.death_penalty[7], 10.0, "Pos 9 is outside the table");
        assert_eq!(stats.respawn_initial_shield[7], 1.0);
        assert_eq!(stats.respawn_initial_shield[0], 0.5);
    }

    #[test]
    fn a_skill_row_reads_its_values_and_a_missing_attribute_keeps_the_default() {
        let [novice, skilled, elite] = parse(SAMPLE).unwrap().skills;
        assert_eq!((novice, elite), (Skill::default(), Skill::default()));
        assert_eq!((skilled.use_bar_min, skilled.use_bar_wait), (0.3, 2.0));
        assert_eq!((skilled.attack, skilled.absorb), (0.9, 0.4));
        assert_eq!(skilled.bar_multiplier, 1.5);
        assert_eq!(skilled.clamp_off_after, 7);
        assert_eq!(
            (skilled.clamp_off_chance, skilled.clamp_off_for),
            (0.25, 15.0)
        );
        // `turnMul` in the file, `TurnMul` in the executable: the compare ignores case.
        assert_eq!(skilled.input[0].turn_mul, 0.4);
        assert_eq!(skilled.input[1].turn_mul, 1.0);
        assert_eq!(skilled.input[2], Input::default());
    }

    #[test]
    fn a_craft_steers_by_the_last_input_row_its_zone_has_reached() {
        let skill = parse(SAMPLE).unwrap().skills[1];
        assert_eq!(skill.input_at(19.9), None);
        assert_eq!(skill.input_at(20.0), Some(&skill.input[0]));
        assert_eq!(skill.input_at(29.9), Some(&skill.input[0]));
        assert_eq!(skill.input_at(60.0), Some(&skill.input[1]));
    }

    #[test]
    fn a_document_without_gameplay_stats_is_none() {
        assert!(parse("<DuelStats><NoviceStats/></DuelStats>").is_none());
    }
}
