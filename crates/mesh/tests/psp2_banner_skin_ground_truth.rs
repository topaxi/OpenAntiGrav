//! 2048's skinned banners hang where the original hangs them and move with their joints
//! (`docs/formats/2048-rcsmodel.md`, "The Vita's skinned banners").
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this project does not
//! ship. `just test-data`.

use oag_mesh::mesh::rcs::psp2::{self, Animation};
use oag_mesh::mesh::{Model, node_blend};
use oag_rcs::rcsmodel::psp2::nodes::SKINNED_FLAGS;

const PACKAGE: &str = "data/extracted/vita/PCSF00007/base/PSP2/data.psarc";

/// Two poses of the 4 s loop.
const TIMES: [f32; 2] = [0.0, 1.0];

struct Circuit {
    model: Model,
    banners: usize,
    unplaced: usize,
    /// Each banner's index range in the model.
    ranges: Vec<std::ops::Range<u32>>,
}

fn load(environment: &str) -> Option<Circuit> {
    let package = oag_testdata::exact(PACKAGE)?;
    let mut archive = oag_assets::psarc::Archive::open(package.to_str().expect("utf-8"))
        .expect("the package opens");
    let base = format!("data/art/published/environments/{environment}/track");
    let mut read = |ext: &str| {
        archive
            .read_path(&format!("{base}.{ext}"))
            .unwrap_or_else(|e| panic!("{environment} track.{ext}: {e}"))
    };
    let (blob, skeleton, clip) = (read("rcsmodel"), read("rcsskeleton"), read("rcsanimclip"));
    let animation = Animation::parse(&skeleton, Some(&clip)).expect("the rig parses");
    let decoded = oag_rcs::rcsmodel::psp2::parse(&blob).expect("the model parses");
    let (model, report) =
        psp2::build(environment, &blob, Some(&animation), &mut |_| None).expect("builds");
    let skinned: Vec<usize> = decoded
        .scene
        .meshes
        .iter()
        .enumerate()
        .filter(|(_, m)| m.flags == SKINNED_FLAGS)
        .map(|(i, _)| i)
        .collect();
    // The build pushes one draw per submesh, in submesh order.
    let ranges = decoded
        .submeshes
        .iter()
        .zip(&model.draws)
        .filter(|(s, _)| s.mesh.is_some_and(|m| skinned.contains(&m)))
        .map(|(_, d)| d.range.clone())
        .collect();
    Some(Circuit {
        banners: report.banners,
        unplaced: report.banners_unplaced,
        model,
        ranges,
    })
}

/// The world position of every vertex of `range`, as `mesh.wesl` places it at `seconds`.
fn placed(model: &Model, range: &std::ops::Range<u32>, seconds: f32) -> Vec<[f32; 3]> {
    let mut table = vec![oag_vex::vex::IDENTITY];
    table.extend(model.sample_anim_nodes(seconds));
    model.indices[range.start as usize..range.end as usize]
        .iter()
        .map(|&i| {
            let v = &model.vertices[i as usize];
            let m = node_blend::matrix(v.xform, &table);
            oag_core::math::Mat4::from_cols_array(&m)
                .transform_point3(v.position.into())
                .to_array()
        })
        .collect()
}

/// Every banner is a 7 by 45 cloth on a post at `posts`' x, the post edge and top still and the
/// free corner swaying.
fn check_hung(model: &Model, ranges: &[std::ops::Range<u32>], posts: [f32; 2], top: f32) {
    for range in ranges {
        let [before, after] = TIMES.map(|t| placed(model, range, t));
        let span = |a: usize| {
            before
                .iter()
                .fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p[a]), h.max(p[a])))
        };
        let (x, y) = (span(0), span(1));
        let post = posts
            .into_iter()
            .find(|&p| (x.0 - p).abs() < 0.05 || (x.1 - p).abs() < 0.05)
            .unwrap_or_else(|| panic!("no edge of the banner at x {x:?} is on a post {posts:?}"));
        assert!((x.1 - x.0 - 7.0).abs() < 0.5, "width {x:?}");
        assert!(
            (y.1 - top).abs() < 0.05 && (y.1 - y.0 - 45.0).abs() < 0.5,
            "height {y:?}"
        );
        let mut swing = 0.0f32;
        let mut pinned = 0;
        for (a, b) in before.iter().zip(&after) {
            let moved = (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>().sqrt();
            swing = swing.max(moved);
            if (a[0] - post).abs() < 0.05 || (a[1] - top).abs() < 0.05 {
                pinned += 1;
                assert!(moved < 0.02, "the post edge or top moved {moved} at {a:?}");
            }
        }
        assert!(pinned > 0 && swing > 1.0, "swing {swing}, {pinned} pinned");
    }
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn queens_mall_hangs_eight_banners_on_its_posts() {
    let Some(mall) = load("mall") else { return };
    assert_eq!((mall.banners, mall.unplaced), (8, 0));
    assert_eq!(mall.ranges.len(), 8);
    check_hung(&mall.model, &mall.ranges, [635.86, 705.62], 309.71);

    // Appended after another model's nodes, a two-joint vertex moves both its slots.
    let mut ahead = mall.model.clone();
    ahead.anim_nodes.truncate(10);
    ahead.skin_binds.clear();
    let base = u32::try_from(ahead.indices.len()).expect("fits");
    let merged = oag_mesh::mesh::merge("two", vec![ahead, mall.model.clone()]);
    let moved: Vec<_> = mall
        .ranges
        .iter()
        .map(|r| r.start + base..r.end + base)
        .collect();
    for (alone, appended) in mall.ranges.iter().zip(&moved) {
        for t in TIMES {
            let (a, b) = (placed(&mall.model, alone, t), placed(&merged, appended, t));
            let drift = a
                .iter()
                .zip(&b)
                .flat_map(|(a, b)| (0..3).map(move |k| (a[k] - b[k]).abs()))
                .fold(0.0f32, f32::max);
            assert!(a.len() == b.len() && drift < 0.01, "moved {drift} at {t} s");
        }
    }
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_other_two_banner_circuits_place_all_of_theirs() {
    for (environment, banners) in [("bridge", 8), ("subway", 9)] {
        let Some(circuit) = load(environment) else {
            return;
        };
        assert_eq!(
            (circuit.banners, circuit.unplaced),
            (banners, 0),
            "{environment}"
        );
        // Their posts stand at other headings and Subway's are scaled down, so only the cloth's
        // 45:7 shape and its sway are asked.
        for range in &circuit.ranges {
            let [before, after] = TIMES.map(|t| placed(&circuit.model, range, t));
            let (low, high) = before
                .iter()
                .fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p[1]), h.max(p[1])));
            let across = before.iter().fold(0.0f32, |w, p| {
                before
                    .iter()
                    .fold(w, |w, q| w.max((p[0] - q[0]).hypot(p[2] - q[2])))
            });
            let swing = before.iter().zip(&after).fold(0.0f32, |s, (a, b)| {
                s.max((0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>().sqrt())
            });
            let shape = (high - low) / across;
            assert!(
                (5.5..7.5).contains(&shape) && (26.0..47.0).contains(&(high - low)) && swing > 0.5,
                "{environment}: height {}, across {across}, swing {swing}",
                high - low
            );
        }
    }
}
