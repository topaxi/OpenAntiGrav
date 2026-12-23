//! HD/Fury's Zone Battle data.

/// HD/Fury's Zone Battle (`SPNitro`, mode `0xd`;
/// `docs/ghidra/functions/ps3-hdfury-eu/zone-battle-rules.md`): `DuelStats_Load` reads
/// `Data\XML\DuelStats.xml`, `Team_LoadHandlingStats` reads the `Zone Battle` handling file on
/// mode `0xd` before the Zone mask (`detonator-hull.md`, "The handling file", 82), and
/// `LightBarrier_Construct` loads the two barrier models. The Racebox's `ZONE TARGET` row opens
/// on 30 (`rpcs3-capture.md`, "Zone Battle: the walk").
pub const ZONE_BATTLE: &oag_title::zone_battle::ZoneBattle = &oag_title::zone_battle::ZoneBattle {
    duel_stats: r"Data\XML\DuelStats.xml",
    handling: Some(oag_title::zone_handling::ZoneHandling {
        entry: oag_title::pre_race::Sourced::measured("/data/ships/zone battle/handlingstats.xml"),
        landing_rebound: crate::race::ZONE_HANDLING.landing_rebound,
        rebound_jump_time: crate::race::ZONE_HANDLING.rebound_jump_time,
    }),
    barrier_models: [
        r"Data\Weapons\lightbarrier_new.vex",
        r"Data\Weapons\lightbarrier_new_shockwave.vex",
    ],
    stage_wrap_to: 0,
    hull_variant: "_n1",
    // The default the original's Racebox opens on (`rpcs3-capture.md`, "Zone Battle: the walk").
    default_target: 30,
    target_slider: Some(r"Data\Plugins\Frontend\Gui\racebox_definition.xml"),
    target_range: None,
};
