//! 2048's track-surface decal family lays its atlas over the road picture by the atlas's alpha
//! (`mesh::rcs::psp2::decal_lerp`, `docs/formats/2048-material-params.md`, "The track surface's
//! decal pair").
//!
//! **`#[ignore]`d and never run in CI.** It needs game content; run with `just test-data`.
//!
//! Builds Empire Climb's track and holds, for every vertex the builder gives the decal program,
//! that the diffuse coordinate is the first half of the file's packed `uv1_uv2` and the atlas's
//! the second (both read straight from the `.rcsmodel` here, not through the builder), that some
//! of those vertices carry two different pairs (the non-alpha members, where reading the second
//! half for the road picture magnifies its markings into wide blocks), and that the draws' fifth
//! binding is the decal atlas. Remove the builder's `decal_lerp::plan` call and every count here
//! reads zero.
//!
//! The same build holds the etched glass floor (`docs/formats/2048-material-params.md`, "The etched
//! glass floor"): every vertex of an `fc01_emissive_Alpha_EmisTint` material names a
//! `Program::VitaTintedEmissive` entry whose tint is the file's `emisiveTint` and draws unlit.
//! Drop `vita_slots::vita_emistint_slots` and the count reads zero.

use oag_mesh_render::mesh_render::encode::Program;
use std::collections::BTreeSet;
use std::path::Path;

use oag_mesh::mesh::rcs::psp2;
use oag_mesh::mesh::slots;

const ARCHIVES: [&str; 3] = [
    "vita/PCSF00007/patch-v104/PSP2/data2.psarc",
    "vita/PCSF00007/patch-v104/PSP2/data1.psarc",
    "vita/PCSF00007/base/PSP2/data.psarc",
];

const TRACK: &str = "data/art/published/environments/tower/track.rcsmodel";

/// `~crc32("DecalMap")`.
const DECAL_MAP: u32 = 0xe1e7_d138;

fn open() -> Option<Vec<oag_assets::psarc::Archive>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/extracted");
    let archives: Vec<_> = ARCHIVES
        .iter()
        .filter_map(|a| oag_assets::psarc::Archive::open_file(&root.join(a)).ok())
        .collect();
    if archives.len() != ARCHIVES.len() {
        assert!(
            std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
            "OAG_REQUIRE_GAME_DATA is set but 2048 is not extracted"
        );
        println!("skipping: 2048 not extracted");
        return None;
    }
    Some(archives)
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn empire_climbs_decals_read_both_halves_of_the_packed_pair() {
    let Some(mut archives) = open() else { return };
    let blob = archives
        .iter_mut()
        .find_map(|a| a.read_path(TRACK).ok())
        .expect("the track ships");
    let decoded = oag_rcs::rcsmodel::psp2::parse(&blob).expect("parses");
    let (model, report) = psp2::build(TRACK, &blob, None, &mut |p| {
        archives.iter_mut().find_map(|a| a.read_path(p).ok())
    })
    .expect("builds");
    assert!(report.decal_lerp_materials > 0, "{}", report.describe());
    assert_eq!(report.decal_lerp_unread, 0, "{}", report.describe());

    let bits = |a: [f32; 2], b: [f32; 2]| {
        [
            a[0].to_bits(),
            a[1].to_bits(),
            b[0].to_bits(),
            b[1].to_bits(),
        ]
    };
    let file: BTreeSet<[u32; 4]> = decoded
        .submeshes
        .iter()
        .filter(|s| {
            s.material
                .and_then(|m| decoded.materials.get(m))
                .is_some_and(|m| m.sampler(DECAL_MAP).is_some())
        })
        .flat_map(|s| s.packed_texcoords.iter())
        .map(|&[a, b, c, d]| bits([a, b], [c, d]))
        .collect();
    assert!(!file.is_empty(), "no decal vertex in the file");

    let (mut carried, mut apart) = (0usize, 0usize);
    for vertex in &model.vertices {
        let index = slots::material_index(vertex.slots) as usize;
        if index == 0
            || oag_mesh_render::mesh_render::encode::row(&model.materials[index - 1]).program[0]
                != Program::Tarmac.lane()
        {
            continue;
        }
        assert!(
            file.contains(&bits(vertex.texcoord, vertex.texcoord2)),
            "a decal vertex's pairs are not the file's halves"
        );
        carried += 1;
        apart += usize::from(vertex.texcoord != vertex.texcoord2);
    }
    assert!(carried >= 100, "{carried} decal vertices");
    assert!(apart > 0, "no vertex carries two different pairs");

    let atlas = model
        .draws
        .iter()
        .chain(&model.transparent_draws)
        .chain(&model.alpha_tested_draws)
        .filter_map(|d| d.texture)
        .filter_map(|t| model.fifth_maps.get(t).and_then(Option::as_ref))
        .filter(|t| t.label.to_ascii_lowercase().contains("road_a_decals_d_a"))
        .count();
    assert!(atlas > 0, "no draw binds the decal atlas fifth");

    check_glass_floor(&model, &decoded);
    check_screen_cell(&model, &decoded);
}

