//! Wipeout 2048's `EngineFlare` of `feisar2048/3` against what the original's draws carry
//! (`docs/ghidra/functions/vita-2048-eu-v104/hull-colour.md`, "The engine additive draws").
//!
//! **`#[ignore]`d and never run in CI.** It needs the extracted 2048 package.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-mesh --run-ignored all \
//!     -E 'test(/^psp2_engine_flare_ground_truth::/)'
//! ```

use oag_mesh::mesh::{groups, rcs::psp2};

const ARCHIVE: &str = "../../data/extracted/vita/PCSF00007/base/PSP2/data.psarc";
const DIR: &str = "data/art/published/Ships/feisar2048/3";

fn read(name: &str) -> Option<Vec<u8>> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(ARCHIVE);
    if !path.exists() {
        assert!(
            std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
            "OAG_REQUIRE_GAME_DATA is set but {} is missing",
            path.display()
        );
        println!("skipping: {} not present", path.display());
        return None;
    }
    let mut archive = oag_assets::psarc::Archive::open_file(&path).expect("opens");
    Some(
        archive
            .read_path(&format!("{DIR}/{name}"))
            .unwrap_or_else(|e| panic!("{name}: {e}")),
    )
}

/// The captured draws put the flare shapes at their node binds, not at the `Engine Flare` locator:
/// the main group's first shape at (0, 0.592, -5.999), the boost group's at (0.523, -0.027, -5.343).
#[test]
#[ignore = "needs the extracted 2048 package"]
fn the_flare_groups_sit_at_their_node_binds() {
    let (Some(model), Some(vex)) = (read("engineflare.rcsmodel"), read("EngineFlare.vex")) else {
        return;
    };
    let origins = groups::psp2_origins(&model, &vex, &["ef_Main", "ef_Boost"]).expect("reads");
    let main = origins[0].expect("ef_Main has a shape");
    let boost = origins[1].expect("ef_Boost has a shape");
    for (what, origin, want) in [
        ("main", main, [0.0, 0.592, -5.999]),
        ("boost", boost, [0.523, -0.027, -5.343]),
    ] {
        let off = origin - oag_core::math::Vec3::from_array(want);
        assert!(off.length() < 0.01, "{what} {origin:?}");
    }
}

/// The capture's flare vertices carry `VertexColour1` alpha `0xbb` (0.733); the program reads it as
/// the flame's ramp, so the built model must keep it in the colour's alpha.
#[test]
#[ignore = "needs the extracted 2048 package"]
fn the_flare_vertices_keep_their_alpha_ramp() {
    let Some(model) = read("engineflare.rcsmodel") else {
        return;
    };
    let (built, _) = psp2::build("flare", &model, None, &mut |_| None).expect("builds");
    let ramp = built
        .vertices
        .iter()
        .filter(|v| (v.colour[3] - 0.733).abs() < 0.01)
        .count();
    assert!(ramp > 0, "no vertex carries the 0xbb ramp");
}
