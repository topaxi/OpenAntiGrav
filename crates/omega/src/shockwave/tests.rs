use super::*;

/// The Bomb's second ring (`0x01a86360`) at four ages against `Shockwave_Update`'s law.
#[test]
fn the_bombs_wide_ring_runs_the_read_law() {
    let ring = &RIPPLES.bomb[1];
    assert!(ring.at(0.39).is_none(), "drawn before its delay");
    assert!(ring.at(1.71).is_none(), "drawn past its life");
    // (age past the delay, outermost radius, strength, alpha)
    let expected = [
        (0.075, 8.0 + 24.0 * (0.075_f32 / 1.3).powf(1.0 / 1.5), 0.5),
        (0.65, 8.0 + 24.0 * 0.5_f32.powf(1.0 / 1.5), 1.0),
        (1.175, 8.0 + 24.0 * (1.175_f32 / 1.3).powf(1.0 / 1.5), 0.5),
    ];
    for (shown, outer, alpha) in expected {
        let moment = ring.at(0.4 + shown).expect("the ring is alive");
        let t = shown / 1.3;
        let strength = 300.0 - 50.0 * t.powf(1.0 / 0.9);
        assert!((moment.radii[3] - outer).abs() < 1e-3, "{moment:?}");
        assert!((moment.strength - strength).abs() < 1e-2, "{moment:?}");
        assert!((moment.alpha - alpha).abs() < 1e-3, "{moment:?}");
        let phase = std::f32::consts::TAU * 20.0 * (shown + 1.0 / 60.0) / 1.3;
        assert!((moment.phase - phase).abs() < 1e-2, "{moment:?}");
    }
}

#[test]
fn the_radii_stay_in_order() {
    for ring in RIPPLES.bomb.iter().chain(RIPPLES.craft_end.iter()) {
        let moment = ring.at(ring.delay).expect("the first frame");
        assert!(
            moment.radii.windows(2).all(|pair| pair[0] < pair[1]),
            "{:?}",
            moment.radii
        );
    }
}
