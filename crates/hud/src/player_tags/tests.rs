use super::*;

const PULSE: TagLaw = TagLaw {
    near: None,
    full_to: 20.0,
    gone_at: 60.0,
    end_scale: 1.0,
    name_chars: None,
};

const PURE: TagLaw = TagLaw {
    near: Some([10.0, 20.0]),
    full_to: 200.0,
    gone_at: 300.0,
    end_scale: 0.5,
    name_chars: Some(3),
};

#[test]
fn alpha_is_full_to_twenty_units_half_at_forty_and_gone_at_sixty() {
    assert_eq!(alpha(PULSE, 1.0, 0.0, true), 1.0);
    assert_eq!(alpha(PULSE, 1.0, 20.0, true), 1.0);
    assert!((alpha(PULSE, 1.0, 40.0, true) - 0.5).abs() < 1.0e-6);
    assert_eq!(alpha(PULSE, 1.0, 60.0, true), 0.0);
    assert_eq!(alpha(PULSE, 1.0, 500.0, true), 0.0);
}

#[test]
fn alpha_is_the_lesser_of_the_fade_and_the_range() {
    assert!((alpha(PULSE, 0.25, 10.0, true) - 0.25).abs() < 1.0e-6);
    assert!((alpha(PULSE, 0.25, 40.0, true) - 0.25).abs() < 1.0e-6);
    assert!((alpha(PULSE, 0.75, 40.0, true) - 0.5).abs() < 1.0e-6);
    assert_eq!(alpha(PULSE, 0.0, 10.0, true), 0.0);
}

#[test]
fn the_option_off_forces_alpha_to_zero_at_any_distance() {
    for distance in [0.0, 5.0, 20.0, 40.0, 59.0] {
        assert_eq!(alpha(PULSE, 1.0, distance, false), 0.0, "{distance}");
    }
}

#[test]
fn pures_tag_fades_in_near_holds_to_two_hundred_and_halves_to_three_hundred() {
    assert_eq!(alpha(PURE, 1.0, 9.0, true), 0.0);
    assert!((alpha(PURE, 1.0, 15.0, true) - 0.5).abs() < 1.0e-6);
    assert_eq!(alpha(PURE, 1.0, 200.0, true), 1.0);
    assert!((alpha(PURE, 1.0, 250.0, true) - 0.5).abs() < 1.0e-6);
    assert_eq!(alpha(PURE, 1.0, 300.0, true), 0.0);
    assert_eq!(scale(PURE, 100.0), 1.0);
    assert!((scale(PURE, 300.0) - 0.5).abs() < 1.0e-6);
    assert_eq!(scale(PULSE, 59.0), 1.0);
    assert_eq!(printed(PURE, "Player"), "Pla");
    assert_eq!(printed(PULSE, "Player"), "Player");
}

#[test]
fn the_fade_rises_at_one_point_two_a_second_and_stops_at_one() {
    let mut fade = 0.0;
    for _ in 0..30 {
        fade = step_fade(fade, 1.0 / 60.0);
    }
    assert!((fade - 0.6).abs() < 1.0e-4, "half a second: {fade}");
    for _ in 0..120 {
        fade = step_fade(fade, 1.0 / 60.0);
    }
    assert_eq!(fade, 1.0);
}

#[test]
fn the_anchor_climbs_two_units_as_the_fade_completes() {
    assert_eq!(raise(0.0), 0.0);
    assert_eq!(raise(0.5), 1.0);
    assert_eq!(raise(1.0), 2.0);
}

#[test]
fn a_craft_is_tagged_when_its_section_bit_is_in_the_views_row() {
    let row = 0b1010u64;
    assert!(in_view_row(Some(1), row));
    assert!(in_view_row(Some(3), row));
    assert!(!in_view_row(Some(0), row));
    assert!(!in_view_row(Some(2), row));
    assert!(in_view_row(Some(63), 1 << 63));
    assert!(!in_view_row(Some(63), !(1 << 63)));
}

#[test]
fn a_section_the_track_does_not_name_is_always_tagged() {
    assert!(in_view_row(None, 0));
    assert!(in_view_row(Some(64), 0));
    assert!(in_view_row(Some(255), 0));
}

#[test]
fn the_anchor_is_raised_along_world_y_whatever_the_craft_does() {
    assert_eq!(anchor([3.0, 10.0, -4.0], 1.0), [3.0, 12.0, -4.0]);
    assert_eq!(anchor([3.0, 10.0, -4.0], 0.5), [3.0, 11.0, -4.0]);
    assert_eq!(anchor([3.0, 10.0, -4.0], 0.0), [3.0, 10.0, -4.0]);
}
