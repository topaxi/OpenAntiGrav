use super::*;

/// A straight road of one-unit samples down `-z`, `+x` to the driver's right.
fn road(n: usize) -> (Vec<Vec3>, Vec<oag_ai::Frame>) {
    (
        (0..n).map(|i| Vec3::new(0.0, 0.0, -(i as f32))).collect(),
        vec![
            oag_ai::Frame {
                lateral: Vec3::X,
                left: -20.0,
                right: 20.0,
            };
            n
        ],
    )
}

/// A pad over samples `from..=to`, across `left..=right`.
fn pad(left: f32, right: f32, from: usize, to: usize) -> PadVolume {
    PadVolume {
        to_world: [
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ],
        min: [left, -2.0, -(to as f32)],
        max: [right, 8.0, -(from as f32)],
        disabled: 0.0,
        set: Default::default(),
    }
}

/// Samples 250 to 299 are the run-up.
fn run_up(n: usize) -> Vec<bool> {
    (0..n).map(|i| (250..300).contains(&i)).collect()
}

#[test]
fn a_line_beside_one_of_two_pads_moves_to_the_middle_and_stays_off_both() {
    let (mut points, mut corridor) = road(600);
    let pads = [pad(-17.0, -3.25, 290, 297), pad(0.5, 14.0, 290, 297)];
    assert_eq!(
        between_pads(&mut points, &mut corridor, &run_up(600), &pads),
        8
    );
    for i in 250..=297 {
        assert!((points[i].x + 1.375).abs() < 0.1, "{i}: {}", points[i].x);
        assert!(points[i].x + corridor[i].left >= -2.8, "{i}");
        assert!(points[i].x + corridor[i].right <= 0.1, "{i}");
    }
    assert_eq!(points[100].x, 0.0);
    assert_eq!(corridor[100].right, 20.0);
}

#[test]
fn a_pad_on_one_side_a_line_on_a_pad_and_a_wide_pair_move_nothing() {
    for pads in [
        vec![pad(0.5, 14.0, 290, 297)],
        vec![pad(-9.0, -3.0, 290, 297), pad(-1.0, 14.0, 290, 297)],
        vec![pad(-17.0, -12.0, 290, 297), pad(11.75, 14.0, 290, 297)],
        // Abreast, but nowhere near a jump.
        vec![pad(-17.0, -3.25, 100, 107), pad(0.5, 14.0, 100, 107)],
    ] {
        let (mut points, mut corridor) = road(600);
        let (line, room) = (points.clone(), corridor.clone());
        assert_eq!(
            between_pads(&mut points, &mut corridor, &run_up(600), &pads),
            0
        );
        assert_eq!(points, line);
        assert_eq!(corridor, room);
    }
}
