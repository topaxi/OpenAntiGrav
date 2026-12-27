//! The laws of 2048's Tech De Ra materials, checked on the model the walk of
//! `psp2_glow_ground_truth` builds (`docs/formats/2048-material-params.md`, "Tech De Ra's own
//! programs" and "A picture times its colour").

use oag_mesh::mesh::Model;
use oag_rcs::rcsmaterial::name_hash;
use oag_rcs::rcsmodel::psp2;

fn stem(material: &psp2::material::Material) -> String {
    let file = material.name.rsplit('/').next().unwrap_or_default();
    file.trim_end_matches(".rcsmaterial").to_ascii_lowercase()
}

/// The families that multiply their picture by `ColourTint` bind a picture whose brightest texel
/// is no lighter than the tint. Drop a family from `bind`'s table and its picture stays bare.
/// Returns how many tinted materials the circuit draws.
fn tints(entry: &str, parsed: &psp2::Model, model: &Model) -> usize {
    let mut seen = 0;
    for (index, material) in parsed.materials.iter().enumerate() {
        if ![
            "fc06_lambert_simple_coltint",
            "lambert_coltint",
            "diffuse_colourtint",
        ]
        .contains(&stem(material).as_str())
            || !parsed.submeshes.iter().any(|s| s.material == Some(index))
        {
            continue;
        }
        let tint = material
            .param(name_hash("ColourTint"))
            .expect("a tinted family authors its tint");
        let picture = material
            .diffuse_texture()
            .expect("a tinted family names its picture")
            .to_ascii_lowercase();
        let picture = picture.rsplit('/').next().expect("a file name");
        let bound = model.textures.iter().flatten().any(|t| {
            let label = t.label.to_ascii_lowercase();
            if !label.starts_with("picture tint") || !label.contains(picture) {
                return false;
            }
            let texels = t.to_rgba().expect("a baked picture is RGBA");
            let mut brightest = [0u8; 3];
            for texel in texels.as_chunks::<4>().0 {
                for (most, byte) in brightest.iter_mut().zip(texel) {
                    *most = (*most).max(*byte);
                }
            }
            brightest
                .iter()
                .zip(&tint)
                .all(|(&byte, tint)| (f32::from(byte) / 255.0).powi(2) <= tint + 0.01)
        });
        assert!(bound, "{entry}: material {index} draws {picture} untinted");
        seen += 1;
    }
    seen
}

/// Checks `model`, built from `entry`, and returns how many tinted materials it draws.
pub fn check(entry: &str, parsed: &psp2::Model, model: &Model) -> usize {
    tints(entry, parsed, model)
}
