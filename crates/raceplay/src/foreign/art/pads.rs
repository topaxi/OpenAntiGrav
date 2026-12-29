//! The two classed weapon pad colours on a track file's own circuit
//! (`docs/formats/track-file.md`, "Pads per race mode").

use oag_title::weapon_pad::ClassCycles;
use oag_vex::pads::PadClass;

/// `class`'s colour `seconds` into its cycle, 2048's and Omega's tables clamped to what a flat
/// vertex colour holds: yellow for offensive, green for defensive. `None` for a pad of no class,
/// which keeps the colour it has.
#[must_use]
pub fn class_colour(class: PadClass, seconds: f32) -> Option<[f32; 3]> {
    let cycle = match class {
        PadClass::Offensive => ClassCycles::LINEAGE.offensive,
        PadClass::Defensive => ClassCycles::LINEAGE.defensive,
        PadClass::Other => return None,
    };
    Some(
        cycle
            .colour(seconds.max(0.0) * cycle.keys_per_second)
            .map(|c| c.min(1.0)),
    )
}
