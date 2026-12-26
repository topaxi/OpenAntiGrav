//! Wipeout 2048's curved banners (`nr_greyscale2colour`, on the HD circuits in the DLC packs) draw
//! the art toward the cells at grazing angles, from their own program.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this project does not
//! ship. Run it with `just test-data`.
//!
//! The law is `docs/formats/rcsmaterial.md`, "The curved banners". Drop `psp2::banner_art` or the
//! coordinate hash and the assertions fail.

use oag_mesh::mesh::rcs::psp2;
use oag_mesh::mesh::{Model, slots};
use oag_mesh_render::mesh_render::encode::Program;
use std::path::Path;

/// Each circuit's copy of the material compiled its own law: `(circuit, package, mode, power)`,
/// mode 1 for the `N.V` mix and 2 for the grazing one. Sol 2's power is its authored `Constant1`.
const CIRCUITS: [(&str, &str, f32, Option<f32>); 3] = [
    ("Sol_2", "dlc1", 1.0, None),
    ("Metropia", "dlc1", 2.0, Some(0.0)),
    ("tech_de_ra", "dlc2", 2.0, Some(300.0)),
];

fn build(circuit: &str, package: &str) -> Option<(Model, psp2::Report)> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(format!(
            "data/extracted/vita/PCSF00007/{package}/PSP2/{package}.psarc"
        ));
    if !path.exists() {
        assert!(
            std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
            "OAG_REQUIRE_GAME_DATA is set but {} is missing",
            path.display()
        );
        println!("skipping: {} not present", path.display());
        return None;
    }
    let mut archive =
        oag_assets::psarc::Archive::open(path.to_str().expect("utf-8")).expect("opens");
    let track = format!("data/art/published/DLC1/environments/{circuit}/track.rcsmodel");
    let model = archive.read_path(&track).expect("model");
    Some(psp2::build("circuit", &model, None, &mut |p| archive.read_path(p).ok()).expect("builds"))
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn each_circuits_curved_banners_draw_their_own_compiled_law() {
    for (circuit, package, mode, power) in CIRCUITS {
        let Some((model, _)) = build(circuit, package) else {
            return;
        };
        let rows = oag_mesh_render::mesh_render::encode::rows(&model.materials);
        let entry = rows
            .iter()
            .position(|e| e.program[0] == Program::GreyscaleColour.lane())
            .unwrap_or_else(|| panic!("{circuit}: no banner entry"));
        assert_eq!(rows[entry].program[1], mode, "{circuit}: the mix weight");
        match power {
            Some(power) => assert_eq!(rows[entry].offset, power, "{circuit}: specular power"),
            None => assert!(rows[entry].offset > 1.0, "{circuit}: its authored power"),
        }
        let slot = u32::try_from(entry + 1).expect("small");
        let banner: Vec<_> = model
            .vertices
            .iter()
            .filter(|v| slots::material_index(v.slots) == slot)
            .collect();
        assert!(!banner.is_empty(), "{circuit}: no banner vertex");
        // The two coordinate pairs are the two halves of `cellUV_diffuseUV`, so a vertex whose
        // cells coordinate read the art's pair (or nothing) would match it or sit at zero.
        let apart = banner.iter().filter(|v| v.texcoord != v.texcoord2).count();
        assert!(
            apart * 2 > banner.len(),
            "{circuit}: {apart} of {} banner vertices have distinct pairs",
            banner.len()
        );
    }
}
