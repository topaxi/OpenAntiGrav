use super::art::Art;
use super::*;

const SIZE: (f32, f32) = (2340.0, 1080.0);
const SCALE: f32 = 272.0 / 1080.0;

fn go() -> touch::Rect {
    touch::go_rect(SIZE, Setup::new(Scheme::Standard, true))
}

fn at(fx: f32, fy: f32) -> (f32, f32) {
    let r = go();
    (r.x + r.w * fx, r.y + r.h * fy)
}

fn list(touches: &Touches, paused: bool, zones: bool, opacity: f32) -> Vec<Draw> {
    let setup = Setup::new(Scheme::Standard, zones);
    draw(&Art::flat(), touches, SIZE, SCALE, paused, setup, opacity)
}

fn fills(list: &[Draw]) -> impl Iterator<Item = ([f32; 4], [f32; 4])> + '_ {
    list.iter().filter_map(|d| match d {
        Draw::Fill { rect, color }
        | Draw::Sprite { rect, color, .. }
        | Draw::RotatedSprite { rect, color, .. } => Some((*rect, *color)),
        _ => None,
    })
}

fn is_lit(c: [f32; 4]) -> bool {
    c[..3] == ZONE_LIT[..3]
}

fn lit(list: &[Draw]) -> usize {
    fills(list).filter(|(_, c)| is_lit(*c)).count()
}

fn words(list: Vec<Draw>) -> Vec<String> {
    list.into_iter()
        .filter_map(|d| match d {
            Draw::Text { text, .. } => Some(text),
            _ => None,
        })
        .collect()
}

#[test]
fn go_carries_the_l_and_r_wings_when_zones_are_on() {
    let mut on = words(list(&Touches::default(), false, true, 1.0));
    on.sort();
    assert_eq!(on, ["GO", "L", "R"]);
}

#[test]
fn the_zone_under_the_finger_lights_and_the_centre_lights_none() {
    let mut touches = Touches::default();
    touches.set_setup(Setup::new(Scheme::Standard, true), SIZE);
    touches.down(1, at(0.9, 0.9), SIZE);
    assert!(lit(&list(&touches, false, true, 1.0)) > 0);
    touches.moved(1, at(0.5, 0.9), SIZE);
    assert_eq!(lit(&list(&touches, false, true, 1.0)), 0);
}

#[test]
fn the_lit_zone_stays_inside_gos_own_shape() {
    let mut touches = Touches::default();
    touches.set_setup(Setup::new(Scheme::Standard, true), SIZE);
    touches.down(1, at(0.1, 0.9), SIZE);
    let go = go();
    let (gx, gy, gw, gh) = (go.x * SCALE, go.y * SCALE, go.w * SCALE, go.h * SCALE);
    for (rect, _) in fills(&list(&touches, false, true, 1.0)).filter(|(_, c)| is_lit(*c)) {
        assert!(rect[0] >= gx && rect[0] + rect[2] <= gx + gw * touch::GO_ZONE_SIDE + 0.01);
        assert!(rect[1] >= gy - 0.01);
        assert!(rect[1] + rect[3] <= gy + gh + 0.01);
    }
}

/// The brief's complaint was an opaque cyan GO: nothing may be near solid,
/// pressed or not, so the track shows through every control.
#[test]
fn nothing_is_opaque_even_pressed() {
    let mut touches = Touches::default();
    touches.set_setup(Setup::new(Scheme::Standard, true), SIZE);
    touches.down(1, at(0.1, 0.9), SIZE);
    touches.down(2, (300.0, 800.0), SIZE);
    for (_, colour) in fills(&list(&touches, false, true, 1.0)) {
        assert!(colour[3] <= 0.9, "{colour:?}");
    }
    for (_, colour) in fills(&list(&touches, false, true, 1.0)).filter(|(_, c)| *c == BODY_HELD) {
        assert!(colour[3] <= 0.45);
    }
}

#[test]
fn a_held_control_draws_a_different_body_and_a_stick_adds_shapes() {
    let idle = list(&Touches::default(), false, false, 1.0);
    let mut touches = Touches::default();
    touches.down(1, go().centre(), SIZE);
    let held = list(&touches, false, false, 1.0);
    assert!(fills(&held).any(|(_, c)| c == BODY_HELD));
    assert!(!fills(&idle).any(|(_, c)| c == BODY_HELD));
    touches.down(2, (300.0, 800.0), SIZE);
    let with_stick = list(&touches, false, false, 1.0);
    assert!(fills(&with_stick).any(|(_, c)| c == STICK_KNOB));
    assert!(!fills(&held).any(|(_, c)| c == STICK_KNOB));
}

