//! How far each of Pure's race cues is heard and what carries it: one radius per call site,
//! none read from a file (`docs/ghidra/functions/psp-pure-usa/emitter-range.md`).

use oag_title::CueEmitter::{Craft, CraftUnlessPlayer, Own};
use oag_title::{CueEmitter, EmitterRange, EmitterRanges, RangeSource};

/// `SoundEmitter_Init`'s radius, which a craft's emitter keeps.
const CRAFT: &str = "200";
/// The exhaust flare's note.
const ENGINE: &str = "200";
const FAR: &str = "600";
const NEAR: &str = "300";

pub(crate) const EMITTER_RANGES: &EmitterRanges = &EmitterRanges {
    source: RangeSource::Executable { gamma: 1.7 },
    craft: CRAFT,
    // Read by the gearbox path alone, which this title does not take.
    engine: ENGINE,
    compiled: ring(200.0),
    fixed: &[
        ("200", ring(200.0)),
        ("300", ring(300.0)),
        ("600", ring(600.0)),
    ],
    ship_gamma: false,
    cues: CUES,
};

const fn ring(outer: f32) -> EmitterRange {
    // Every site writes the outer distance alone; the update is full within a fifth of it.
    EmitterRange {
        inner: outer / 5.0,
        outer,
    }
}

const CUES: &[(&str, CueEmitter)] = &[
    ("ROCKET", Craft),
    ("~ROCKETTVL", Own(FAR)),
    ("ROCKEXPLWALL", Own(FAR)),
    ("ROCKEXPLSHIP", Own(FAR)),
    ("MISSILE", Craft),
    ("~MISSILETVL", Own(FAR)),
    ("MISSILEEXPWALL", Own(FAR)),
    ("MISSILEEXPSHIP", Own(FAR)),
    ("PLASMA", Craft),
    ("~PLASMATVL", Own(FAR)),
    ("PLASMAHITWALL", Own(FAR)),
    ("PLASMAHITSHIP", Own(FAR)),
    ("QUAKELAUNCH", Craft),
    ("~QUAKETRAVEL", Own(FAR)),
    ("QUAKEHIT", Craft),
    ("MINELAUNCH", Craft),
    ("MINEEXPL", Own(NEAR)),
    ("BOMBEXPL", Own(FAR)),
    ("~SHIELD", Craft),
    ("ABSORB", Craft),
    ("EXPLBIG", Craft),
    ("EXPLSMALL", Craft),
    ("SPEEDUPPAD", CraftUnlessPlayer),
    ("TURBO", CraftUnlessPlayer),
    (".COLLISIONS", Craft),
];
