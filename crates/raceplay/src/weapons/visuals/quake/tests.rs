use super::*;
use oag_weapons::projectile::quake::{amplitude, rise_lift};

/// HD's law's height at 10 units from the bump 0.3 s into the wave, one tick on.
fn hd_height() -> f32 {
    let age = 0.3;
    let part = 10.0 / oag_weapons::projectile::quake::RISE_RADIUS;
    let raw = amplitude(age) * (1.0 - part * part);
    rise_lift(0.0, raw, amplitude(age), 1.0 / 60.0)
}

#[test]
fn the_drawn_ride_is_the_hd_law_times_the_scale() {
    let height = hd_height();
    assert!(height > 1.0, "the check needs a real lift: {height}");
    let mut fx = QuakeFx::default();
    fx.lift[0] = height;
    assert_eq!(fx.drawn_lift(0), height * QUAKE_FX_RIDE_SCALE);
    assert!((fx.drawn_lift(0) / height - 1.2).abs() < 1e-5);
    assert_eq!(fx.drawn_lift(1), 0.0);
}
