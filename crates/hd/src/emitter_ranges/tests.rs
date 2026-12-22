use super::*;

/// The list with all the names a call site's index counts, as 2048's constructor stores it
/// (without its `ShipExplode2048PC`).
const INDEXED: [&str; 33] = [
    "RocketFire",
    "RocketHit",
    "MissileFire",
    "MissileHit",
    "QuakeLaunch",
    "QuakeTravel",
    "CannonFire",
    "CannonHit",
    "PlasmaCharge",
    "PlasmaFire",
    "PlasmaHit",
    "BombLaunch",
    "BombProximity",
    "BombHit",
    "DetBombProximity",
    "DetBombHit",
    "LightBarrierLaunch",
    "LightBarrierProximity",
    "LightBarrierHit",
    "MineLaunch",
    "MineProximity",
    "MineHit",
    "DetonatorMineHit",
    "LeachFire",
    "LeachLeaching",
    "Turbo",
    "Shield",
    "ShipEngine",
    "ShipExplodePC",
    "ShipExplodeNPC",
    "GenericSmall",
    "GenericMedium",
    "GenericLarge",
];

/// The names HD's executable does not hold.
const LACKING: [&str; 5] = [
    "DetBombProximity",
    "DetBombHit",
    "DetonatorMineHit",
    "ShipExplodePC",
    "ShipExplodeNPC",
];

#[test]
fn every_slot_holds_the_row_the_short_list_puts_there() {
    let stored: Vec<_> = (INDEXED.iter())
        .filter(|name| !LACKING.contains(name))
        .collect();
    assert_eq!(stored.len(), 28);
    for slot in [
        ROCKET_HIT,
        MISSILE_HIT,
        QUAKE_TRAVEL,
        CANNON_HIT,
        PLASMA_HIT,
        BOMB_BLAST,
        MINE_BLAST,
        LEECH_ENERGY,
        CRAFT,
        RIVAL_BLAST,
    ] {
        let loads = stored.get(slot.index).map_or("", |name| name);
        assert_eq!(slot.loads, loads, "slot {}", slot.index);
        assert_eq!(slot.means, INDEXED[slot.index], "slot {}", slot.index);
    }
}
