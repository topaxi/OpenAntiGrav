use super::*;
use oag_title::hud::CountdownPass;

const PASS: CountdownPass = CountdownPass {
    fov_y: 1.0,
    near: 20.0,
    far: 100.0,
};

const PULSE: StartCountdown = StartCountdown::Digits(DigitCountdown {
    pass: PASS,
    art_zero_tick: 91,
    ring_first_tick: 92,
    ring_fade_tick: 271,
    hidden_tick: 331,
    ring_rgb: [23, 5, 5],
});

const PURE: StartCountdown = StartCountdown::Rings(RingCountdown {
    pass: PASS,
    ready_tick: 92,
    go_tick: 272,
    ready_rgb: [0, 114, 206],
    go_rgb: [0, 240, 96],
    ready_string: "HUD_Ready...",
    go_string: "HUD_GO!",
});

fn at(art: StartCountdown, tick: u64) -> Option<Shown> {
    shown(Some(art), tick, tick as f32 / 60.0, false)
}

#[test]
fn a_gantry_or_a_title_without_a_countdown_shows_nothing() {
    assert!(shown(Some(PULSE), 150, 2.5, true).is_none());
    assert!(shown(None, 150, 2.5, false).is_none());
}

#[test]
fn the_digits_run_from_ready_to_past_the_release_on_one_clock() {
    assert!(at(PULSE, 90).is_none());
    assert_eq!(at(PULSE, 91).unwrap().digits, Some(0.0));
    // No jump at the release: the original's is a gantry's, and this has none.
    for tick in [130, 272, 288, 330] {
        let seconds = at(PULSE, tick).unwrap().digits.unwrap();
        assert!(
            (seconds - (tick - 91) as f32 / 60.0).abs() < 1e-4,
            "tick {tick}: {seconds}"
        );
    }
    assert!(at(PULSE, 331).is_none());
}

#[test]
fn the_digit_ring_is_whole_until_the_release_then_fades_cubed() {
    assert_eq!(at(PULSE, 91).unwrap().ring, None);
    let alpha = |tick| at(PULSE, tick).and_then(|s| s.ring).map(|r| r.alpha);
    assert_eq!(alpha(92), Some(1.0));
    assert_eq!(alpha(271), Some(1.0));
    // `(1 - (2 t)^3)` with `t` from tick 271: 15 ticks is half a second's half.
    assert!((alpha(286).unwrap() - 0.875).abs() < 1e-3);
    assert_eq!(alpha(301), None);
    assert_eq!(at(PULSE, 150).unwrap().ring.unwrap().rgb, [23, 5, 5]);
}

#[test]
fn ready_is_typed_a_glyph_every_two_ticks_and_fades() {
    let word = |tick| at(PURE, tick).and_then(|s| s.word);
    assert_eq!(word(93), None);
    assert_eq!(word(94).unwrap().typed, Some(1));
    assert_eq!(word(102).unwrap().typed, Some(5));
    assert_eq!(word(108).unwrap().typed, Some(8));
    assert_eq!(word(140).unwrap().alpha, 1.0);
    assert!(word(170).unwrap().alpha < 0.6);
    assert_eq!(word(201), None);
}

#[test]
fn go_is_whole_from_the_release_and_gone_by_314() {
    let word = at(PURE, 272).unwrap().word.unwrap();
    assert_eq!((word.widget, word.typed), ("GoText", None));
    assert!((word.scale - 1.35).abs() < 1e-3);
    assert_eq!(word.alpha, 1.0);
    assert!(at(PURE, 313).unwrap().word.unwrap().alpha > 0.0);
    assert!(at(PURE, 314).is_none());
}

/// The ring depths, over the widget's authored -70, that the projected radius of
/// the original's frames is measured against.
#[test]
fn the_rings_recede_until_the_release_and_then_rush_in() {
    let ring = |tick| at(PURE, tick).unwrap().ring.unwrap();
    assert!(at(PURE, 92).is_none());
    assert!(ring(94).alpha < 0.1 && ring(130).alpha == 1.0);
    assert_eq!(ring(106).rgb, [0, 114, 206]);
    assert_eq!(ring(272).rgb, [0, 240, 96]);
    let depth = |tick| -70.0 + ring(tick).advance;
    assert!((depth(272) - -100.0).abs() < 0.2, "{}", depth(272));
    assert!((depth(280) - -86.67).abs() < 0.2, "{}", depth(280));
    assert!((depth(304) - -46.67).abs() < 0.2, "{}", depth(304));
}
