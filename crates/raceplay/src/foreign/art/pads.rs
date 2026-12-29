//! The two classed weapon pad colours on a track file's own circuit
//! (`docs/formats/track-file.md`, "Pads per race mode").

use oag_mesh::mesh::Model;
use oag_title::weapon_pad::ClassCycles;
use oag_vex::pads::{PadClass, PadVolume};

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

/// Colours each untextured plate of `plates` by the class of the pad of `volumes` it lies on,
/// the nearest to the middle of its triangles. A textured plate is the author's picture.
pub fn colour_plates(plates: &mut Model, volumes: &[PadVolume]) {
    let draws = plates
        .draws
        .iter()
        .chain(&plates.alpha_tested_draws)
        .chain(&plates.transparent_draws)
        .filter(|d| d.texture.is_none());
    for draw in draws {
        let range = draw.range.start as usize..draw.range.end as usize;
        let Some(indices) = plates.indices.get(range) else {
            continue;
        };
        let mut middle = [0.0f32; 3];
        for &i in indices {
            let at = plates.vertices[i as usize].position;
            middle = std::array::from_fn(|k| middle[k] + at[k] / indices.len() as f32);
        }
        let distance = |v: &PadVolume| -> f32 {
            (0..3)
                .map(|k| (v.to_world[12 + k] - middle[k]).powi(2))
                .sum()
        };
        let Some(colour) = volumes
            .iter()
            .min_by(|a, b| distance(a).total_cmp(&distance(b)))
            .and_then(|v| class_colour(v.set.class, 0.0))
        else {
            continue;
        };
        for &i in indices {
            plates.vertices[i as usize].colour[..3].copy_from_slice(&colour);
        }
    }
}
