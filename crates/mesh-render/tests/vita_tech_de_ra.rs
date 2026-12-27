//! The laws of 2048's Tech De Ra materials, checked on the model the walk of
//! `psp2_glow_ground_truth` builds (`docs/formats/2048-material-params.md`, "Tech De Ra's own
//! programs" and "A picture times its colour").

use oag_mesh::mesh::{GpuVertex, Model, TextureSlots, slots};
use oag_mesh_render::mesh_render::encode::{self, Emissive, Program};
use oag_rcs::rcsmaterial::name_hash;
use oag_rcs::rcsmodel::psp2;

const TECH_DE_RA: &str = "dlc1/environments/tech_de_ra/track";

fn stem(material: &psp2::material::Material) -> String {
    let file = material.name.rsplit('/').next().unwrap_or_default();
    file.trim_end_matches(".rcsmaterial").to_ascii_lowercase()
}

/// Every draw's texture slot, table row and first vertex, where its row runs `program`.
fn drawn(model: &Model, program: Program) -> Vec<(usize, Emissive, GpuVertex)> {
    let rows = encode::rows(&model.materials);
    [
        &model.draws,
        &model.alpha_tested_draws,
        &model.transparent_draws,
    ]
    .into_iter()
    .flatten()
    .filter(|d| !d.range.is_empty())
    .filter_map(|draw| {
        let v = model.vertices[model.indices[draw.range.start as usize] as usize];
        let row = rows[(slots::material_index(v.slots) as usize).checked_sub(1)?];
        (row.program[0] == program.lane()).then_some((draw.texture?, row, v))
    })
    .collect()
}

fn label(slots: &TextureSlots, at: usize) -> String {
    slots
        .get(at)
        .and_then(Option::as_ref)
        .map_or_else(String::new, |t| t.label.to_ascii_lowercase())
}

fn close(got: &[f32], want: &[f32]) -> bool {
    got.len() == want.len() && got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-3)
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
            "uvanim_diffuse_emissive_coltint",
            "uvanim_diffuse_emissive_coltint_bloom",
        ]
        .contains(&stem(material).as_str())
            || !parsed.submeshes.iter().any(|s| s.material == Some(index))
        {
            continue;
        }
        let tint = material
            .param(name_hash("ColourTint"))
            .or_else(|| material.param(name_hash("Diffusecolourtint")))
            .expect("a tinted family authors its tint");
        if tint.iter().take(3).all(|&c| c == 1.0) {
            continue;
        }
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

/// The clouds bind both pictures and their mask with the record's rates, cover by the mask and
/// carry the mask's own coordinate pair; the haze shifts its picture by the noise, unlit and cut
/// out by its own alpha. Drop `clouds` or `haze` from `psp2::fragment_clock` and this fails.
fn clouds_and_haze(model: &Model) {
    let clouds = drawn(model, Program::CloudOverlay);
    assert_eq!(clouds.len(), 20, "cloud sheets");
    for (slot, row, v) in clouds {
        assert!(close(&row.tint, &[0.5112, 0.3662, 0.2202]), "{row:?}");
        assert!(
            close(
                &[row.scale, row.program[1], row.offset],
                &[0.05, 0.02, 0.06]
            ),
            "{row:?}"
        );
        assert!(label(&model.textures, slot).contains("cloud_01"));
        assert!(label(&model.pad_masks, slot).contains("cloud_02"));
        assert!(label(&model.lightmaps, slot).contains("cloud_mask_02"));
        assert_ne!(v.slots & slots::ALPHA_FROM_SECOND, 0, "covers by its mask");
        assert_ne!(v.texcoord, v.texcoord2, "the mask has its own pair");
    }
    let hazes = drawn(model, Program::HeatHaze);
    assert_eq!(hazes.len(), 35, "haze sheets");
    for (slot, row, v) in hazes {
        assert!(close(&row.tint, &[1.0; 3]), "{row:?}");
        assert!(
            close(&[row.offset, row.scale, row.program[1]], &[1.0, 1.1, 0.85]),
            "{row:?}"
        );
        assert!(label(&model.pad_masks, slot).contains("fractal_noise"));
        let unlit = slots::NO_AMBIENT | slots::NO_SUN;
        assert_eq!(v.slots & unlit, unlit, "reads no light");
        assert_ne!(v.slots & slots::DEFAULT, 0, "cut out by its own alpha");
    }
}

/// The floor's row is its `Colour_Mult`, and its vertices carry `VertexColour1`. Drop
/// `psp2::rock_floor` and this fails.
fn rock_floor(parsed: &psp2::Model, model: &Model) {
    let floors: Vec<_> = drawn(model, Program::RockBlend);
    assert_eq!(floors.len(), 7, "rock floors");
    let authored: Vec<[u8; 4]> = parsed
        .submeshes
        .iter()
        .filter(|s| {
            s.material
                .is_some_and(|m| stem(&parsed.materials[m]) == "tech_de_ra_rock_floor")
        })
        .flat_map(|s| s.vita_vertex_colour1.iter().copied())
        .collect();
    for (slot, row, v) in floors {
        assert!(close(&row.tint, &[0.5732, 0.6992, 0.4683]), "{row:?}");
        assert_eq!(row.scale, 1.0, "the floor, not a blend");
        assert!(label(&model.textures, slot).contains("rocks_01_sand"));
        let carried = [v.texcoord2[0], v.texcoord2[1], v.lightmap_texcoord[0]];
        assert!(
            authored
                .iter()
                .any(|c| close(&carried, &[c[0], c[1], c[2]].map(|b| f32::from(b) / 255.0))),
            "{carried:?} is no authored colour"
        );
    }
}

/// `(picture, second lane, exponent, specular colour, fourth picture, row offset and scale)` of
/// the three families on the Phong row that carry no shadow-light lobe. Drop one from
/// `psp2::nova_phong` and this fails.
fn plain_phong(model: &Model) {
    let drawn = drawn(model, Program::VitaPhongSpecPow);
    for (picture, lane, exponent, specular, fourth, lanes, count) in [
        (
            "solarstation_main_colour",
            8.0,
            100.0,
            0.1207,
            "",
            [0.0, 0.0],
            6,
        ),
        (
            "solarstation_main_colour",
            8.0,
            50.0,
            0.0341,
            "",
            [0.0, 0.0],
            3,
        ),
        (
            "tunnel_rock_panels_light_emmisive",
            12.0,
            32.0,
            1.0,
            "",
            [0.0, 0.0],
            6,
        ),
        (
            "bluewhite_band_colour_spec",
            13.0,
            50.0,
            1.0,
            "picture tint",
            [-1.5, 0.25],
            4,
        ),
    ] {
        let found = drawn
            .iter()
            .filter(|(slot, row, v)| {
                label(&model.textures, *slot).contains(picture)
                    && row.program[1] == lane
                    && v.specular_exponent == exponent
                    && close(&row.tint, &[specular; 3])
                    && label(&model.wave_maps, *slot).starts_with(fourth)
                    && close(&[row.offset, row.scale], &lanes)
            })
            .count();
        assert_eq!(found, count, "{picture} at exponent {exponent}");
    }
}

/// Checks `model`, built from `entry`, and returns how many tinted materials it draws.
pub fn check(entry: &str, parsed: &psp2::Model, model: &Model) -> usize {
    let path = entry.to_ascii_lowercase();
    if path.contains(TECH_DE_RA) {
        clouds_and_haze(model);
        rock_floor(parsed, model);
        plain_phong(model);
    }
    tints(entry, parsed, model)
}