#[test]
fn no_two_pieces_of_one_layer_overlap() {
    let mut touches = Touches::default();
    touches.down(1, go().centre(), SIZE);
    let all = list(&touches, false, false, 1.0);
    for layer in [BODY_HELD, EDGE_HELD] {
        let pieces: Vec<_> = fills(&all).filter(|(_, c)| *c == layer).collect();
        assert!(pieces.len() > 2, "{layer:?}");
        for (i, (a, _)) in pieces.iter().enumerate() {
            for (b, _) in &pieces[i + 1..] {
                let x = (a[0] + a[2]).min(b[0] + b[2]) - a[0].max(b[0]);
                let y = (a[1] + a[3]).min(b[1] + b[3]) - a[1].max(b[1]);
                assert!(x <= 0.01 || y <= 0.01, "{a:?} overlaps {b:?}");
            }
        }
    }
}

/// A button is a handful of quads, not a stack of rows.
#[test]
fn a_whole_overlay_is_a_few_dozen_draws() {
    let touches = Demo::StickAndGo.touches(SIZE);
    let n = list(&touches, false, true, 1.0).len();
    assert!(n < 150, "{n} draws");
}

#[test]
fn opacity_scales_every_alpha() {
    let full = list(&Touches::default(), false, true, 1.0);
    let half = list(&Touches::default(), false, true, 0.5);
    assert_eq!(full.len(), half.len());
    for ((_, a), (_, b)) in fills(&full).zip(fills(&half)) {
        assert!((b[3] - a[3] * 0.5).abs() < 1e-5);
    }
}

#[test]
fn pause_is_a_glyph_and_resume_is_a_different_one() {
    let pause = list(&Touches::default(), false, false, 1.0);
    let resume = list(&Touches::default(), true, false, 1.0);
    assert_ne!(pause.len(), resume.len());
    assert!(!words(pause).iter().any(|w| w == "PAUSE" || w == "RESUME"));
}

#[test]
fn the_controls_do_not_overlap_each_other() {
    let layout = touch::layout(SIZE);
    for (i, (_, a)) in layout.iter().enumerate() {
        for (_, b) in &layout[i + 1..] {
            let x = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
            let y = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
            assert!(x <= 0.0 || y <= 0.0, "{a:?} overlaps {b:?}");
        }
    }
}

#[test]
fn everything_stays_inside_the_grid() {
    let width = SIZE.0 * SCALE;
    let touches = Demo::StickAndGo.touches(SIZE);
    for (rect, _) in fills(&list(&touches, false, true, 1.0)) {
        assert!(
            rect[0] >= -0.01 && rect[0] + rect[2] <= width + 0.01,
            "{rect:?}"
        );
        assert!(rect[1] >= -0.01 && rect[1] + rect[3] <= 272.01, "{rect:?}");
    }
}

#[test]
fn the_capture_poses_build_the_fingers_they_name() {
    assert!(Demo::parse("go-left").is_ok() && Demo::parse("nope").is_err());
    assert!(Demo::GoLeft.touches(SIZE).zone_down(GoZone::Left));
    assert!(Demo::GoRight.touches(SIZE).zone_down(GoZone::Right));
    let both = Demo::StickAndGo.touches(SIZE);
    assert!(both.is_down(Control::Accelerate) && both.stick().is_some());
    assert!(!Demo::Idle.touches(SIZE).any());
}

fn lit_area(list: &[Draw]) -> f32 {
    fills(list)
        .filter(|(_, c)| is_lit(*c))
        .map(|(r, _)| r[2] * r[3])
        .sum()
}

#[test]
fn the_separate_brakes_are_drawn_only_with_zones_off() {
    let on = list(&Touches::default(), false, true, 1.0);
    let off = list(&Touches::default(), false, false, 1.0);
    assert_eq!(
        touch::layout_for(SIZE, Setup::new(Scheme::Standard, true)).len(),
        5
    );
    assert_eq!(touch::layout(SIZE).len(), 7);
    // Zones off draws two more controls and none of GO's corner letters; the
    // first drawn control is GO in both.
    assert_eq!(words(off.clone()).iter().filter(|w| *w == "L").count(), 1);
    assert_eq!(words(on).iter().filter(|w| *w == "L").count(), 1);
    let zones_off_shapes = fills(&off).count();
    let zones_on_shapes = fills(&list(&Touches::default(), false, true, 1.0)).count();
    assert_ne!(zones_off_shapes, zones_on_shapes);
}

