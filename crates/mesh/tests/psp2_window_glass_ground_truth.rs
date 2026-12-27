//! 2048's reflective windows on Metropia: each family draws its own window picture, not its glow
//! mask, and the model carries the circuit's baked sky map
//! (`docs/formats/2048-material-params.md`, "The reflective windows").
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this project does not ship.

use std::path::Path;

use oag_mesh::mesh::material::Reflection;
use oag_mesh::mesh::rcs::psp2;
use oag_mesh::mesh::{Model, ModelTexture};

const DLC1: &str = "vita/PCSF00007/dlc1/PSP2/dlc1.psarc";
const TRACK: &str = "data/art/published/dlc1/environments/metropia/track.rcsmodel";

fn open() -> Option<oag_assets::psarc::Archive> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../data/extracted")
        .join(DLC1);
    match oag_assets::psarc::Archive::open_file(&path) {
        Ok(archive) => Some(archive),
        Err(_) => {
            assert!(
                std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
                "OAG_REQUIRE_GAME_DATA is set but {} is missing",
                path.display()
            );
            println!("skipping: 2048 is not extracted");
            None
        }
    }
}

/// The window draws of `model`: each with its bound picture and third binding.
fn windows(model: &Model) -> Vec<(&ModelTexture, Option<&ModelTexture>)> {
    model
        .draws
        .iter()
        .chain(&model.alpha_tested_draws)
        .chain(&model.transparent_draws)
        .filter(|draw| {
            draw.range.end > draw.range.start
                && model.vertices[model.indices[draw.range.start as usize] as usize].slots
                    >> oag_mesh::mesh::slots::MATERIAL_SHIFT
                    != 0
        })
        .filter_map(|draw| {
            let v = &model.vertices[model.indices[draw.range.start as usize] as usize];
            let entry = (v.slots >> oag_mesh::mesh::slots::MATERIAL_SHIFT) as usize & 0xffff;
            let glass = model
                .materials
                .get(entry.checked_sub(1)?)
                .is_some_and(|m| matches!(m.reflection, Reflection::Window { glow: true, .. }));
            let at = draw.texture?;
            glass.then(|| {
                (
                    &**model.textures[at].as_ref().expect("bound"),
                    model.pad_masks.get(at).and_then(|m| m.as_deref()),
                )
            })
        })
        .collect()
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn metropias_windows_draw_their_picture_with_a_mask_and_a_baked_sky() {
    let Some(mut archive) = open() else {
        return;
    };
    let blob = archive.read_path(TRACK).expect("ships");
    let (model, report) =
        psp2::build(TRACK, &blob, None, &mut |p| archive.read_path(p).ok()).expect("builds");
    assert_eq!(report.windows_unread, 0, "every window material binds");
    assert!(report.windows_bound >= 13, "{}", report.windows_bound);
    let windows = windows(&model);
    assert!(!windows.is_empty());
    assert!(windows.iter().all(|(_, mask)| mask.is_some()));
    // The `pb_` tower's picture is `wes_windows_d` (128x64); its mask strip is 128x128.
    assert!(
        windows.iter().any(
            |(picture, mask)| (picture.width, picture.height) == (128, 64)
                && mask.is_some_and(|m| m.height == 128)
        ),
        "no draw shows wes_windows_d over its strip mask"
    );
    let map = model.sky_reflection.as_deref().expect("skyParaboloid.gxt");
    assert_eq!(map.len(), 512 * 256 * 4);
    assert!(map.iter().step_by(4).any(|&r| r > 200), "a dim map");
}

/// Sol 2 compiles `glass_2nduv_reflect_glow` without a sky sampler, so it reflects nothing.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn sol_2s_own_compile_of_the_window_reflects_nothing() {
    let Some(mut archive) = open() else {
        return;
    };
    let entry = "data/art/published/dlc1/environments/sol_2/track.rcsmodel";
    let blob = archive.read_path(entry).expect("ships");
    let (model, report) =
        psp2::build(entry, &blob, None, &mut |p| archive.read_path(p).ok()).expect("builds");
    assert!(report.windows_bound > 0);
    let weights: Vec<f32> = model
        .materials
        .iter()
        .filter_map(|m| match m.reflection {
            Reflection::Window {
                weight, glow: true, ..
            } => Some(weight),
            _ => None,
        })
        .collect();
    assert!(!weights.is_empty());
    assert!(weights.iter().all(|&w| w == 0.0), "{weights:?}");
}

/// Sebenco Climb's `glass_2nduvfor_glow` is the same program under its own parameter names.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn sebenco_climbs_twin_of_the_window_binds_too() {
    let Some(mut archive) = open() else {
        return;
    };
    let entry = "data/art/published/dlc1/environments/sebenco_climb/track.rcsmodel";
    let blob = archive.read_path(entry).expect("ships");
    let (_, report) =
        psp2::build(entry, &blob, None, &mut |p| archive.read_path(p).ok()).expect("builds");
    assert_eq!(report.windows_unread, 0, "{}", report.describe());
}