/// The `videoscreen_*` screens multiply by their `ScreenCellTexture`
/// (`Program::ScreenCell`): the picture's coordinate is the `.zw` of the file's
/// `CellUVs_VideoScreenUVs`, the cell's the `.xy`, and the draws bind the cell third. The
/// scrolling variant reads the same halves from `Uv2_uv1` and carries its `TimeScaler` as the
/// entry's `scale`. Drop the family from `emissive_add`, the variant's arm or `Uv2_uv1` from the
/// packed attributes and this goes red.
fn check_screen_cell(model: &oag_mesh::mesh::Model, decoded: &oag_rcs::rcsmodel::psp2::Model) {
    let bits = |v: [f32; 2], c: [f32; 2]| [v[0], v[1], c[0], c[1]].map(f32::to_bits);
    let file: BTreeSet<[u32; 4]> = decoded
        .submeshes
        .iter()
        .filter(|s| {
            s.material
                .and_then(|m| decoded.materials.get(m))
                .is_some_and(|m| m.name.to_ascii_lowercase().contains("videoscreen_"))
        })
        .flat_map(|s| s.packed_texcoords.iter())
        .map(|&[a, b, c, d]| bits([c, d], [a, b]))
        .collect();
    let mut carried = 0usize;
    for vertex in &model.vertices {
        let index = slots::material_index(vertex.slots) as usize;
        if index == 0
            || oag_mesh_render::mesh_render::encode::row(&model.materials[index - 1]).program[0]
                != Program::ScreenCell.lane()
        {
            continue;
        }
        assert!(
            file.contains(&bits(vertex.texcoord, vertex.texcoord2)),
            "a screen vertex's pairs are not the file's two halves"
        );
        carried += 1;
    }
    assert!(carried >= 20, "{carried} screen vertices");
    check_scrolling_screens(model, decoded);
    let cells = model
        .draws
        .iter()
        .filter_map(|d| d.texture)
        .filter_map(|t| model.pad_masks.get(t).and_then(Option::as_ref))
        .filter(|t| t.label.to_ascii_lowercase().contains("videocell_scanlines"))
        .count();
    assert!(cells > 0, "no draw binds a cell overlay third");
}

/// `~crc32("TimeScaler")`.
const TIME_SCALER: u32 = 0xfe74_0a78;

