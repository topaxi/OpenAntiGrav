//! Which screen flash a weapon's detonation and a craft's destruction start.

/// The `ScreenFlash_Start` kind a weapon's detonation starts, or `None` for
/// one that starts none - split out of a race's `ignite_blast` so every row is
/// asserted without a disc, the way [`blast_for`](crate::weapon_fx::blast::blast_for) is.
///
/// Each row is one caller of `ScreenFlash_Start` (`0x088f00c0`), read:
///
/// - **Rocket**: kind 0 from `Rocket_SpawnCraftExplosion_q` (`0x0886ed34`), a
///   craft hit only. `Rocket_Update`'s two track branches call no flash, so a
///   track hit washes nothing.
/// - **Missile**: kind 0 from `Missile_SpawnExplosion` (`0x08868d50`), every
///   ending.
/// - **Shuriken**: kind 0 from the teardown `FUN_08870c78`, every ending.
/// - **Plasma**: kind 1 from `PlasmaBlast_Construct` (`0x0885fd90`).
/// - **Bomb**: kind 3 from `BombBlast_Construct` (`0x08872078`).
/// - **Mine**: kind 8 from `Mine_SpawnExplosion` (`0x08867f1c`).
/// - **Cannon, Quake, the rest**: none from here. The Quake flashes from its
///   own per-tick update (`ride_front` and its caller).
///
/// The Repulser's kind 2 comes from `Repulser_SpawnWaves` (`0x08876300`) when
/// its waves start, which a race raises as the waves spawn.
pub(crate) fn flash_for(
    kind: oag_tables::weapons::Weapon,
    struck: bool,
) -> Option<oag_fx::flash::Kind> {
    use oag_fx::flash;
    use oag_tables::weapons::Weapon;
    match kind {
        Weapon::Rocket if struck => Some(flash::BLAST),
        Weapon::Missile | Weapon::Shuriken => Some(flash::BLAST),
        Weapon::Plasma => Some(flash::PLASMA),
        Weapon::Bomb => Some(flash::BOMB),
        Weapon::Mine => Some(flash::MINE),
        _ => None,
    }
}

/// The wash a wreck's big blast throws (`FUN_088407b0`): kind 7 for the local player's craft,
/// else kind 0.
pub(crate) fn blown_kind(slot: usize, player: usize) -> oag_fx::flash::Kind {
    if slot == player {
        oag_fx::flash::PLAYER_DESTROYED
    } else {
        oag_fx::flash::BLAST
    }
}
