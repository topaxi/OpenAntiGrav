//! `05_Track`'s cloud fields, built from the seeds one boot of the original
//! kept, against what that boot held in RAM.
//!
//! Live, de Konstruct Black (`05_Track` forward), PPSSPP, 2026-10-04: three
//! `cloudGroup` instances with seeds 2079, 6378 and 9169, holding 46, 46 and
//! 277 authored records and keeping 14, 14 and 74. The constants below are
//! that dump's own values, copied here because scratch dumps are not kept.
//! `docs/ghidra/functions/psp-pulse-usa/clouds.md` has the reading and the
//! check of all 369 records; this test pins enough of it that dropping any step
//! of the build fails: the per-cube count, the scatter, the half-size, the
//! cull, the colour ramp's height range (every record's, culled ones too), the
//! nested group's second field and the variant draw.

use oag_core::math::{Vec3, vec3};
use oag_fx::cloud::field::{self, Baked};
use oag_fx::cloud::{CHOSEN_SEEDS, Layer};
use oag_vex::pvs::ALL_VISIBLE;
use oag_vex::{cloud, vex};

/// One group as the original held it: seed, authored and kept counts, the
/// first and last authored record (`[x, y, z, half]`), and the first two kept
/// sprites (`phase, rate, atlas cell, packed colour`).
struct Live {
    seed: u32,
    authored: usize,
    kept: usize,
    first: [f32; 4],
    last: [f32; 4],
    baked: [(f32, f32, u8, u32); 2],
}

const LIVE: [Live; 3] = [
    Live {
        seed: 2079,
        authored: 46,
        kept: 14,
        first: [-201.637_51, -1.573_757_2, 356.135_28, 37.683_376],
        last: [-236.317_47, -23.365_805, 332.574_77, 36.570_343],
        baked: [
            (0.987_878_7, -0.001_295_708_1, 6, 0xffab_c0d6),
            (4.506_113_5, -0.000_438_280_05, 7, 0xffb1_c6dc),
        ],
    },
    Live {
        seed: 6378,
        authored: 46,
        kept: 14,
        first: [-227.644_5, -18.520_485, 372.312_7, 37.695_675],
        last: [-194.759_02, -46.704_628, 381.793_34, 42.360_82],
        baked: [
            (2.201_602, -0.001_727_268_8, 6, 0xffcd_cdcd),
            (3.679_371_4, -0.001_301_023, 6, 0xffba_baba),
        ],
    },
    Live {
        seed: 9169,
        authored: 277,
        kept: 74,
        first: [-1_070.159, -82.941_086, -31.362_57, 37.703_663],
        last: [-1_034.808_2, 17.743_519, 208.586_2, 39.074_25],
        baked: [
            (0.897_423_9, 0.000_133_123_95, 7, 0xff77_91ac),
            (4.059_150_7, -0.001_083_378_3, 7, 0xff81_9bb7),
        ],
    },
];

/// The `Section` ids read live off each group's parent node: 39 for the outer
/// group and the one nested in it, 50 (`Section_35`) for the third.
const LIVE_SECTIONS: [Option<u8>; 3] = [Some(39), Some(39), Some(50)];

