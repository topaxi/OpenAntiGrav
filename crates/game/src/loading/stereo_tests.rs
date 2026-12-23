use oag_raceplay::stereo::Side;

use super::*;

const DEPTH: [f32; 3] = [-0.012, -0.006, 0.004];

fn screen() -> Screen {
    Screen::new(
        &Assets {
            wave_depth: Some(DEPTH),
            ..Assets::default()
        },
        AUTHORED_LINE_HEIGHT,
        0,
        None,
    )
}

/// How far apart the eyes draw each band's left edge, and that nothing else differs.
fn disparities(left: &[Quad], right: &[Quad]) -> [f32; 3] {
    let mut out = [f32::NAN; 3];
    for (index, (l, r)) in left.iter().zip(right).enumerate() {
        assert_eq!((l.y, l.u0, l.u1, l.alpha), (r.y, r.u0, r.u1, r.alpha));
        assert_eq!(l.w, r.w, "both eyes stretch the line alike");
        let apart = r.x - l.x;
        let band = index % 3;
        if out[band].is_nan() {
            out[band] = apart;
        }
        assert!((apart - out[band]).abs() < 1e-6, "one disparity to a band");
    }
    out
}

/// The three lines stand at three depths, each by the authored amount at `3D DEPTH` 100 and
/// half of it at 50, and both eyes still reach both edges of the screen.
#[test]
fn each_band_of_the_wave_has_a_depth_of_its_own() {
    for share in [1.0, 0.5] {
        let mut screen = screen();
        let left = screen.eye_quads(Some((Side::Left, share)));
        let right = screen.eye_quads(Some((Side::Right, share)));
        let got = disparities(&left, &right);
        for (got, depth) in got.iter().zip(DEPTH) {
            assert!((got - depth * share).abs() < 1e-6, "{got} for {depth}");
        }
        for eye in [&left, &right] {
            for band in 0..3 {
                let columns: Vec<&Quad> = eye.iter().skip(band).step_by(3).collect();
                let first = columns[0];
                let last = columns[columns.len() - 1];
                assert!(
                    first.x <= 1e-6,
                    "band {band} bares the left edge: {}",
                    first.x
                );
                assert!(
                    last.x + last.w >= 1.0 - 1e-6,
                    "band {band} bares the right edge"
                );
            }
        }
    }
}

/// At `3D DEPTH` 0 the eyes draw the mono wave, bit for bit.
#[test]
fn no_depth_draws_the_mono_wave_in_both_eyes() {
    let (mut mono, mut stereo) = (screen(), screen());
    let flat = mono.eye_quads(None);
    assert_eq!(stereo.eye_quads(Some((Side::Left, 0.0))), flat);
    assert_eq!(stereo.eye_quads(Some((Side::Right, 0.0))), flat);
}

/// The second eye draws the first eye's walk: the generator advances once a frame, so the next
/// frame's line is the mono screen's.
#[test]
fn both_eyes_share_one_walk_a_frame() {
    let (mut mono, mut stereo) = (screen(), screen());
    for _ in 0..3 {
        let flat = mono.eye_quads(None);
        let left = stereo.eye_quads(Some((Side::Left, 1.0)));
        let right = stereo.eye_quads(Some((Side::Right, 1.0)));
        let y = |quads: &[Quad]| quads.iter().map(|q| q.y.to_bits()).collect::<Vec<_>>();
        assert_eq!(y(&left), y(&flat), "the left eye walks the mono line");
        assert_eq!(y(&right), y(&flat), "the right eye draws that walk again");
    }
}