#[test]
fn the_lit_segment_grows_and_brightens_with_the_pull() {
    let pulled = |fx: f32, fy: f32| {
        let mut touches = Touches::default();
        touches.set_setup(Setup::new(Scheme::Standard, true), SIZE);
        touches.down(1, at(fx, fy), SIZE);
        list(&touches, false, true, 1.0)
    };
    let light = pulled(touch::GO_ZONE_SIDE * 0.7, 0.5);
    let full = pulled(0.0, 0.5);
    assert!(lit_area(&full) > lit_area(&light));
    let alpha = |l: &[Draw]| {
        fills(l)
            .find(|(_, c)| is_lit(*c))
            .map(|(_, c)| c[3])
            .unwrap()
    };
    assert!(alpha(&full) > alpha(&light));
}

#[test]
fn the_generated_textures_are_antialiased_and_reach_the_overlay_sheet() {
    let images = art::images();
    assert_eq!(images.len(), 4);
    let alpha = |image: &oag_hud::sprite::DecodedImage, x: u32, y: u32| {
        image.rgba[((y * image.width + x) * 4 + 3) as usize]
    };
    let disc = &images[0];
    assert_eq!(alpha(disc, 128, 128), 255, "centre");
    assert_eq!(alpha(disc, 0, 0), 0, "corner");
    let partial = (0..disc.width).any(|x| (1..255).contains(&alpha(disc, x, x)));
    assert!(partial, "an antialiased edge has partial coverage");
    assert_eq!(alpha(&images[1], 128, 128), 0, "the ring is hollow");
    let sheet = crate::cursor::sheet(crate::cursor::LAUNCHER, None);
    assert!(Art::from_sheet(&sheet).is_some());
    assert!(Art::from_sheet(&oag_hud::sprite::Sheet::default()).is_none());
}

fn easy_list(touches: &Touches, zones: bool) -> Vec<Draw> {
    let setup = Setup::new(Scheme::Easy, zones);
    draw(&Art::flat(), touches, SIZE, SCALE, false, setup, 1.0)
}

#[test]
fn easy_draws_one_brake_band_in_go_and_no_separate_brakes() {
    let mut on = words(easy_list(&Demo::EasyIdle.touches(SIZE), true));
    on.sort();
    assert_eq!(on, ["BRAKE", "GO"]);
    let mut off = words(easy_list(&Demo::EasyZonesOff.touches(SIZE), false));
    off.sort();
    assert_eq!(
        off,
        ["ABSORB", "BRAKE", "GO"],
        "each half of the bar carries its word"
    );
}

#[test]
fn easys_band_lights_inside_go_only_while_pulled() {
    assert_eq!(lit(&easy_list(&Demo::EasyIdle.touches(SIZE), true)), 0);
    let pulled = easy_list(&Demo::EasyBrake.touches(SIZE), true);
    assert!(lit(&pulled) > 0);
    let go = touch::go_rect(SIZE, Setup::new(Scheme::Easy, true));
    let scale = SCALE;
    for (rect, colour) in fills(&pulled).filter(|(_, c)| is_lit(*c)) {
        assert!(colour[3] > 0.0);
        assert!(
            rect[0] >= go.x * scale - 0.01 && rect[0] + rect[2] <= (go.x + go.w) * scale + 0.01,
            "the lit fill stays inside GO's width: {rect:?}"
        );
        assert!(rect[1] + rect[3] <= (go.y + go.h) * scale + 0.01);
    }
}

#[test]
fn the_easy_poses_are_drawn_with_their_own_setup_and_fingers() {
    assert_eq!(Demo::parse("easy-zones-off"), Ok(Demo::EasyZonesOff));
    assert_eq!(Demo::EasyZonesOff.setup(), Setup::new(Scheme::Easy, false));
    assert_eq!(Demo::Idle.setup(), Setup::new(Scheme::Standard, true));
    let bar = Demo::EasyBarBrake.touches(SIZE);
    assert!(bar.is_down(Control::Accelerate) && bar.is_down(Control::Brake));
    assert!(Demo::EasyBrake.touches(SIZE).brake_pull() > 0.5);
    let past = Demo::GoLeftPast.touches(SIZE);
    assert!(past.zone_down(GoZone::Left) && (past.zone_strength(GoZone::Left) - 1.0).abs() < 1e-4);
    let fire = Demo::GoFire.touches(SIZE);
    assert!(fire.is_down(Control::Accelerate) && fire.is_down(Control::Fire));
}

#[test]
fn easys_stick_draws_a_full_lock_guide_ring() {
    let steered = easy_list(&Demo::EasyBrake.touches(SIZE), true);
    let standard = list(&Demo::StickAndGo.touches(SIZE), false, true, 1.0);
    assert!(
        steered.len() > standard.len() - 5,
        "the guide ring is an extra draw"
    );
}

