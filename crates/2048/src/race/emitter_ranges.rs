//! Which of 2048's authored emitter ranges each race cue is heard in, and what carries it.
//!
//! The executable hashes the names of `GlobalAudioConfig.xml`'s `<EmitterRadii>` into a table and
//! every call site takes its pair by index
//! (`docs/ghidra/functions/vita-2048-eu-v104/emitter-range.md`, "Who uses which range"). The
//! numbers are the disc's and are read from it; what is here is which call site takes which row.

use oag_title::CueEmitter::{
    Craft, CraftOwn, CraftUnlessPlayer, Manager, Own, PlayerManager, Shot,
};
use oag_title::{CueEmitter, EmitterRange, EmitterRanges, RangeSource, ShotEmitter};

/// `SoundEmitter_Init` (`0x81260924`): an emitter nothing else has given a range.
const UNSET: EmitterRange = EmitterRange {
    inner: 0.0,
    outer: 200.0,
};

/// 2048's emitters.
pub const EMITTER_RANGES: &EmitterRanges = &EmitterRanges {
    source: RangeSource::File(r"Data\audio\sound\GlobalAudioConfig.xml"),
    // Both are written every frame (`0x812cb4da`).
    craft: "ShipEngine",
    engine: "ShipEngine",
    compiled: EmitterRange {
        inner: 30.0,
        outer: 300.0,
    },
    fixed: &[],
    // Its `<Ship>` pair is 1.0 to 1.0: the same curve as the global one.
    ship_gamma: false,
    cues: CUES,
};

const CUES: &[(&str, CueEmitter)] = &[
    (
        "ROCKET",
        Shot(ShotEmitter {
            charging: None,
            flying: "RocketFire",
            ended: "RocketHit",
        }),
    ),
    ("~ROCKETTVL", Own("RocketFire")),
    ("ROCKEXPLWALL", Own("RocketHit")),
    ("ROCKEXPLSHIP", Own("RocketHit")),
    (
        "MISSILE",
        Shot(ShotEmitter {
            charging: None,
            flying: "MissileFire",
            ended: "MissileHit",
        }),
    ),
    ("~MISSILETVL", Own("MissileFire")),
    // The Missile pool's endings, `MissileHit` (`0x811f981a`).
    ("MISSILEEXPSHIP", Own("MissileHit")),
    ("SHURIKENEXPL", Own("MissileHit")),
    (
        "PLASMA",
        Shot(ShotEmitter {
            // The bolt's emitter is made at the charge and given no range until the release.
            charging: Some(UNSET),
            flying: "PlasmaFire",
            ended: "PlasmaHit",
        }),
    ),
    ("~PLASMATVL", Own("PlasmaFire")),
    // The craft hit writes no range: the bolt's own stands.
    ("PLASMAHITSHIP", Own("PlasmaFire")),
    ("CANNON", Craft),
    ("NGP_CannonHeavy", Craft),
    ("CANNONEXPLWALL", Own("CannonHit")),
    ("CANNONEXPLSHIP", Own("CannonHit")),
    ("QUAKELAUNCH", Craft),
    ("QUAKEHIT", Craft),
    ("~QUAKETRAVEL", Own("QuakeTravel")),
    ("LEACH", Craft),
    ("LEACHFAIL", Craft),
    ("~LEACHATTACH", Own("LeachFire")),
    ("LEACHENERGY", Own("LeachLeaching")),
    ("SHURIKEN", Craft),
    ("~SHURIKENTRAVEL", Own("GenericLarge")),
    ("REPULSOR", Craft),
    ("MINELAUNCH", Craft),
    // `Ship_PlayDestroyExplosion` (`0x811bc2bc`): the player's blast goes to the manager, a rival's
    // rides its hull on `ShipExplodeNPC`.
    ("EXPLBIG_PC", Manager),
    ("EXPLBIG", CraftOwn("ShipExplodeNPC")),
    ("~SHIP_ONFIRE", Craft),
    ("~SHIELD", Craft),
    // The player's own goes to the manager (`0x811b58cc`), a rival's rides its craft.
    ("TURBO", CraftUnlessPlayer),
    ("WEAPONPICKUP", Craft),
    // An event race posts the pad sounds for the player's craft alone, to the manager
    // (`0x8127296a`, `WeaponPads_TestCraft`; `vita-2048-eu-v104/pad-sounds.md`).
    ("SPEEDUPPAD", PlayerManager),
    ("SPEEDUPPAD_TEAM", PlayerManager),
    ("WEAPONPAD_ACTIVATE", PlayerManager),
    ("WEAPONPAD_OFFENSIVE", PlayerManager),
    ("WEAPONPAD_DEFENSIVE", PlayerManager),
    // `FUN_811c5c3a` posts the local player's contacts to the manager (`0x81263db8`) and a
    // rival's on its emitter.
    (".COLLISIONS", CraftUnlessPlayer),
    (".COLLSHIELD", CraftUnlessPlayer),
    (".GRIND", CraftUnlessPlayer),
    (".GRINDSHIELD", CraftUnlessPlayer),
];
