//! Which of HD/Fury's authored emitter ranges each race cue is heard in, and what carries it.
//!
//! **A call site names a slot, and the row in that slot is not always the one that describes the
//! cue.** The loader files `GlobalAudioConfig.xml`'s rows under a list of 28 names and the call
//! sites index 33 slots, five more than the list has, so from the fifteenth slot on a site reads
//! another row. [`Slot`] records both (`docs/ghidra/functions/ps3-hdfury-eu/emitter-range.md`,
//! "Which row a call site reads").

use oag_title::CueEmitter::{Craft, CraftOwn, CraftUnlessPlayer, Own, Shot};
use oag_title::{CueEmitter, EmitterRange, EmitterRanges, RangeSource, ShotEmitter};

/// `SoundEmitter_Init` (`0x002fc940`): an emitter nothing else has given a range, as a
/// projectile's is in flight.
const UNSET: EmitterRange = EmitterRange {
    inner: 0.0,
    outer: 200.0,
};

/// The entry [`UNSET`] is looked up under.
const INIT: &str = "SoundEmitter_Init";

/// One slot of the executable's range table.
struct Slot {
    /// The index a call site passes.
    #[cfg_attr(not(test), expect(dead_code, reason = "read by the census"))]
    index: usize,
    /// The row the loader writes there, which is what is heard; empty where no name is stored
    /// and the compiled pair stays.
    loads: &'static str,
    /// The row the call site's index means, by the list with the five names the loader lacks.
    #[cfg_attr(not(test), expect(dead_code, reason = "read by the census"))]
    means: &'static str,
}

const fn slot(index: usize, loads: &'static str, means: &'static str) -> Slot {
    Slot {
        index,
        loads,
        means,
    }
}

const ROCKET_HIT: Slot = slot(1, "RocketHit", "RocketHit");
const MISSILE_HIT: Slot = slot(3, "MissileHit", "MissileHit");
const QUAKE_TRAVEL: Slot = slot(5, "QuakeTravel", "QuakeTravel");
const CANNON_HIT: Slot = slot(7, "CannonHit", "CannonHit");
const PLASMA_HIT: Slot = slot(10, "PlasmaHit", "PlasmaHit");
/// `DetonatorBomb_Detonate`'s.
const BOMB_BLAST: Slot = slot(15, "LightBarrierProximity", "DetBombHit");
/// `DetonatorMine_Explode`'s.
const MINE_BLAST: Slot = slot(22, "Turbo", "DetonatorMineHit");
/// The leech's energy, `0x00153854`.
const LEECH_ENERGY: Slot = slot(24, "ShipEngine", "LeachLeaching");
/// The craft's own emitter.
const CRAFT: Slot = slot(27, "GenericLarge", "ShipEngine");
/// A rival's explosion.
const RIVAL_BLAST: Slot = slot(29, "", "ShipExplodeNPC");

/// HD/Fury's emitters.
pub(crate) const EMITTER_RANGES: &EmitterRanges = &EmitterRanges {
    source: RangeSource::File(r"Data\sound\GlobalAudioConfig.xml"),
    craft: CRAFT.loads,
    // Read by the gearbox path alone, which HD does not take: its engine is the crossfade, whose
    // emitter's range is unread.
    engine: CRAFT.loads,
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
    ("ROCKET", shot(None, ROCKET_HIT.loads)),
    ("~ROCKETTVL", Own(INIT)),
    ("ROCKEXPLWALL", Own(ROCKET_HIT.loads)),
    ("ROCKEXPLSHIP", Own(ROCKET_HIT.loads)),
    ("MISSILE", shot(None, MISSILE_HIT.loads)),
    ("~MISSILETVL", Own(INIT)),
    // `MissileManager_Update` writes the slot before all three endings.
    ("MISSILEEXPWALL", Own(MISSILE_HIT.loads)),
    ("MISSILEEXPSHIP", Own(MISSILE_HIT.loads)),
    ("SHURIKENEXPL", Own(MISSILE_HIT.loads)),
    ("PLASMA", shot(Some(UNSET), PLASMA_HIT.loads)),
    ("~PLASMATVL", Own(INIT)),
    ("PLASMAHITWALL", Own(PLASMA_HIT.loads)),
    ("CANNON", Craft),
    ("CANNONEXPLWALL", Own(CANNON_HIT.loads)),
    ("CANNONEXPLSHIP", Own(CANNON_HIT.loads)),
    ("QUAKELAUNCH", Craft),
    ("~QUAKETRAVEL", Own(QUAKE_TRAVEL.loads)),
    ("LEACH", Craft),
    ("LEACHFAIL", Craft),
    ("~LEACHATTACH", Craft),
    ("LEACHENERGY", Own(LEECH_ENERGY.loads)),
    ("MINELAUNCH", Craft),
    ("MINEEXPL", Own(MINE_BLAST.loads)),
    ("BOMBEXPL", Own(BOMB_BLAST.loads)),
    // The player's own blast is left as it was.
    ("EXPLBIG", CraftOwn(RIVAL_BLAST.loads)),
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

#[cfg(test)]
mod tests;
