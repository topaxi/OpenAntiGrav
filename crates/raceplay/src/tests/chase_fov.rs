//! The chase view's field-of-view rules, public outside the `view` feature for a caller that
//! draws without the renderer: the original's speed widen (`speed_widened_fov_deg`), the boost
//! kick's widen (`boost_kicked_fov`) and its step (`step_boost_kick`).

use crate::{BOOST_FOV_CLOSE_RATE, boost_kicked_fov, speed_widened_fov_deg, step_boost_kick};

#[test]
fn the_speed_widen_adds_degrees_by_forward_speed_within_the_guard() {
    assert_eq!(speed_widened_fov_deg(60.0, 0.0), 60.0);
    assert!((speed_widened_fov_deg(60.0, 100.0) - 67.5).abs() < 1e-4);
    // Backwards narrows it, as the original does.
    assert!(speed_widened_fov_deg(60.0, -20.0) < 60.0);
    assert_eq!(speed_widened_fov_deg(60.0, 1.0e6), 179.0);
    assert_eq!(speed_widened_fov_deg(60.0, -1.0e6), 1.0);
}

#[test]
fn a_closed_kick_leaves_the_fov_bit_identical_and_an_open_one_widens_it() {
    let fov = 1.1_f32;
    assert_eq!(boost_kicked_fov(fov, 0.0, 0.32).to_bits(), fov.to_bits());
    let gain = oag_display::display::BoostFovKick::OFFERED[3].gain();
    let half = boost_kicked_fov(fov, 0.5, gain);
    let full = boost_kicked_fov(fov, 1.0, gain);
    assert!(fov < half && half < full, "{fov} {half} {full}");
    assert!(((full * 0.5).tan() - (fov * 0.5).tan() * (1.0 + gain)).abs() < 1e-5);
}

#[test]
fn the_kick_opens_while_boosting_and_closes_to_exactly_zero() {
    let dt = 1.0 / 60.0;
    let mut kick = 0.0;
    for _ in 0..30 {
        kick = step_boost_kick(kick, true, dt);
    }
    assert!(kick > 0.9 && kick <= 1.0, "{kick}");
    let opened = kick;
    kick = step_boost_kick(kick, false, dt);
    assert!((opened - kick - opened * BOOST_FOV_CLOSE_RATE * dt).abs() < 1e-6);
    for _ in 0..600 {
        kick = step_boost_kick(kick, false, dt);
    }
    assert_eq!(kick.to_bits(), 0.0_f32.to_bits());
}
