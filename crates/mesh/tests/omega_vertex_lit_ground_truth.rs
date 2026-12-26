//! Omega's vertex-lit surfaces (`NOVAColor`, no lightmap) on the two circuits whose shadow side
//! the constant ambient tinted purple.
//!
//! The vertex program lays `scale * rgb^power + bias` on `NOVAColor` and passes its alpha as the
//! sun's mask; the pixel program declares no `constantAmbientColour`
//! (`docs/ghidra/functions/ps4-omega-eu/lightmap-prelit.md`, "The vertex-lit permutation").
//!
//! **The disc-backed test is `#[ignore]`d and never runs in CI.** It needs game content; run with
//! `just test-data`. Dropping the PS4 arm of `psp2`'s `nova_vertex` turns the first test red;
//! dropping its `vertex_lit` gate turns the second red.

use std::collections::BTreeSet;
use std::path::Path;

use oag_assets::psarc::Archive;
use oag_mesh::mesh::material::{AddKind, GlowWeight, Material, Surface};
use oag_mesh::mesh::rcs::psp2;
use oag_mesh::mesh::{DrawCall, Model};
use oag_rcs::rcsmodel::Factor;

const ARCHIVES: [&str; 4] = [
    "ps4/omega-eu/uroot/data00.psarc",
    "ps4/omega-eu/uroot/data01.psarc",
    "ps4/omega-eu/uroot/data02.psarc",
    "ps4/omega-eu/uroot/data04.psarc",
];

fn open() -> Option<Vec<Archive>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/extracted");
    let archives: Vec<Archive> = ARCHIVES
        .iter()
        .filter_map(|a| Archive::open_file(&root.join(a)).ok())
        .collect();
    if archives.len() == ARCHIVES.len() {
        return Some(archives);
    }
    assert!(
        std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
        "OAG_REQUIRE_GAME_DATA is set but Omega is not extracted"
    );
    println!("skipping: Omega not extracted");
    None
}

/// The surface and lighting a draw is drawn with; `Look::index` is the entry plus one, `0` a
/// plain lit surface.
fn look_of(model: &Model, draw: &DrawCall) -> Material {
    match usize::from(draw.look.index).checked_sub(1) {
        Some(at) => model.looks[at],
        None => Material::of(Surface::Lit),
    }
}

#[test]
#[ignore = "needs data/extracted/ps4/omega-eu"]
fn omegas_vertex_lit_surfaces_take_their_nova_colour_and_no_ambient() {
    let Some(mut archives) = open() else {
        return;
    };
    for circuit in ["modesto_heights", "amphiseum"] {
        let entry = format!("data/environments/{circuit}/track.final.rcsmodel");
        let mut read = |p: &str| archives.iter_mut().find_map(|a| a.read_path(p).ok());
        let blob = read(&entry).expect("the circuit ships");
        let decoded = oag_rcs::rcsmodel::psp2::parse(&blob).expect("parses");
        let (model, _) = psp2::build(&entry, &blob, None, &mut read).expect("builds");
        let authored: BTreeSet<[u32; 4]> = decoded
            .submeshes
            .iter()
            .filter(|s| s.lightmap_texcoords.is_empty())
            .flat_map(|s| &s.ps4_nova_colour)
            .map(|c| c.map(u32::from))
            .collect();
        let vertex_lit: Vec<_> = model
            .vertices
            .iter()
            .filter(|v| v.sun_mask >= 2.0)
            .collect();
        assert!(
            vertex_lit.len() > 10_000,
            "{circuit}: {} vertex-lit vertices",
            vertex_lit.len()
        );
        for draw in &model.draws {
            let range = draw.look.vertices.start as usize..draw.look.vertices.end as usize;
            if model.vertices[range].iter().any(|v| v.sun_mask >= 2.0) {
                assert!(
                    !look_of(&model, draw).lighting.ambient,
                    "{circuit}: no constant ambient"
                );
            }
        }
        for v in vertex_lit {
            let byte = |x: f32| (x * 255.0).round() as u32;
            let quad = [
                byte(v.colour[0]),
                byte(v.colour[1]),
                byte(v.colour[2]),
                byte(v.sun_mask - 2.0),
            ];
            assert!(
                authored.contains(&quad),
                "{circuit}: {quad:?} is not an authored NOVAColor"
            );
        }
    }
}

