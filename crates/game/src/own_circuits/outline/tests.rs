use super::*;
use oag_vex::track::{Junction, Path, SplinePoint};

fn point(x: f32, z: f32) -> SplinePoint {
    SplinePoint {
        pos: [x, 0.0, z],
        tangent: [1.0, 0.0, 0.0],
        down: [0.0, -1.0, 0.0],
        lateral: [0.0, 0.0, 1.0],
        progress: 0.0,
        half_width_left: 1.0,
        half_width_right: 1.0,
        ai_bound_left: 1.0,
        ai_bound_right: 1.0,
        racing_line: 0.0,
        section_id: 0,
        flags: 0,
        light_scale: [0; 4],
        cage: [0; 8],
        unk_0x5c: None,
        unk_0x5d: None,
        unk_0x66: None,
    }
}

fn path(points: &[(f32, f32)], entry: Option<usize>, exit: Option<usize>) -> Path {
    Path {
        points: points.iter().map(|&(x, z)| point(x, z)).collect(),
        max_spacing: 0.0,
        entry,
        exit,
    }
}

fn track(paths: Vec<Path>, junctions: Vec<Junction>) -> AiTrack {
    AiTrack {
        version: 0x107,
        paths,
        junctions,
    }
}

#[test]
fn a_loop_is_closed_and_a_fork_draws_both_arms_and_their_joins() {
    let square = track(
        vec![path(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)], None, None)],
        Vec::new(),
    );
    assert_eq!(
        polylines(&square)[0].len(),
        4,
        "the loop comes back to its start"
    );

    let fork = track(
        vec![
            path(&[(0.0, 0.0), (10.0, 0.0)], Some(0), Some(0)),
            path(&[(11.0, 5.0), (20.0, 5.0)], Some(0), Some(0)),
            path(&[(11.0, -5.0), (20.0, -5.0)], Some(0), Some(0)),
        ],
        vec![Junction {
            prev: [Some(0), None],
            next: [Some(1), Some(2)],
        }],
    );
    let lines = polylines(&fork);
    assert_eq!(lines.len(), 5, "three paths and a join to each arm");
    assert!(lines.contains(&vec![[10.0, 0.0, 0.0], [11.0, 0.0, 5.0]]));
    assert!(lines.contains(&vec![[10.0, 0.0, 0.0], [11.0, 0.0, -5.0]]));
}

/// Where `disc`'s outline vertices are from a ribbon through `lines`, as the mean distance to
/// the nearest point, under one of the eight flips and turns of the plan (`x`, `z`).
fn miss(disc: &[[f32; 2]], line: &[[f32; 2]], flip: [f32; 2], swap: bool) -> f32 {
    let turn = |p: &[f32; 2]| {
        let p = if swap { [p[1], p[0]] } else { *p };
        [p[0] * flip[0], p[1] * flip[1]]
    };
    let turned: Vec<[f32; 2]> = line.iter().map(turn).collect();
    let fit = |points: &[[f32; 2]]| {
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for p in points {
            for i in 0..2 {
                lo[i] = lo[i].min(p[i]);
                hi[i] = hi[i].max(p[i]);
            }
        }
        let span = (hi[0] - lo[0]).max(hi[1] - lo[1]);
        points
            .iter()
            .map(|p| [0, 1].map(|i| (p[i] - (lo[i] + hi[i]) * 0.5) / span))
            .collect::<Vec<_>>()
    };
    let (a, b) = (fit(disc), fit(&turned));
    a.iter()
        .map(|p| {
            b.iter()
                .map(|q| (p[0] - q[0]).hypot(p[1] - q[1]))
                .fold(f32::MAX, f32::min)
        })
        .sum::<f32>()
        / a.len() as f32
}

#[test]
#[ignore = "needs a disc image under data/images/; run with `just test-data`"]
fn a_disc_circuits_spline_lies_on_its_outline_the_way_round_it_is_built() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let mut archives =
        oag_source::title::open_source(&image.display().to_string(), Vec::new(), Vec::new())
            .expect("opens")
            .archives;
    let flips = [
        ([1.0, 1.0], false),
        ([-1.0, 1.0], false),
        ([1.0, -1.0], false),
        ([-1.0, -1.0], false),
        ([1.0, 1.0], true),
        ([-1.0, 1.0], true),
        ([1.0, -1.0], true),
        ([-1.0, -1.0], true),
    ];
    let mut seen = 0;
    for n in 1..=16 {
        let base = format!(r"Data\Environments\{n:02}_Track");
        let (Ok(spline), Ok(outline)) = (
            archives.read_name(&format!(r"{base}\track.vex")),
            archives.read_name(&format!(r"{base}\FE\forward.vex")),
        ) else {
            continue;
        };
        let nodes = oag_vex::vex::nodes(&spline).expect("nodes");
        let node = oag_vex::track::find_node(&spline, &nodes).expect("WO Track");
        let ai = oag_vex::track::parse(&spline[node.payload()]).expect("spline");
        let model = oag_mesh::mesh::build("forward", &outline).expect("outline");
        let disc: Vec<[f32; 2]> = model
            .vertices
            .iter()
            .map(|v| [v.position[0], v.position[2]])
            .collect();
        let ours = build(&model, &ai).expect("our ribbon");
        let line: Vec<[f32; 2]> = ours
            .vertices
            .iter()
            .map(|v| [v.position[0], v.position[2]])
            .collect();
        let scores: Vec<f32> = flips
            .iter()
            .map(|&(flip, swap)| miss(&disc, &line, flip, swap))
            .collect();
        let course = oag_race::course::Course::from_track(&ai, None).expect("a ring");
        println!(
            "{n:02}: forks {} primary {:.0} scores {:?}",
            course.routes().len(),
            course.length(),
            scores
                .iter()
                .map(|s| (s * 1000.0).round())
                .collect::<Vec<_>>()
        );
        let best = scores.iter().copied().fold(f32::MAX, f32::min);
        assert_eq!(
            scores[0], best,
            "{base}: a flipped or turned outline fits better: {scores:?}"
        );
        assert!(
            scores[0] < 0.03,
            "{base}: the outline is off: {}",
            scores[0]
        );
        let routes: Vec<(f32, u16)> = course
            .routes()
            .iter()
            .map(|r| (r.length, r.pre_fork))
            .collect();
        let authored = oag_raceplay::authored_length(
            &image.display().to_string(),
            &mut archives,
            oag_pulse::TITLE,
            &format!(r"{base}\track.vex"),
        );
        if !routes.is_empty() {
            println!(
                "{n:02}: authored {authored:?} routes {routes:?} distance at fork {:?}",
                course
                    .routes()
                    .iter()
                    .map(|r| (r.split, r.merge))
                    .collect::<Vec<_>>()
            );
        }
        seen += 1;
    }
    assert!(seen >= 10, "only {seen} circuits read");
}