fn close(a: f32, b: f32, tolerance: f32) -> bool {
    (a - b).abs() <= tolerance
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn de_konstruct_s_cloud_fields_match_the_original_s_ram_for_its_seeds() {
    let Some(image) = oag_testdata::image("pulse-psp-usa.chd") else {
        return;
    };
    let mut archives = oag_pulse::open(&image.display().to_string()).expect("archives");
    let blob = archives
        .read_name(r"Data\Environments\05_Track\track.vex")
        .expect("track.vex");
    let nodes = vex::nodes(&blob).expect("nodes");
    let groups = cloud::cloud_groups(&blob, &nodes);
    assert_eq!(groups.len(), 3, "three cloudGroups build a field");

    for (group, live) in groups.iter().zip(&LIVE) {
        let mut rng = oag_fx::ranrot::Ranrot::reseeded(live.seed);
        let mut records = field::scatter(&group.cubes, &mut rng);
        assert_eq!(records.len(), live.authored, "seed {}: authored", live.seed);
        for (record, want) in [
            (records[0], live.first),
            (records[records.len() - 1], live.last),
        ] {
            let got = [
                record.position[0],
                record.position[1],
                record.position[2],
                record.half_size,
            ];
            assert!(
                got.iter().zip(want).all(|(g, w)| close(*g, w, 0.01)),
                "seed {}: record {got:?}, the original's {want:?}",
                live.seed
            );
        }
        field::cull(&mut records, group.attributes.overlap);
        assert_eq!(
            records.iter().filter(|r| r.cube.is_some()).count(),
            live.kept,
            "seed {}: kept after the Overlap cull",
            live.seed
        );

        let baked: Vec<Baked> = field::build(group, live.seed, &oag_pulse::CLOUDS.cells);
        assert_eq!(baked.len(), live.kept);
        for (sprite, (phase, rate, cell, colour)) in baked.iter().zip(live.baked) {
            assert!(close(sprite.phase, phase, 1e-5), "seed {}", live.seed);
            assert!(close(sprite.rate, rate, 1e-9), "seed {}", live.seed);
            assert_eq!(sprite.cell, cell, "seed {}: atlas cell", live.seed);
            assert_eq!(
                sprite.colour, colour,
                "seed {}: baked colour {:08x}, the original's {colour:08x}",
                live.seed, sprite.colour
            );
        }
    }
}

/// `05_Track`'s reversed layout (de Konstruct White) authors the same three
/// groups over the same cubes: live on a boot of that layout, 46, 46 and 277
/// records, the same counts as forward.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_reversed_layout_builds_the_same_three_fields() {
    let Some(image) = oag_testdata::image("pulse-psp-usa.chd") else {
        return;
    };
    let mut archives = oag_pulse::open(&image.display().to_string()).expect("archives");
    let blob = archives
        .read_name(r"Data\Environments\05_Track\track_reversed.vex")
        .expect("track_reversed.vex");
    let nodes = vex::nodes(&blob).expect("nodes");
    let counts: Vec<usize> = cloud::cloud_groups(&blob, &nodes)
        .iter()
        .map(|group| group.cubes.iter().map(field::record_count).sum())
        .collect();
    assert_eq!(counts, [46, 46, 277]);
}

/// The section that gates each group, as the original's node walk reads it.
/// Live on `05_Track` forward (PPSSPP, 2026-10-12): the outer group and the
/// group nested in it hang off the node whose `Section` child has id 39
/// (`*(*(parent + 0x54) + 0x58)`), and the walk submitted them only while the
/// craft's PVS row had bit 39 set; the third hangs off id 50.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_forward_layout_gates_its_groups_by_section() {
    let Some(image) = oag_testdata::image("pulse-psp-usa.chd") else {
        return;
    };
    let mut archives = oag_pulse::open(&image.display().to_string()).expect("archives");
    let blob = archives
        .read_name(r"Data\Environments\05_Track\track.vex")
        .expect("track.vex");
    let nodes = vex::nodes(&blob).expect("nodes");
    let governing = oag_vex::pvs::governing_sections(&blob, &nodes).expect("sections");
    let sections: Vec<Option<u8>> = cloud::cloud_groups(&blob, &nodes)
        .iter()
        .map(|group| governing[group.node])
        .collect();
    assert_eq!(sections, LIVE_SECTIONS);
}

/// The frame's view matrix (GE `3x4`, world to camera), in the order the GE takes it.
const PURE_SOL_2_VIEW: [f32; 12] = [
    -0.7819, -0.0012, 0.618, -0.0, 1.0, 0.0828, -0.6181, 0.0015, -0.7818, 479.9375, 1.3804,
    108.8047,
];

