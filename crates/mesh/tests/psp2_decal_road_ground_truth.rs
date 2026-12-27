//! 2048's decal road (`fc17_blend_tracksurface_decal_lerp`) carries its `SpecPower` and its
//! normal map, which its program's sun highlight reads
//! (`docs/formats/2048-material-params.md`, "The decal road's sun highlight").
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this project does not ship.

use std::path::Path;

use oag_mesh::mesh::material::Surface;
use oag_mesh::mesh::rcs::psp2;

const ARCHIVE: &str = "vita/PCSF00007/base/PSP2/data.psarc";
const TRACK: &str = "data/art/published/environments/bridge/track.rcsmodel";

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn capital_reachs_decal_road_glints_at_its_authored_power_over_its_normal_map() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../data/extracted")
        .join(ARCHIVE);
    let Ok(mut archive) = oag_assets::psarc::Archive::open_file(&path) else {
        assert!(
            std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
            "OAG_REQUIRE_GAME_DATA is set but {} is missing",
            path.display()
        );
        println!("skipping: 2048 is not extracted");
        return;
    };
    let blob = archive.read_path(TRACK).expect("ships");
    let (model, _) =
        psp2::build(TRACK, &blob, None, &mut |p| archive.read_path(p).ok()).expect("builds");
    let glinting: Vec<usize> = model
        .materials
        .iter()
        .enumerate()
        .filter(|(_, m)| {
            matches!(m.surface, Surface::Tarmac { specular_power, .. } if specular_power == 50.0)
        })
        .map(|(at, _)| at + 1)
        .collect();
    assert!(!glinting.is_empty(), "no road row carries SpecPower 50");
    let road = model
        .draws
        .iter()
        .chain(&model.alpha_tested_draws)
        .chain(&model.transparent_draws)
        .filter(|draw| draw.range.end > draw.range.start)
        .any(|draw| {
            let vertex = &model.vertices[model.indices[draw.range.start as usize] as usize];
            let row = (vertex.slots >> oag_mesh::mesh::slots::MATERIAL_SHIFT) as usize & 0xffff;
            glinting.contains(&row)
                && draw
                    .texture
                    .is_some_and(|at| model.pad_masks.get(at).is_some_and(Option::is_some))
        });
    assert!(road, "no glinting road draw holds a normal map third");
}
