//! 2048's reflective windows on Metropia: each family draws its own window picture, not its glow
//! mask, and the model carries the circuit's baked sky map
//! (`docs/formats/2048-material-params.md`, "The reflective windows").
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this project does not ship.

use std::path::Path;

use oag_mesh::mesh::material::{Lighting, Reflection};
use oag_mesh::mesh::rcs::psp2;
use oag_mesh::mesh::{Model, ModelTexture};

const DLC1: &str = "vita/PCSF00007/dlc1/PSP2/dlc1.psarc";
/// The base package, which holds the pictures of Chenghou Project.
const BASE: &str = "vita/PCSF00007/base/PSP2/data.psarc";
const TRACK: &str = "data/art/published/dlc1/environments/metropia/track.rcsmodel";

fn open() -> Option<oag_assets::psarc::Archive> {
    open_package(DLC1)
}

fn open_package(package: &str) -> Option<oag_assets::psarc::Archive> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../data/extracted")
        .join(package);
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

/// Whether a vertex's entry is a window with a lit-pane glow.
fn is_window(model: &Model, bits: u32) -> bool {
    let entry = (bits >> oag_mesh::mesh::slots::MATERIAL_SHIFT) as usize & 0xffff;
    entry
        .checked_sub(1)
        .and_then(|at| model.materials.get(at))
        .is_some_and(|m| matches!(m.reflection, Reflection::Window { glow: true, .. }))
}

/// Metropia's shop signs name no picture: each is its `Colour` uniform, unlit
/// (`docs/formats/rcsmaterial.md`, "2048's signs without a picture").
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn metropias_signs_draw_their_colour_unlit() {
    let Some(mut archive) = open() else {
        return;
    };
    let blob = archive.read_path(TRACK).expect("ships");
    let (model, _) =
        psp2::build(TRACK, &blob, None, &mut |p| archive.read_path(p).ok()).expect("builds");
    let mut colours = std::collections::BTreeSet::new();
    for draw in model.draws.iter().filter(|d| !d.range.is_empty()) {
        let Some(picture) = draw.texture.and_then(|at| model.textures[at].as_deref()) else {
            continue;
        };
        if picture.label != "constant diffuse 02ab9f07" {
            continue;
        }
        let texels = picture.to_rgba().expect("rgba");
        colours.insert([texels[0], texels[1], texels[2]]);
        let look = usize::from(draw.look.index).checked_sub(1).expect("a look");
        assert_eq!(model.looks[look].lighting, Lighting::UNLIT);
    }
    assert!(
        colours.contains(&[255, 0, 0]),
        "the red letters: {colours:?}"
    );
    assert!(colours.len() > 5, "{colours:?}");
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
    // The programs weigh the sky by one minus the picture's alpha; an opaque draw's coverage is the
    // picture's red otherwise, which reflects the sky off the walls between the panes too.
    let mut panes = 0;
    for v in &model.vertices {
        if is_window(&model, v.slots) {
            assert_eq!((v.slots >> 3) & 3, 3, "a pane reads its picture's alpha");
            panes += 1;
        }
    }
    assert!(panes > 300, "{panes}");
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

/// Every window vertex carries the packed `Uv1_Uv2` in order: the facade's pair, then the mask's.
/// The file's `Uv1` entry points at the second pair on most of them.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_window_reads_its_picture_at_the_packed_inputs_first_pair() {
    let (Some(mut first), Some(mut second)) = (open(), open_package(BASE)) else {
        return;
    };
    let mut read = |p: &str| first.read_path(p).or_else(|_| second.read_path(p)).ok();
    for circuit in ["chenghou_project", "metropia"] {
        let entry = format!("data/art/published/dlc1/environments/{circuit}/track.rcsmodel");
        let blob = read(&entry).expect("ships");
        let decoded = oag_rcs::rcsmodel::psp2::parse(&blob).expect("parses");
        let window = |s: &&oag_rcs::rcsmodel::psp2::SubMesh| {
            s.material.is_some_and(|m| {
                let name = decoded.materials[m].name.to_ascii_lowercase();
                name.contains("glass_2nduv_reflect") || name.contains("glass_2uv_rgb_reflect_glow")
            })
        };
        let bits = |uv: [f32; 4]| uv.map(f32::to_bits);
        let packed: std::collections::BTreeSet<_> = decoded
            .submeshes
            .iter()
            .filter(window)
            .flat_map(|s| s.packed_texcoords.iter().copied().map(bits))
            .collect();
        assert!(!packed.is_empty(), "{circuit}");
        let (model, _) = psp2::build(&entry, &blob, None, &mut read).expect("builds");
        let mut seen = 0;
        for v in &model.vertices {
            let entry = (v.slots >> oag_mesh::mesh::slots::MATERIAL_SHIFT) as usize & 0xffff;
            let glass = entry
                .checked_sub(1)
                .and_then(|at| model.materials.get(at))
                .is_some_and(|m| matches!(m.reflection, Reflection::Window { glow: true, .. }));
            let [a, b] = v.texcoord;
            let [c, d] = v.texcoord2;
            seen += usize::from(glass && packed.contains(&bits([a, b, c, d])));
            assert!(
                !glass || packed.contains(&bits([a, b, c, d])),
                "{circuit}: {:?} {:?}",
                v.texcoord,
                v.texcoord2
            );
        }
        assert!(seen > 300, "{circuit}: {seen}");
    }
}