/// Pure's Sol 2, one frame of the original's GE list on the start grid
/// (`docs/ghidra/functions/psp-pure-usa/clouds.md`): the centre, half-size, atlas cell and
/// colour (`0x00BBGGRR`) of every cloud sprite in its two cloud prims.
const PURE_SOL_2_DRAWN: [([f32; 3], f32, u8, u32); 39] = [
    ([116.74, 16.16, -196.8], 71.76, 3, 15724527),
    ([127.25, -1.86, -167.5], 84.48, 1, 15724527),
    ([146.99, 9.93, -106.07], 65.39, 0, 15724527),
    ([145.14, 35.99, -125.01], 83.0, 1, 15724527),
    ([126.75, 49.09, 194.31], 81.62, 2, 15724527),
    ([136.72, 9.9, 172.3], 65.23, 0, 15724527),
    ([139.29, -30.76, 168.04], 82.08, 0, 15724527),
    ([394.78, 60.23, 117.2], 68.27, 2, 15724527),
    ([390.93, -61.49, 106.21], 64.9, 1, 15724527),
    ([432.45, 58.12, -84.48], 57.4, 0, 16777215),
    ([429.14, 37.94, -122.43], 65.45, 0, 16777215),
    ([443.6, -50.47, -124.31], 68.44, 0, 16777215),
    ([467.62, 18.27, -123.42], 64.89, 3, 16777215),
    ([434.26, 7.0, -93.56], 58.61, 3, 16777215),
    ([406.25, -32.02, -94.23], 61.54, 1, 16777215),
    ([422.35, -8.22, -138.95], 62.88, 2, 16777215),
    ([401.27, -84.47, -112.34], 65.77, 1, 16777215),
    ([583.38, 12.56, -470.48], 64.32, 2, 16777215),
    ([584.89, 69.21, -492.25], 52.82, 0, 16777215),
    ([592.78, 105.23, -497.85], 55.5, 0, 16777215),
    ([554.92, 124.13, -488.83], 63.85, 3, 16777215),
    ([548.29, 82.52, -480.39], 65.76, 3, 16777215),
    ([585.75, -22.16, -68.67], 58.56, 2, 16777215),
    ([529.58, -23.75, -129.66], 63.57, 0, 16777215),
    ([549.37, -40.76, -202.85], 64.47, 0, 16777215),
    ([574.41, -31.61, -115.45], 58.21, 3, 16777215),
    ([492.98, -28.48, -151.97], 63.93, 3, 16777215),
    ([581.37, 41.4, -397.81], 54.91, 3, 16777215),
    ([573.64, 75.48, -370.35], 64.8, 3, 16777215),
    ([552.5, 89.27, -407.18], 58.72, 2, 16777215),
    ([574.16, 56.83, -81.21], 52.28, 1, 16777215),
    ([549.32, 72.9, -178.21], 62.98, 0, 16777215),
    ([559.4, 32.52, -151.3], 62.18, 3, 16777215),
    ([556.86, 21.57, -190.04], 51.71, 1, 16777215),
    ([595.37, 11.77, -118.16], 61.58, 2, 16777215),
    ([593.38, 82.46, -117.43], 55.93, 1, 16777215),
    ([531.74, -6.3, -178.02], 57.04, 2, 16777215),
    ([571.83, 70.59, -146.87], 51.0, 2, 16777215),
    ([512.67, -39.65, -187.25], 56.04, 1, 16777215),
];

/// Every sprite the original drew is one our field builds from the authored seed. Fails
/// if Pure's cloud ids or its transform id are read with Pulse's: the cubes then place
/// nothing.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn pure_sol_2_s_drawn_sprites_are_in_our_built_fields() {
    let Some(image) = oag_testdata::image("pure-psp-usa.chd") else {
        return;
    };
    let mut archives = oag_pure::open(&image.display().to_string()).expect("archives");
    let blob = archives
        .read_name(r"Data\Environments\12_Sol_2\track.vex")
        .expect("track.vex");
    let nodes = vex::nodes(&blob).expect("nodes");
    let built: Vec<Baked> = cloud::cloud_groups(&blob, &nodes)
        .iter()
        .filter(|g| g.attributes.seed > 0.0)
        .flat_map(|g| field::build(g, g.attributes.seed as u32, &oag_pulse::CLOUDS.cells))
        .collect();
    let in_view = |p: [f32; 3]| -> [f32; 3] {
        let v = &PURE_SOL_2_VIEW;
        std::array::from_fn(|k| v[k] * p[0] + v[3 + k] * p[1] + v[6 + k] * p[2] + v[9 + k])
    };
    let missing = PURE_SOL_2_DRAWN
        .iter()
        .filter(|(centre, half, cell, colour)| {
            !built.iter().any(|b| {
                (0..3).all(|k| close(in_view(b.position)[k], centre[k], 0.2))
                    && close(b.half_size, *half, 0.05)
                    && b.cell == *cell
                    && b.colour & 0x00ff_ffff == *colour
            })
        })
        .count();
    assert_eq!(
        missing,
        0,
        "of {} drawn sprites, {} built",
        PURE_SOL_2_DRAWN.len(),
        built.len()
    );
}

