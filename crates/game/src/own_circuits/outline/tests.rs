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
