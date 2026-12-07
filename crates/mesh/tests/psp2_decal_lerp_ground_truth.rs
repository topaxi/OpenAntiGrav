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

use std::collections::BTreeSet;
use std::path::Path;

use oag_mesh::mesh::rcs::psp2;
use oag_mesh::mesh::{PROGRAM_TARMAC, slots};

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
        if index == 0 || model.emissive[index - 1].program[0] != PROGRAM_TARMAC {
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
}
