//! The real surfaces of the scrolled two-picture families, drawn at two clocks: each frame must
//! differ where the surface is (`docs/formats/rcsmaterial.md`, "The light strips", "The
//! waterfall" and "The second hologram"; Omega's and 2048's own programs).
//!
//! **`#[ignore]`d and never run in CI.** It needs game content; run with `just test-data`. The
//! surface's own geometry is laid flat in clip space, so the frame is its texture coordinates
//! and pictures and nothing else of the circuit. Skips when there is no adapter.

use std::path::Path;

use oag_assets::psarc::Archive;
use oag_mesh::mesh::material::Surface;
use oag_mesh::mesh::{Model, slots};
use oag_mesh_render::mesh_render::Scene;

use crate::hd_cap_scroll_lit_path::frame_drawer;
use crate::lowered::psp2;

const OMEGA: [&str; 9] = [
    "ps4/omega-eu-patch/uroot/data09.psarc",
    "ps4/omega-eu-patch/uroot/data08.psarc",
    "ps4/omega-eu-patch/uroot/data07.psarc",
    "ps4/omega-eu-patch/uroot/data05.psarc",
    "ps4/omega-eu/uroot/data00.psarc",
    "ps4/omega-eu/uroot/data01.psarc",
    "ps4/omega-eu/uroot/data02.psarc",
    "ps4/omega-eu/uroot/data03.psarc",
    "ps4/omega-eu/uroot/data04.psarc",
];
const VITA: [&str; 2] = [
    "vita/PCSF00007/dlc1/PSP2/dlc1.psarc",
    "vita/PCSF00007/base/PSP2/data.psarc",
];

fn build(archives: &[&str], entry: &str) -> Option<Model> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/extracted");
    let mut open: Vec<_> = archives
        .iter()
        .filter_map(|a| Archive::open_file(&root.join(a)).ok())
        .collect();
    if open.len() != archives.len() {
        assert!(
            std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
            "OAG_REQUIRE_GAME_DATA is set but {archives:?} is not extracted"
        );
        println!("skipping: not extracted");
        return None;
    }
    let mut read = |p: &str| open.iter_mut().find_map(|a| a.read_path(p).ok());
    let blob = read(entry).expect("the circuit ships");
    Some(
        psp2::build(entry, &blob, None, &mut read)
            .expect("builds")
            .0,
    )
}

/// Only the first draw of `picture` on a moving entry, its own vertices laid flat in clip space.
pub(crate) fn surface_alone(mut model: Model, picture: &str) -> Model {
    let draw = model
        .draws
        .iter()
        .chain(&model.alpha_tested_draws)
        .chain(&model.transparent_draws)
        .find(|d| {
            let label = d
                .texture
                .and_then(|t| model.textures.get(t)?.as_ref().map(|t| t.label.clone()));
            let vertex = &model.vertices[model.indices[d.range.start as usize] as usize];
            let moving = slots::material_index(vertex.slots)
                .checked_sub(1)
                .and_then(|i| model.materials.get(i as usize))
                .is_some_and(|m| {
                    matches!(
                        m.surface,
                        Surface::TwoScroll { .. }
                            | Surface::EmissiveAdd { .. }
                            | Surface::BubbleFall { .. }
                            | Surface::Waterfall { .. }
                    )
                });
            moving && label.is_some_and(|l| l.contains(picture))
        })
        .cloned()
        .unwrap_or_else(|| panic!("no moving draw of {picture}"));
    let indices: Vec<u32> =
        model.indices[draw.range.start as usize..draw.range.end as usize].to_vec();
    // The two axes the surface spreads over most.
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for &i in &indices {
        for k in 0..3 {
            lo[k] = lo[k].min(model.vertices[i as usize].position[k]);
            hi[k] = hi[k].max(model.vertices[i as usize].position[k]);
        }
    }
    let mut axes = [0, 1, 2];
    axes.sort_by(|&a, &b| (hi[b] - lo[b]).total_cmp(&(hi[a] - lo[a])));
    let (x, y) = (axes[0], axes[1]);
    for v in &mut model.vertices {
        let at = |k: usize| (v.position[k] - lo[k]) / (hi[k] - lo[k]).max(1e-6) * 1.8 - 0.9;
        v.position = [at(x), at(y), 0.5];
        v.normal = [0.0, 0.0, 1.0];
    }
    let t = draw.texture.expect("a picture");
    let one = |maps: &oag_mesh::mesh::TextureSlots| vec![maps.get(t).cloned().flatten()];
    model.textures = one(&model.textures);
    model.lightmaps = one(&model.lightmaps);
    model.pad_masks = one(&model.pad_masks);
    model.wave_maps = one(&model.wave_maps);
    let mut draw = draw;
    draw.range = 0..u32::try_from(indices.len()).expect("few");
    draw.texture = Some(0);
    draw.culled = false;
    draw.bounds = oag_mesh::mesh::Bounds {
        centre: [0.0, 0.0, 0.5],
        radius: 2.0,
    };
    model.indices = indices;
    model.draws = Vec::new();
    model.alpha_tested_draws = Vec::new();
    model.transparent_draws = vec![draw];
    model.centre = [0.0, 0.0, 0.5];
    model.radius = 2.0;
    model
}

