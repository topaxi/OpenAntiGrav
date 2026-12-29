//! The two classed weapon pad colours on a track file's own circuit
//! (`docs/formats/track-file.md`, "Pads per race mode").

use oag_mesh::mesh::Model;
use oag_title::weapon_pad::ClassCycles;
use oag_trackfile::art::{Art, ArtMaterial, ArtMesh, Blend, PadPlate, ShadowRole};
use oag_vex::pads::{PadClass, PadVolume};
use oag_vex::vex;

use crate::load::PadsArmed;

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

/// A quad over each classed pad of `volumes`, in its class's colour, for a host that has no pad
/// art and a file that lays no plate. `None` where no pad is classed.
#[must_use]
pub fn class_quads(volumes: &[PadVolume], report: &mut Vec<String>) -> Option<Model> {
    let meshes: Vec<ArtMesh> = volumes
        .iter()
        .filter(|v| v.set.class != PadClass::Other)
        .map(quad)
        .collect();
    let art = Art {
        meshes,
        ..Art::default()
    };
    let mut model = super::pad_model(
        "weapon pad class quads",
        &art,
        Vec::new(),
        PadPlate::Weapon,
        &PadsArmed::default(),
        report,
    )?;
    colour_plates(&mut model, volumes);
    Some(model)
}

/// An untextured plate over the box of `volume`, lifted as the host's pads are.
fn quad(volume: &PadVolume) -> ArtMesh {
    let (min, max) = (volume.min, volume.max);
    let positions = [
        [min[0], min[2]],
        [max[0], min[2]],
        [max[0], max[2]],
        [min[0], max[2]],
    ]
    .map(|[x, z]| vex::transform_point(&volume.to_world, [x, super::HOST_PAD_LIFT, z]))
    .to_vec();
    let up = [volume.to_world[4], volume.to_world[5], volume.to_world[6]];
    ArtMesh {
        name: "pad".to_string(),
        positions,
        normals: vec![up; 4],
        texcoords: vec![[0.0; 2]; 4],
        colours: vec![[1.0; 4]; 4],
        indices: vec![0, 2, 1, 0, 3, 2],
        material: ArtMaterial {
            texture: None,
            blend: Blend::Opaque,
            culled: false,
            lit: false,
            alpha_ref: None,
            glow: None,
            shine: None,
            water: None,
        },
        shadow: ShadowRole::Receive,
        layer: 0,
        scroll: None,
        transform: None,
        pad: Some(PadPlate::Weapon),
        pad_index: None,
        section: None,
        shader: None,
    }
}
