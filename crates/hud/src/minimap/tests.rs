use oag_core::math::Vec3;
use oag_race::Course;
use oag_vex::track::{AiTrack, Junction, Path, SplinePoint};

use super::{HEIGHT, Minimap, Ship, Snapshot, Style, WIDTH};

fn point(pos: [f32; 3]) -> SplinePoint {
    SplinePoint {
        pos,
        tangent: [1.0, 0.0, 0.0],
        down: [0.0, -1.0, 0.0],
        lateral: [0.0, 0.0, 1.0],
        progress: 0.0,
        half_width_left: 2.0,
        half_width_right: 2.0,
        ai_bound_left: 2.0,
        ai_bound_right: 2.0,
        racing_line: 0.0,
        section_id: 0,
        flags: 0,
        light_scale: [0xff; 4],
        unk_0x5c: None,
        unk_0x5d: None,
        unk_0x66: None,
        cage: [0; 8],
    }
}

fn sample_course() -> Course {
    let corners: Vec<[f32; 3]> = (0..12)
        .map(|i| match i / 3 {
            0 => [i as f32 * 10.0, 0.0, 0.0],
            1 => [30.0, 0.0, (i - 3) as f32 * 10.0],
            2 => [30.0 - (i - 6) as f32 * 10.0, 0.0, 30.0],
            _ => [0.0, 0.0, 30.0 - (i - 9) as f32 * 10.0],
        })
        .collect();
    let paths = (0..4)
        .map(|p| Path {
            points: corners[p * 3..(p + 1) * 3]
                .iter()
                .copied()
                .map(point)
                .collect(),
            max_spacing: 10.0,
            entry: Some(if p == 0 { 3 } else { p - 1 }),
            exit: Some(p),
        })
        .collect();
    let junctions = (0..4)
        .map(|j| Junction {
            prev: [Some(j), None],
            next: [Some((j + 1) % 4), None],
        })
        .collect();
    Course::from_track(
        &AiTrack {
            version: 1,
            paths,
            junctions,
        },
        None,
    )
    .expect("square course")
}

fn sample_snapshot<'a>(tick: u64, ships: &'a [Ship<'a>]) -> Snapshot<'a> {
    Snapshot {
        tick,
        own: 0,
        own_speed_kmh: 512.0,
        own_pace: 40.0,
        lap: 1,
        laps: 3,
        own_finished: false,
        ships,
    }
}

#[test]
fn minimap_renders_and_transposes_rgb565_rows() {
    let course = sample_course();
    let mut map = Minimap::new(&course, 2, "TEST TRACK", Style::plain()).expect("minimap");
    let ships = [
        Ship {
            position: Vec3::new(10.0, 0.0, 0.0),
            place: 2,
            in_world: true,
            wrecked: false,
            finished: false,
            distance: Some(10.0),
            team: "feisar",
        },
        Ship {
            position: Vec3::new(20.0, 0.0, 0.0),
            place: 1,
            in_world: true,
            wrecked: false,
            finished: false,
            distance: Some(20.0),
            team: "ag_systems",
        },
    ];
    map.follow(&sample_snapshot(0, &ships));

    // Verify column-major bottom-up -> row-major top-down transpose matches pixel-for-pixel.
    let mut from_columns = vec![0_u16; WIDTH * HEIGHT];
    map.take(|x, column| {
        for (up, &pixel) in column.iter().enumerate() {
            from_columns[(HEIGHT - 1 - up) * WIDTH + x] = pixel;
        }
    });

    // After taking dirty columns, a second take reports nothing changed.
    let mut rows = vec![0_u16; WIDTH * HEIGHT];
    assert!(!map.take_rgb565_rows(&mut rows));

    // After renewing, take_rgb565_rows fills the exact same pixels and clears dirty flags again.
    map.renew();
    assert!(map.take_rgb565_rows(&mut rows));
    assert_eq!(rows, from_columns);
    assert!(!map.take_rgb565_rows(&mut rows));

    assert_eq!(map.spots().len(), 2);
    let notes: Vec<(&str, bool)> = map.notes().collect();
    assert_eq!(notes.len(), 2);
    assert!(notes[0].1);
}