fn chevrons(list: &[Draw]) -> Vec<[f32; 4]> {
    let triangle = Art::flat().triangle;
    list.iter()
        .filter_map(|d| match d {
            Draw::Sprite { rect, uv, .. } if *uv == triangle => Some(*rect),
            _ => None,
        })
        .collect()
}

#[test]
fn the_drawn_wing_is_as_wide_as_it_was_before_the_core_narrowed() {
    let mut touches = Touches::default();
    touches.set_setup(Setup::new(Scheme::Standard, true), SIZE);
    touches.down(1, at(0.0, 0.5), SIZE);
    let full = list(&touches, false, true, 1.0);
    let wing = 0.14 * SIZE.1 * SCALE;
    let lit_rects: Vec<_> = fills(&full)
        .filter(|(_, c)| is_lit(*c))
        .map(|(r, _)| r)
        .collect();
    let left = lit_rects.iter().map(|r| r[0]).fold(f32::MAX, f32::min);
    let right = lit_rects.iter().map(|r| r[0] + r[2]).fold(0.0f32, f32::max);
    // The lit patch is clipped to GO's outline, one border in from its edge.
    assert!(
        (right - left - wing).abs() < 1.5,
        "the lit wing is {} grid units, the wing was {wing}",
        right - left
    );
    let go = go();
    assert!((go.w * SCALE - (0.25 + 2.0 * 0.14) * SIZE.1 * SCALE).abs() < 0.01);
}

#[test]
fn gos_chevrons_are_the_same_size_in_every_layout_and_inside_the_core() {
    let core = touch::GO_CORE_W * SIZE.1 * SCALE;
    for (setup, demo) in [
        (Setup::new(Scheme::Standard, true), Demo::Idle),
        (Setup::new(Scheme::Standard, false), Demo::IdleButtons),
        (Setup::new(Scheme::Easy, true), Demo::EasyIdle),
        (Setup::new(Scheme::Easy, false), Demo::EasyZonesOff),
    ] {
        let drawn = draw(
            &Art::flat(),
            &demo.touches(SIZE),
            SIZE,
            SCALE,
            false,
            setup,
            1.0,
        );
        let marks = chevrons(&drawn);
        assert_eq!(marks.len(), 2, "{setup:?}");
        let go = touch::go_rect(SIZE, setup);
        let centre = (go.x + go.w / 2.0) * SCALE;
        for m in marks {
            assert!((m[2] - core * GO_CHEVRON).abs() < 0.01, "{setup:?} {m:?}");
            assert!(
                (m[0] + m[2] / 2.0 - centre).abs() < 0.01,
                "{setup:?} centred"
            );
            assert!(m[1] >= go.y * SCALE && m[1] + m[3] <= (go.y + go.h) * SCALE);
        }
    }
}

#[test]
fn easys_go_word_clears_the_chevrons_and_the_bands_divider() {
    let drawn = easy_list(&Demo::EasyIdle.touches(SIZE), true);
    let go = touch::go_rect(SIZE, Setup::new(Scheme::Easy, true));
    let word = drawn
        .iter()
        .find_map(|d| match d {
            Draw::Text { y, text, .. } if text == "GO" => Some(*y),
            _ => None,
        })
        .expect("GO is drawn");
    let chevron_bottom = chevrons(&drawn)
        .iter()
        .map(|m| m[1] + m[3])
        .fold(0.0f32, f32::max);
    let divider = (go.y + go.h * (1.0 - touch::EASY_BAND)) * SCALE;
    assert!(
        word >= chevron_bottom,
        "{word} under the chevrons {chevron_bottom}"
    );
    assert!(
        word + LABEL_HEIGHT <= divider,
        "{word} over the band at {divider}"
    );
}

#[test]
fn easys_bar_is_drawn_where_it_is_hit() {
    let drawn = easy_list(&Demo::EasyZonesOff.touches(SIZE), false);
    let rects = touch::layout_for(SIZE, Setup::new(Scheme::Easy, false));
    let at = |c| rects.iter().find(|(k, _)| *k == c).unwrap().1;
    let (brake, absorb) = (at(Control::Brake), at(Control::Absorb));
    let words: Vec<_> = drawn
        .iter()
        .filter_map(|d| match d {
            Draw::Text { x, text, .. } => Some((text.as_str(), *x)),
            _ => None,
        })
        .collect();
    for (word, half) in [("BRAKE", brake), ("ABSORB", absorb)] {
        let x = words.iter().find(|(w, _)| *w == word).expect("drawn").1;
        assert!((x - half.centre().0 * SCALE).abs() < 0.01, "{word}");
    }
}