/// Which Pure circuits author clouds, how many groups and cubes each collects, and that the
/// composed cube matrices carry the box size (a unit box places no record).
const PURE_CLOUDS: [(&str, usize, usize); 16] = [
    (r"Data\Environments\01_Vineta_K\track.vex", 0, 0),
    (r"Data\Environments\03_Modesto_Heights\track.vex", 0, 0),
    (r"Data\Environments\04_Chenghou_Project\track.vex", 0, 0),
    (r"Data\Environments\07_Blue_Ridge\track.vex", 0, 0),
    (r"Data\Environments\08_Sinucit\track.vex", 0, 0),
    (r"Data\Environments\09_Citta_Nuova_V\track.vex", 14, 29),
    (r"Data\Environments\10_Sebenco_Climb\track.vex", 0, 0),
    (r"Data\Environments\12_Sol_2\track.vex", 11, 29),
    (r"Data\ClassicsNS\01_Karbonis\track.vex", 0, 0),
    (r"Data\ClassicsNS\02_Sagarmartha\track.vex", 0, 0),
    (r"Data\ClassicsNS\03_Manor_Top\track.vex", 0, 0),
    (r"Data\ClassicsNS\04_Mandrashee\track.vex", 0, 0),
    (r"Data\Zone\01_Zone\track.vex", 0, 0),
    (r"Data\Zone\02_Zone\track.vex", 0, 0),
    (r"Data\Zone\03_Zone\track.vex", 0, 0),
    (r"Data\Zone\04_Zone\track.vex", 0, 0),
];

#[test]
#[ignore = "needs a disc image in data/images/"]
fn pure_s_cloud_circuits_build_sized_fields() {
    let Some(image) = oag_testdata::image("pure-psp-usa.chd") else {
        return;
    };
    let mut archives = oag_pure::open(&image.display().to_string()).expect("archives");
    let found: Vec<(&str, usize, usize)> = PURE_CLOUDS
        .iter()
        .map(|&(track, _, _)| {
            let blob = archives.read_name(track).expect("track.vex");
            let nodes = vex::nodes(&blob).expect("nodes");
            let groups = cloud::cloud_groups(&blob, &nodes);
            let cubes = groups.iter().map(|g| g.cubes.len()).sum();
            let records: usize = groups
                .iter()
                .flat_map(|g| &g.cubes)
                .map(field::record_count)
                .sum();
            assert!(
                groups.is_empty() || records > 0,
                "{track}: no record at all"
            );
            (track, groups.len(), cubes)
        })
        .collect();
    assert_eq!(found, PURE_CLOUDS);
}

/// The original's puffs on Sol 2 roll by their built rate 30 times a second: between two GE
/// frames 458 draws apart each of the 39 sprites turned by 458 times its rate, and the
/// emulated clock put those draws at 30.0 a second. Fails if the title's rate is dropped.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn pure_s_puffs_roll_thirty_draws_a_second() {
    let Some(image) = oag_testdata::image("pure-psp-usa.chd") else {
        return;
    };
    let mut archives = oag_pure::open(&image.display().to_string()).expect("archives");
    let blob = archives
        .read_name(r"Data\Environments\12_Sol_2\track.vex")
        .expect("track.vex");
    let nodes = vex::nodes(&blob).expect("nodes");
    let look = oag_pure::CLOUDS;
    let mut layer = Layer::from_groups(&blob, &nodes, &CHOSEN_SEEDS, &look);
    let first = cloud::cloud_groups(&blob, &nodes)
        .into_iter()
        .find(|g| g.attributes.seed > 0.0)
        .expect("a seeded group");
    let rate = field::build(&first, first.attributes.seed as u32, &look.cells)[0].rate;
    assert!(rate != 0.0);
    let start = layer
        .sprites()
        .iter()
        .position(|s| {
            s.position
                == Vec3::from(
                    field::build(&first, first.attributes.seed as u32, &look.cells)[0].position,
                )
        })
        .expect("the seeded group's first sprite");
    let turn = |layer: &Layer| {
        let sprite = layer.sprites()[start];
        let corner = sprite.vertices(vec3(1.0, 0.0, 0.0), vec3(0.0, 1.0, 0.0), 0.0, 2)[0].position;
        (corner[1] - sprite.position.y).atan2(corner[0] - sprite.position.x)
    };
    let before = turn(&layer);
    for _ in 0..60 {
        layer.advance(ALL_VISIBLE);
    }
    let turned = (turn(&layer) - before).abs();
    assert!(
        (turned - rate.abs() * 30.0).abs() < 1e-4,
        "one second turned {turned}, the original's 30 draws turn {}",
        rate.abs() * 30.0
    );
}