/// `videoscreen_fc02_patternoverlay_scrolling`: its submeshes reach the overlay with the pairs the
/// file packs in `Uv2_uv1`, and its entry scrolls at the material's own `TimeScaler`.
fn check_scrolling_screens(
    model: &oag_mesh::mesh::Model,
    decoded: &oag_rcs::rcsmodel::psp2::Model,
) {
    let scrolling: Vec<usize> = decoded
        .materials
        .iter()
        .enumerate()
        .filter(|(_, m)| {
            let name = m.name.to_ascii_lowercase();
            name.contains("videoscreen_") && name.ends_with("_scrolling.rcsmaterial")
        })
        .map(|(i, _)| i)
        .collect();
    assert!(
        !scrolling.is_empty(),
        "the circuit draws a scrolling screen"
    );
    let rates: BTreeSet<u32> = scrolling
        .iter()
        .map(|&i| {
            let value = decoded.materials[i].param(TIME_SCALER);
            value.expect("authors TimeScaler")[0].to_bits()
        })
        .collect();
    let file: BTreeSet<[u32; 4]> = decoded
        .submeshes
        .iter()
        .filter(|s| s.material.is_some_and(|m| scrolling.contains(&m)))
        .flat_map(|s| s.packed_texcoords.iter())
        .map(|&[a, b, c, d]| [c, d, a, b].map(f32::to_bits))
        .collect();
    assert!(
        !file.is_empty(),
        "no packed pair read for the scrolling screen"
    );
    let mut drawn: BTreeSet<u32> = BTreeSet::new();
    let mut carried = 0usize;
    for vertex in &model.vertices {
        let index = slots::material_index(vertex.slots) as usize;
        let Some(entry) = index
            .checked_sub(1)
            .map(|i| oag_mesh_render::mesh_render::encode::row(&model.materials[i]))
        else {
            continue;
        };
        if entry.program[0] != Program::ScreenCell.lane() || entry.scale == 0.0 {
            continue;
        }
        drawn.insert(entry.scale.to_bits());
        let [a, b] = vertex.texcoord;
        let [c, d] = vertex.texcoord2;
        assert!(file.contains(&[a, b, c, d].map(f32::to_bits)));
        carried += 1;
    }
    assert!(carried >= 4, "{carried} scrolling screen vertices");
    assert_eq!(drawn, rates);
}

/// `~crc32("emisiveTint")`.
const EMISIVE_TINT: u32 = 0x7e05_dea4;

/// The family's instances author their own `emisiveTint`, the floor's teal `(0.459, 1, 1)` among
/// them, and the entries the build writes are exactly those tints; its fragment program is
/// `fog(emisiveTint * D^2)` with no light.
fn check_glass_floor(model: &oag_mesh::mesh::Model, decoded: &oag_rcs::rcsmodel::psp2::Model) {
    const TEAL: [u32; 3] = [1_055_588_352, 1_065_353_216, 1_065_353_216];
    let authored: BTreeSet<[u32; 3]> = decoded
        .materials
        .iter()
        .filter(|m| {
            m.name
                .to_ascii_lowercase()
                .ends_with("fc01_emissive_alpha_emistint.rcsmaterial")
        })
        .map(|m| {
            let tint = m.param(EMISIVE_TINT).expect("authors the tint");
            [tint[0].to_bits(), tint[1].to_bits(), tint[2].to_bits()]
        })
        .collect();
    assert!(authored.contains(&TEAL), "{authored:?}");
    let rows: BTreeSet<[u32; 3]> = oag_mesh_render::mesh_render::encode::rows(&model.materials)
        .into_iter()
        .filter(|e| e.program[0] == Program::VitaTintedEmissive.lane())
        .map(|e| e.tint.map(f32::to_bits))
        .collect();
    assert_eq!(rows, authored);
    let (mut carried, mut teal) = (0usize, 0usize);
    for vertex in &model.vertices {
        let index = slots::material_index(vertex.slots) as usize;
        if index == 0 {
            continue;
        }
        let row = oag_mesh_render::mesh_render::encode::row(&model.materials[index - 1]);
        if row.program[0] != Program::VitaTintedEmissive.lane() {
            continue;
        }
        teal += usize::from(row.tint.map(f32::to_bits) == TEAL);
        assert_eq!(
            vertex.slots & (slots::NO_AMBIENT | slots::NO_SUN),
            slots::NO_AMBIENT | slots::NO_SUN,
            "the program takes no light"
        );
        carried += 1;
    }
    assert!(carried >= 500, "{carried} glass-floor vertices");
    assert!(teal >= 500, "{teal} teal glass-floor vertices");
}