/// How many covered pixels of `model` change between clock 0 and `later` seconds on.
pub(crate) fn changed(model: &Model, later: f32) -> Option<usize> {
    let draw = frame_drawer()?;
    let at = |seconds: f32| {
        let mut scene = Scene::off();
        scene.light.enabled = 1.0;
        scene.light.direction = [0.0, 0.0, 1.0];
        scene.light.sun = [0.6; 3];
        scene.light.ambient = [0.4; 3];
        scene.fog.camera = [0.0, 0.0, 100.5];
        scene.time = [seconds; 4];
        draw(model, scene)
    };
    let (start, later) = (at(0.0), at(later));
    Some(
        start
            .chunks(4)
            .zip(later.chunks(4))
            .filter(|(a, b)| a.iter().zip(b.iter()).any(|(a, b)| a.abs_diff(*b) > 8))
            .count(),
    )
}

fn moves(archives: &[&str], entry: &str, picture: &str) {
    let Some(model) = build(archives, entry) else {
        return;
    };
    if let Some(changed) = changed(&surface_alone(model, picture), 0.25) {
        assert!(changed > 16, "{entry} {picture}: {changed} pixels changed");
    }
}

#[test]
#[ignore = "needs data/extracted/ps4/omega-eu and omega-eu-patch"]
fn omegas_light_strips_change_with_the_clock() {
    moves(
        &OMEGA,
        "data/environments/amphiseum/track.final.rcsmodel",
        "dc_lightspage",
    );
}

#[test]
#[ignore = "needs data/extracted/ps4/omega-eu and omega-eu-patch"]
fn omegas_second_hologram_changes_with_the_clock() {
    moves(
        &OMEGA,
        "data/environments/amphiseum/track.final.rcsmodel",
        "advert_a",
    );
}

#[test]
#[ignore = "needs data/extracted/ps4/omega-eu and omega-eu-patch"]
fn omegas_falls_change_with_the_clock() {
    moves(
        &OMEGA,
        "data/environments/01_vineta_k/track.final.rcsmodel",
        "and_waterfoam_blend",
    );
}

/// The base game's copy, whose archive alone holds the circuit's DLC directory.
const VITA_BASE: [&str; 1] = ["vita/PCSF00007/base/PSP2/data.psarc"];

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_dlc_bubble_fall_changes_with_the_clock() {
    moves(
        &VITA,
        "data/art/published/DLC1/environments/Vineta_K/track.rcsmodel",
        "and_bubbles",
    );
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_base_games_bubble_fall_changes_with_the_clock() {
    moves(
        &VITA_BASE,
        "data/art/published/DLC1/environments/Vineta_K/track.rcsmodel",
        "and_bubbles",
    );
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_dlc_falls_change_with_the_clock() {
    moves(
        &VITA,
        "data/art/published/DLC1/environments/Vineta_K/track.rcsmodel",
        "and_waterfoam_blend",
    );
}