/// Subway's signs, billboards and video screens carry `NOVAColor` that their pixel programs
/// never read: they keep their own shading rather than taking the curve.
#[test]
#[ignore = "needs data/extracted/ps4/omega-eu"]
fn omegas_emissive_materials_are_not_lit_by_their_nova_colour() {
    let Some(mut archives) = open() else {
        return;
    };
    let entry = "Data/environments2048/subway/track.final.rcsmodel";
    let mut read = |p: &str| archives.iter_mut().find_map(|a| a.read_path(p).ok());
    let blob = read(entry).expect("the circuit ships");
    let decoded = oag_rcs::rcsmodel::psp2::parse(&blob).expect("parses");
    let (_, report) = psp2::build(entry, &blob, None, &mut read).expect("builds");
    let lit = decoded
        .submeshes
        .iter()
        .filter(|s| !s.ps4_nova_colour.is_empty() && s.lightmap_texcoords.is_empty())
        .filter(|s| {
            let name = s
                .material
                .map_or("", |m| decoded.materials[m].name.as_str());
            let name = name.to_ascii_lowercase();
            !["fc01_emissive", "fc02_effects", "videoscreen"]
                .iter()
                .any(|f| name.contains(f))
        })
        .count();
    assert!(
        report.nova_vertex_submeshes > 500,
        "the lit surfaces are lit"
    );
    assert!(
        report.nova_vertex_submeshes <= lit,
        "{} vertex-lit submeshes, at most {lit} are of lit materials",
        report.nova_vertex_submeshes
    );
}

/// Moa Therma's Feisar hoardings (`dc_diffusetexturealphaemissive`): the vertex-lit pixel program
/// ends `rgb = D * light + D` and writes the texel's alpha.
#[test]
#[ignore = "needs data/extracted/ps4/omega-eu"]
fn omegas_emissive_alpha_hoardings_add_their_own_picture() {
    let Some(mut archives) = open() else {
        return;
    };
    let entry = "data/environments/03_moa_therma/track.final.rcsmodel";
    let mut read = |p: &str| archives.iter_mut().find_map(|a| a.read_path(p).ok());
    let blob = read(entry).expect("the circuit ships");
    let (model, _) = psp2::build(entry, &blob, None, &mut read).expect("builds");
    assert!(
        model.materials.iter().any(|m| matches!(
            m.surface,
            Surface::EmissiveAdd {
                kind: AddKind::PictureAdd,
                ..
            }
        )),
        "no material adds its picture"
    );
}

/// Signs, billboards and emissive textures: every picture program of the file takes the fog and
/// no light, so the constant ambient must not tint them.
#[test]
#[ignore = "needs data/extracted/ps4/omega-eu"]
fn omegas_fog_only_pictures_draw_unlit() {
    let Some(mut archives) = open() else {
        return;
    };
    let entry = "data/environments/modesto_heights/track.final.rcsmodel";
    let mut read = |p: &str| archives.iter_mut().find_map(|a| a.read_path(p).ok());
    let blob = read(entry).expect("the circuit ships");
    let (_, report) = psp2::build(entry, &blob, None, &mut read).expect("builds");
    assert!(
        report.unlit_picture_submeshes > 10,
        "{} submeshes drew unlit",
        report.unlit_picture_submeshes
    );
}

/// Modesto's lettering (`sign_emissive_glow2uv`): the moving `Texture1` times `VertexColour1`,
/// added to the lit `Texture2`.
#[test]
#[ignore = "needs data/extracted/ps4/omega-eu"]
fn omegas_two_pair_signs_add_their_moving_picture() {
    let Some(mut archives) = open() else {
        return;
    };
    let entry = "data/environments/modesto_heights/track.final.rcsmodel";
    let mut read = |p: &str| archives.iter_mut().find_map(|a| a.read_path(p).ok());
    let blob = read(entry).expect("the circuit ships");
    let (model, _) = psp2::build(entry, &blob, None, &mut read).expect("builds");
    assert!(
        model.materials.iter().any(|m| matches!(
            m.surface,
            Surface::CapScroll {
                weight: GlowWeight::VertexColour,
                ..
            }
        )),
        "no two-pair sign"
    );
}

/// The Amphiseum's light shafts (`dc_lightcone`): HD's cone, additive over the roof, not an
/// opaque wedge of their grey noise.
#[test]
#[ignore = "needs data/extracted/ps4/omega-eu"]
fn omegas_light_cones_draw_hds_cone() {
    let Some(mut archives) = open() else {
        return;
    };
    let entry = "data/environments/amphiseum/track.final.rcsmodel";
    let mut read = |p: &str| archives.iter_mut().find_map(|a| a.read_path(p).ok());
    let blob = read(entry).expect("the circuit ships");
    let (model, _) = psp2::build(entry, &blob, None, &mut read).expect("builds");
    let cones: Vec<_> = model
        .transparent_draws
        .iter()
        .filter(|d| {
            matches!(
                look_of(&model, d).surface,
                Surface::LightCone { gated: false, .. }
            )
        })
        .collect();
    assert!(!cones.is_empty(), "no light cone among the blended draws");
    let added = oag_mesh::mesh::rcs::blend_state(Factor::SrcAlpha, Factor::One);
    assert!(
        cones.iter().all(|d| d.blend_state == Some(added)),
        "additive"
    );
}
