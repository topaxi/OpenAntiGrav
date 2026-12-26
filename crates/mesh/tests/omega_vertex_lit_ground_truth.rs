//! How Omega's circuits are lit, read off each material's own programs: the vertex-lit
//! (`NOVAColor`, no lightmap) surfaces, the emissive adds, the fog-only pictures, the two-pair
//! sign and the light cones (`docs/ghidra/functions/ps4-omega-eu/lightmap-prelit.md`).
//!
//! **The disc-backed tests are `#[ignore]`d and never run in CI.** They need game content; run
//! with `just test-data`. One test per circuit, one pass over it.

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

struct Circuit {
    blob: Vec<u8>,
    model: Model,
    report: psp2::Report,
}

fn load(entry: &str) -> Option<Circuit> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/extracted");
    let mut archives: Vec<Archive> = ARCHIVES
        .iter()
        .filter_map(|a| Archive::open_file(&root.join(a)).ok())
        .collect();
    if archives.len() != ARCHIVES.len() {
        assert!(
            std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
            "OAG_REQUIRE_GAME_DATA is set but Omega is not extracted"
        );
        println!("skipping: Omega not extracted");
        return None;
    }
    let mut read = |p: &str| archives.iter_mut().find_map(|a| a.read_path(p).ok());
    let blob = read(entry).expect("the circuit ships");
    let (model, report) = psp2::build(entry, &blob, None, &mut read).expect("builds");
    Some(Circuit {
        blob,
        model,
        report,
    })
}

/// The surface and lighting a draw is drawn with; `Look::index` is the entry plus one, `0` a
/// plain lit surface.
fn look_of(model: &Model, draw: &DrawCall) -> Material {
    match usize::from(draw.look.index).checked_sub(1) {
        Some(at) => model.looks[at],
        None => Material::of(Surface::Lit),
    }
}

/// The vertex program lays `scale * rgb^power + bias` on `NOVAColor` and passes its alpha as the
/// sun's mask; the pixel program declares no `constantAmbientColour`.
fn vertex_lit_surfaces_take_their_nova_colour_and_no_ambient(name: &str, circuit: &Circuit) {
    let decoded = oag_rcs::rcsmodel::psp2::parse(&circuit.blob).expect("parses");
    let model = &circuit.model;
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
        "{name}: {} vertex-lit vertices",
        vertex_lit.len()
    );
    for draw in model.draws.iter().chain(&model.alpha_tested_draws) {
        let range = draw.look.vertices.start as usize..draw.look.vertices.end as usize;
        if model.vertices[range].iter().any(|v| v.sun_mask >= 2.0) {
            assert!(
                !look_of(model, draw).lighting.ambient,
                "{name}: no constant ambient"
            );
        }
    }
    let quad: BTreeSet<[u32; 4]> = vertex_lit
        .iter()
        .map(|v| {
            let [r, g, b, _] = v.colour;
            [r, g, b, v.sun_mask - 2.0].map(|c| (c * 255.0).round() as u32)
        })
        .collect();
    assert!(
        quad.is_subset(&authored),
        "{name}: colour and mask are an authored NOVAColor"
    );
}

/// Signs, billboards and emissive textures: every picture program of the file takes the fog and
/// no light, so the constant ambient must not tint them.
fn fog_only_pictures_draw_unlit(circuit: &Circuit) {
    let drawn = circuit.report.unlit_picture_submeshes;
    assert!(drawn > 10, "{drawn} submeshes drew unlit");
}

/// Modesto's lettering (`sign_emissive_glow2uv`): the moving `Texture1` times `VertexColour1`,
/// added to the lit `Texture2`.
fn two_pair_signs_add_their_moving_picture(circuit: &Circuit) {
    assert!(
        circuit.model.materials.iter().any(|m| matches!(
            m.surface,
            Surface::CapScroll {
                weight: GlowWeight::VertexColour,
                ..
            }
        )),
        "no two-pair sign"
    );
}

