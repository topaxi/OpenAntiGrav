//! Wipeout 2048's `sign_emissive_glow` quads (the start gantry's `billboard8` and the advert
//! hoardings) are drawn as their picture: no vertex colour, lightmap or light.
//!
//! **`#[ignore]`d and never run in CI**; needs `data/extracted/vita/PCSF00007`. Chenghou Project
//! authors a black `NOVAColor` on those meshes and Tech Tower a near-black lightmap, so a loader
//! that applies either draws the gantry black. Drop the `sign_glow` arm in `psp2` and every
//! assertion here fails (`docs/formats/rcsmaterial.md`, "2048's `sign_emissive_glow`").

use std::path::Path;

use oag_mesh::mesh::rcs::psp2;
use oag_mesh::mesh::slots;

/// The `billboard7` and `billboard8` quads of `circuit`, as `(vertex colour, lit, slots)`.
fn quads(archive: &mut oag_assets::psarc::Archive, circuit: &str) -> Vec<([f32; 4], f32, u32)> {
    let blob = archive
        .read_path(&format!("data/art/published/{circuit}/track.rcsmodel"))
        .expect("model");
    let (model, _) =
        psp2::build(circuit, &blob, None, &mut |p| archive.read_path(p).ok()).expect("builds");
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
        if !label.ends_with("/billboard7.gxt") && !label.ends_with("/billboard8.gxt") {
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

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_2048_gantry_and_hoarding_quads_draw_their_picture_alone() {
    let package = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("data/extracted/vita/PCSF00007/base/PSP2/data.psarc");
    if !package.exists() {
        assert!(
            std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
            "OAG_REQUIRE_GAME_DATA is set but {} is missing",
            package.display()
        );
        return;
    }
    let mut archive =
        oag_assets::psarc::Archive::open(package.to_str().expect("utf-8")).expect("opens");
    for circuit in ["DLC1/environments/Chenghou_Project", "environments/tower"] {
        let quads = quads(&mut archive, circuit);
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
}
