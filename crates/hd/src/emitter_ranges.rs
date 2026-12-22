//! Which of HD/Fury's authored emitter ranges each race cue is heard in, and what carries it.
//!
//! **The entry names here are the ones the executable's table holds in the slot a call site
//! reads, not the ones that describe the cue.** The loader files `GlobalAudioConfig.xml`'s rows
//! under a list of 28 names and the call sites index 33 slots, five more than the list has
//! (`DetBombProximity`, `DetBombHit`, `DetonatorMineHit`, `ShipExplodePC`, `ShipExplodeNPC`), so
//! from the fifteenth slot on a site reads another row
//! (`docs/ghidra/functions/ps3-hdfury-eu/emitter-range.md`, "Which row a call site reads").

use oag_title::CueEmitter::{Craft, CraftOwn, CraftUnlessPlayer, Own, Shot};
use oag_title::{CueEmitter, EmitterRange, EmitterRanges, ShotEmitter};

/// `SoundEmitter_Init` (`0x002fc940`): an emitter nothing else has given a range, as a
/// projectile's is in flight.
const UNSET: EmitterRange = EmitterRange {
    inner: 0.0,
    outer: 200.0,
};

/// The entry [`UNSET`] is looked up under.
const INIT: &str = "SoundEmitter_Init";

/// The craft's slot, 27: the list's last name. The file's `ShipEngine` row lands in slot 24.
const CRAFT: &str = "GenericLarge";

/// HD/Fury's emitters.
pub(crate) const EMITTER_RANGES: &EmitterRanges = &EmitterRanges {
    config: r"Data\sound\GlobalAudioConfig.xml",
    craft: CRAFT,
    engine: CRAFT,
    compiled: EmitterRange {
        inner: 30.0,
        outer: 300.0,
    },
    fixed: &[(INIT, UNSET)],
    // `Ship_Construct` hands the craft's emitter the ships' own table (`0x000df444`).
    ship_gamma: true,
    cues: CUES,
};

/// A launched projectile's emitter, which no site ranges until the shot ends.
const fn shot(charging: Option<EmitterRange>, ended: &'static str) -> CueEmitter {
    Shot(ShotEmitter {
        charging,
        flying: INIT,
        ended,
    })
}

const CUES: &[(&str, CueEmitter)] = &[
    ("ROCKET", shot(None, "RocketHit")),
    ("~ROCKETTVL", Own(INIT)),
    ("ROCKEXPLWALL", Own("RocketHit")),
    ("ROCKEXPLSHIP", Own("RocketHit")),
    ("MISSILE", shot(None, "MissileHit")),
    ("~MISSILETVL", Own(INIT)),
    // `MissileManager_Update` writes slot 3 before all three endings.
    ("MISSILEEXPWALL", Own("MissileHit")),
    ("MISSILEEXPSHIP", Own("MissileHit")),
    ("SHURIKENEXPL", Own("MissileHit")),
    ("PLASMA", shot(Some(UNSET), "PlasmaHit")),
    ("~PLASMATVL", Own(INIT)),
    ("PLASMAHITWALL", Own("PlasmaHit")),
    ("CANNON", Craft),
    ("CANNONEXPLWALL", Own("CannonHit")),
    ("CANNONEXPLSHIP", Own("CannonHit")),
    ("QUAKELAUNCH", Craft),
    ("~QUAKETRAVEL", Own("QuakeTravel")),
    ("LEACH", Craft),
    ("LEACHFAIL", Craft),
    ("~LEACHATTACH", Craft),
    // Slot 24 (`0x00153854`).
    ("LEACHENERGY", Own("ShipEngine")),
    ("MINELAUNCH", Craft),
    // `DetonatorMine_Explode` reads slot 22 and `DetonatorBomb_Detonate` slot 15.
    ("MINEEXPL", Own("Turbo")),
    ("BOMBEXPL", Own("LightBarrierProximity")),
    // Slot 29 has no name, so it keeps the compiled pair. The player's blast is left as it was.
    ("EXPLBIG", CraftOwn("")),
    ("~SHIELD", Craft),
    ("WEAPONPICKUP", Craft),
    // The player's own are posted with no emitter (`cue-variables.md`, the live table).
    ("TURBO", CraftUnlessPlayer),
    ("SPEEDUPPAD", CraftUnlessPlayer),
    // The player's own contacts stay as this port plays them.
    (".COLLISIONS", CraftUnlessPlayer),
    (".COLLSHIELD", CraftUnlessPlayer),
    (".GRIND", CraftUnlessPlayer),
    (".GRINDSHIELD", CraftUnlessPlayer),
];