/// The light shafts (`dc_lightcone`): HD's cone, additive, not an opaque wedge of their grey
/// noise. Returns the colour intensity of the drawn cones.
fn light_cones_draw_hds_cone(circuit: &Circuit) -> Vec<[f32; 3]> {
    let model = &circuit.model;
    let added = oag_mesh::mesh::rcs::blend_state(Factor::SrcAlpha, Factor::One);
    let cones: Vec<_> = model
        .transparent_draws
        .iter()
        .filter_map(|d| match look_of(model, d).surface {
            Surface::LightCone {
                intensity,
                gated: false,
                ..
            } => Some((intensity, d.blend_state)),
            _ => None,
        })
        .collect();
    assert!(!cones.is_empty(), "no light cone among the blended draws");
    assert!(
        cones.iter().all(|(_, blend)| *blend == Some(added)),
        "additive"
    );
    cones.into_iter().map(|(intensity, _)| intensity).collect()
}

#[test]
#[ignore = "needs data/extracted/ps4/omega-eu"]
fn modesto_heights_is_lit_by_its_programs() {
    let Some(circuit) = load("data/environments/modesto_heights/track.final.rcsmodel") else {
        return;
    };
    vertex_lit_surfaces_take_their_nova_colour_and_no_ambient("modesto_heights", &circuit);
    fog_only_pictures_draw_unlit(&circuit);
    two_pair_signs_add_their_moving_picture(&circuit);
}

#[test]
#[ignore = "needs data/extracted/ps4/omega-eu"]
fn amphiseum_is_lit_by_its_programs() {
    let Some(circuit) = load("data/environments/amphiseum/track.final.rcsmodel") else {
        return;
    };
    vertex_lit_surfaces_take_their_nova_colour_and_no_ambient("amphiseum", &circuit);
    let cones = light_cones_draw_hds_cone(&circuit);
    assert!(
        cones.iter().all(|c| *c == [1.0; 3]),
        "no EmmColour: {cones:?}"
    );
}

/// Talon's Junction's shafts author `EmmColour`, which multiplies the noise's colour.
#[test]
#[ignore = "needs data/extracted/ps4/omega-eu"]
fn talons_junction_shafts_take_their_emm_colour() {
    let Some(circuit) = load("data/environments/talons_junction/track.final.rcsmodel") else {
        return;
    };
    let cones = light_cones_draw_hds_cone(&circuit);
    assert!(
        cones.iter().all(|c| (4.0..5.0).contains(&c[0])),
        "EmmColour: {cones:?}"
    );
}

/// Moa Therma's Feisar hoardings (`dc_diffusetexturealphaemissive`): the vertex-lit pixel program
/// ends `rgb = D * light + D` and writes the texel's alpha.
#[test]
#[ignore = "needs data/extracted/ps4/omega-eu"]
fn moa_thermas_hoardings_add_their_own_picture() {
    let Some(circuit) = load("data/environments/03_moa_therma/track.final.rcsmodel") else {
        return;
    };
    assert!(
        circuit.model.materials.iter().any(|m| matches!(
            m.surface,
            Surface::EmissiveAdd {
                kind: AddKind::PictureAdd,
                ..
            }
        )),
        "no material adds its picture"
    );
}

/// The emissive, sign and video-screen families compile the curved vertex program, but their pixel
/// programs read no light.
#[test]
#[ignore = "needs data/extracted/ps4/omega-eu"]
fn subways_emissive_materials_are_not_lit_by_their_nova_colour() {
    let Some(circuit) = load("Data/environments2048/subway/track.final.rcsmodel") else {
        return;
    };
    let decoded = oag_rcs::rcsmodel::psp2::parse(&circuit.blob).expect("parses");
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
    let vertex_lit = circuit.report.nova_vertex_submeshes;
    assert!(vertex_lit > 500, "the lit surfaces are lit");
    assert!(
        vertex_lit <= lit,
        "{vertex_lit} vertex-lit submeshes, at most {lit} are of lit materials"
    );
}