/// Tech De Ra's grandstands are glazed with `glasstest`: every pane binds its glass, its second
/// picture and its facing ramp, reads the sky, and takes the second picture at the packed input's
/// second pair.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn tech_de_ras_grandstand_glass_reflects_the_sky_in_its_own_colour() {
    let Some(mut archive) = open_package("vita/PCSF00007/dlc2/PSP2/dlc2.psarc") else {
        return;
    };
    let entry = "data/art/published/DLC1/environments/tech_de_ra/track.rcsmodel";
    let blob = archive.read_path(entry).expect("ships");
    let (model, report) =
        psp2::build(entry, &blob, None, &mut |p| archive.read_path(p).ok()).expect("builds");
    assert_eq!(report.windows_unread, 0, "{}", report.describe());
    assert!(model.sky_reflection.is_some(), "the sky map is loaded");
    let mut colours = Vec::new();
    for draw in &model.transparent_draws {
        let Some(&first) = model.indices.get(draw.range.start as usize) else {
            continue;
        };
        let v = &model.vertices[first as usize];
        let entry = (v.slots >> oag_mesh::mesh::slots::MATERIAL_SHIFT) as usize & 0xffff;
        let Some(row) = entry.checked_sub(1) else {
            continue;
        };
        let is_stand = matches!(
            model.materials[row].reflection,
            Reflection::FresnelWindow { weight, mode } if weight == 1.0 && mode == [0.0, 4.0]
        );
        if !is_stand {
            continue;
        }
        let at = draw.texture.expect("a picture");
        let label = |t: &Option<std::sync::Arc<ModelTexture>>| {
            t.as_ref().expect("bound").label.to_ascii_lowercase()
        };
        assert!(label(&model.textures[at]).contains("glass"));
        assert!(label(&model.pad_masks[at]).contains("bwgradient"));
        assert!(label(&model.wave_maps[at]).contains("glass_fratio"));
        assert_ne!(
            v.slots & oag_mesh::mesh::slots::DEFAULT,
            0,
            "the alpha lane"
        );
        let oag_mesh::mesh::material::Surface::Constants { tint, .. } =
            model.materials[row + 1].surface
        else {
            panic!("the reflection's colour follows");
        };
        colours.push(tint);
    }
    let orange = colours.iter().filter(|c| c[0] > 4.0 * c[2]).count();
    assert_eq!((colours.len(), orange), (16, 8), "{colours:?}");
}
