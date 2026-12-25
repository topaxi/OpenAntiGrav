//! Wipeout 2048's `sign_emissive_glow` quads (the start gantry's `billboard8` and the advert
//! hoardings) are drawn as their picture: no vertex colour, lightmap or light.
//!
//! **`#[ignore]`d and never run in CI**; needs `data/extracted/vita/PCSF00007`. Chenghou Project
//! authors a black `NOVAColor` on those meshes and Tech Tower a near-black lightmap, so a loader
//! that applies either draws the gantry black. Drop the `sign_glow` arm in `psp2` and every
//! assertion here fails (`docs/formats/rcsmaterial.md`, "2048's `sign_emissive_glow`").

use std::path::Path;

use crate::lowered::psp2;
use oag_mesh::mesh::slots;
use oag_mesh_render::mesh_render::encode::{self, Program};

/// The `billboard7` and `billboard8` quads of the model at `entry`, as `(vertex colour, lit,
/// slots)`.
fn quads(archive: &mut oag_assets::psarc::Archive, entry: &str) -> Vec<([f32; 4], f32, u32)> {
    let blob = archive.read_path(entry).expect("model");
    let (model, _) =
        psp2::build(entry, &blob, None, &mut |p| archive.read_path(p).ok()).expect("builds");
    let mut out = Vec::new();
    for draw in model
        .draws
        .iter()
        .chain(&model.alpha_tested_draws)
        .chain(&model.transparent_draws)
    {
        let Some(texture) = draw.texture.and_then(|t| model.textures.get(t)?.as_ref()) else {
            continue;
        };
        let label = texture.label.to_ascii_lowercase();
        let stem = label.rsplit('/').next().unwrap_or("");
        if !stem.starts_with("billboard7.") && !stem.starts_with("billboard8.") {
            continue;
        }
        // The `videoscreen_*` quads also name a `billboard7` and are another family.
        if label.contains("objectlibrary") {
            continue;
        }
        for i in draw.range.clone() {
            let v = model.vertices[model.indices[i as usize] as usize];
            out.push((v.colour, v.lit, v.slots));
        }
    }
    out
}

fn assert_picture_alone(circuit: &str, quads: Vec<([f32; 4], f32, u32)>) {
    assert!(!quads.is_empty(), "{circuit}: no billboard quad found");
    for (colour, lit, slot_bits) in quads {
        assert_eq!(colour, [1.0; 4], "{circuit}: the vertex colour is not read");
        assert_eq!(lit, 0.0, "{circuit}: no scene light");
        assert_eq!(
            slot_bits & slots::EMISSIVE,
            slots::EMISSIVE,
            "{circuit}: no ambient, sun or lightmap"
        );
    }
}

/// The archive at `rel` under the repository root, or `None` when the game data is absent.
fn archive(rel: &str) -> Option<oag_assets::psarc::Archive> {
    let package = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel);
    if !package.exists() {
        assert!(
            std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
            "OAG_REQUIRE_GAME_DATA is set but {} is missing",
            package.display()
        );
        return None;
    }
    Some(oag_assets::psarc::Archive::open(package.to_str().expect("utf-8")).expect("opens"))
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_2048_gantry_and_hoarding_quads_draw_their_picture_alone() {
    let Some(mut archive) = archive("data/extracted/vita/PCSF00007/base/PSP2/data.psarc") else {
        return;
    };
    for circuit in ["DLC1/environments/Chenghou_Project", "environments/tower"] {
        let entry = format!("data/art/published/{circuit}/track.rcsmodel");
        assert_picture_alone(circuit, quads(&mut archive, &entry));
    }
}

/// Omega's copy of the same material: its pixel program samples `Texture1` under fog and reads
/// no vertex colour or lightmap either.
#[test]
#[ignore = "needs data/extracted/ps4"]
fn omegas_chenghou_quads_draw_their_picture_alone() {
    let Some(mut archive) = archive("data/extracted/ps4/omega-eu-merged/data01.psarc") else {
        return;
    };
    let entry = "Data/environments/04_chenghou_project/track.final.rcsmodel";
    assert_picture_alone("Omega Chenghou", quads(&mut archive, entry));
}

/// Omega Tower's gantry quad is on `fc06_lambert_emissive`, whose every pixel program ends
/// `picture * (light + 1)` (`docs/formats/rcsmaterial.md`, "Omega's `fc06_lambert_emissive`").
/// Its lightmap is near black, so without the add the board is black.
#[test]
#[ignore = "needs data/extracted/ps4"]
fn omegas_tower_gantry_quad_adds_its_own_picture() {
    let Some(mut archive) = archive("data/extracted/ps4/omega-eu-merged/data00.psarc") else {
        return;
    };
    let entry = "Data/environments2048/tower/track.final.rcsmodel";
    let blob = archive.read_path(entry).expect("model");
    let (model, _) =
        psp2::build(entry, &blob, None, &mut |p| archive.read_path(p).ok()).expect("builds");
    let rows = encode::rows(&model.materials);
    let mut seen = 0;
    for draw in model
        .draws
        .iter()
        .chain(&model.alpha_tested_draws)
        .chain(&model.transparent_draws)
    {
        let Some(texture) = draw.texture.and_then(|t| model.textures.get(t)?.as_ref()) else {
            continue;
        };
        if !texture.label.to_ascii_lowercase().contains("/billboard8.") {
            continue;
        }
        let first = &model.vertices[model.indices[draw.range.start as usize] as usize];
        let row = (slots::material_index(first.slots) as usize)
            .checked_sub(1)
            .and_then(|i| rows.get(i))
            .expect("the gantry quad has a glow-table row");
        assert_eq!(row.program, [Program::PictureAdd.lane(), 3.0]);
        seen += 1;
    }
    assert!(seen > 0, "no billboard8 quad found");
}
