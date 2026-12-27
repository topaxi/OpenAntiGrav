//! HD's curved trackside banners, from the material record to the vertex.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this
//! project does not ship. Run with `just test-data`, or only this file:
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-mesh-render --run-ignored all \
//!     -E 'test(/^hd_banner_art_ground_truth::/)'
//! ```
//!
//! The two programs are on `docs/formats/rcsmaterial.md`, "The curved banners". This checks
//! that each real circuit reaches its program with the team's art as the picture and the
//! pattern or noise as the second binding, on the two halves of the vertex's `float4`.

use crate::archive_cache;
use oag_mesh::mesh::{self, Model, slots};
use oag_mesh_render::mesh_render::encode::{self, Program};

/// The model-wide material slots drawn by `program`, with the entry's alpha scale.
fn drawn_by(model: &Model, program: Program) -> Vec<(u16, f32)> {
    let mut bound = Vec::new();
    for draw in model.draws.iter().chain(&model.transparent_draws) {
        let Some(slot) = draw.texture else { continue };
        let first = model.indices[draw.range.start as usize] as usize;
        let index = slots::material_index(model.vertices[first].slots) as usize;
        if index == 0 {
            continue;
        }
        let row = encode::row(&model.materials[index - 1]);
        if row.program[0] == program.lane() {
            bound.push((slot as u16, row.scale));
        }
    }
    bound.sort_by_key(|(slot, _)| *slot);
    bound.dedup_by_key(|(slot, _)| *slot);
    bound
}

/// Every vertex of the draws that bind `slot`, as `(art, other)` coordinates.
fn coordinates(model: &Model, slot: u16) -> Vec<([f32; 2], [f32; 2])> {
    model
        .draws
        .iter()
        .chain(&model.transparent_draws)
        .filter(|d| d.texture == Some(slot.into()))
        .flat_map(|d| &model.indices[d.range.start as usize..d.range.end as usize])
        .map(|i| {
            let v = &model.vertices[*i as usize];
            (v.texcoord, [v.lightmap_texcoord[0], v.lightmap_texcoord[1]])
        })
        .collect()
}

fn label(slots: &mesh::TextureSlots, slot: u16) -> String {
    slots[usize::from(slot)]
        .as_ref()
        .map_or_else(String::new, |t| t.label.to_ascii_lowercase())
}

/// Builds `path` off the disc and checks `slot` is one banner of `program`. The reversed
/// circuit's pictures live in the forward circuit's archive, so reads fall back to it.
fn check(
    archive: &str,
    path: &str,
    program: Program,
    slot: u16,
    art: &str,
    other: &str,
    alpha: f32,
) {
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let spec = format!("{}:PS3_GAME/USRDIR/{archive}", image.display());
    let shared = format!("{}:PS3_GAME/USRDIR/DATA02.PSARC", image.display());
    let Some(data) = archive_cache::read(&spec, path) else {
        return;
    };
    let geometry = mesh::rcs::sibling_geometry(&spec, path, &data).expect("the sibling geometry");
    let (model, report) = mesh::rcs::build_scene(
        path,
        &data,
        &geometry,
        &mut |name| archive_cache::read(&spec, name).or_else(|| archive_cache::read(&shared, name)),
        oag_display::scene_store::SceneStore::default(),
    )
    .expect("the scene builds");
    assert_eq!(report.banner_art_unread, 0, "every banner slot reads");
    assert!(report.banner_art_bound > 0);
    let bound = drawn_by(&model, program);
    let Some(&(_, scale)) = bound.iter().find(|(s, _)| *s == slot) else {
        panic!("slot {slot} is not drawn by its program: {bound:?}");
    };
    assert_eq!(scale, alpha, "the entry's scale is the record's alpha");
    let picture = label(&model.textures, slot);
    let second = label(&model.lightmaps, slot);
    assert!(picture.contains(art), "art {picture}");
    assert!(second.contains(other), "other {second}");
    let pairs = coordinates(&model, slot);
    assert!(!pairs.is_empty());
    assert!(
        pairs.iter().any(|(art, other)| art != other),
        "the two halves of the float4 are different coordinates"
    );
}

#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn sol_2s_banners_draw_the_auricom_art_through_the_honeycomb() {
    check(
        "DATA02.PSARC",
        "/data/environments/12_sol_2/track.vex",
        Program::GreyscaleColour,
        84,
        "auricom_landscape",
        "reflectcells",
        0.0,
    );
}

#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn ubermalls_banners_draw_the_qirex_art_through_the_noise() {
    check(
        "DATA03.PSARC",
        "/data/environments/05_ubermall/track_reversed.vex",
        Program::LcdStrips,
        623,
        "qirex02_flat",
        "animgradient_noisergb",
        0.75,
    );
}
