use oag_display::space::Space;

use super::*;
use crate::frontend::{Align, Draw, Video};

const PSP_4X3: (f32, f32, f32, f32) = (0.0, 0.0, 960.0, 720.0);

fn reach(extra: f32) -> Reach {
    Reach {
        extra,
        side: 0.0,
        size: (480.0, 272.0),
        header: 24.0,
        footer: 236.0,
    }
}

fn text(y: f32) -> Draw {
    Draw::Text {
        x: 10.0,
        y,
        scale: 1.0,
        color: [1.0; 4],
        border: None,
        align: Align::Left,
        text: String::from("x"),
        wrap_width: None,
    }
}

fn fill(rect: [f32; 4]) -> Draw {
    Draw::Fill {
        rect,
        color: [1.0; 4],
    }
}

fn rect_of(draw: &Draw) -> [f32; 4] {
    match draw {
        Draw::Fill { rect, .. } | Draw::Sprite { rect, .. } | Draw::Video { rect, .. } => *rect,
        Draw::Text { x, y, .. } => [*x, *y, 0.0, 0.0],
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_window_of_the_grids_own_shape_or_wider_moves_nothing() {
    for viewport in [
        (0.0, 0.0, 480.0, 272.0),
        (0.0, 0.0, 960.0, 544.0),
        (0.0, 0.0, 1440.0, 816.0),
        (0.0, 0.0, 1280.0, 720.0),
        (0.0, 0.0, 2560.0, 1080.0),
    ] {
        assert_eq!(extra_rows(Space::PSP, viewport), 0.0, "{viewport:?}");
    }
    // The `psp` aspect (30:17) is the shape a window opens in, and a 16:9 grid in it must not
    // move either.
    for space in [
        Space::HD,
        Space::PS2,
        Space::VITA,
        Space {
            size: (1920.0, 1080.0),
            display_aspect: 16.0 / 9.0,
        },
    ] {
        for viewport in [(0.0, 0.0, 960.0, 544.0), (0.0, 0.0, 1440.0, 816.0)] {
            assert_eq!(extra_rows(space, viewport), 0.0, "{space:?} {viewport:?}");
        }
    }
}

#[test]
fn a_taller_window_shows_half_the_difference_above_and_half_below() {
    // 960x720 fits the 480 wide grid at two pixels a unit: 360 rows, 88 of them beyond.
    assert!((extra_rows(Space::PSP, PSP_4X3) - 44.0).abs() < 1.0e-3);
    // The PS2's 640x448 grid is shown at 480:272, so its rows are stretched.
    let ps2 = oag_display::space::Space {
        size: (640.0, 448.0),
        display_aspect: 480.0 / 272.0,
    };
    let want = (448.0 * (480.0 / 272.0) / (4.0 / 3.0) - 448.0) / 2.0;
    assert!((extra_rows(ps2, PSP_4X3) - want).abs() < 1.0e-3);
}

#[test]
fn chrome_moves_to_its_edge_and_content_stays() {
    let reach = reach(44.0);
    let mut top = text(19.0);
    reach.chrome(&mut top);
    assert_eq!(rect_of(&top)[1], -25.0);
    let mut middle = text(50.0);
    reach.chrome(&mut middle);
    assert_eq!(rect_of(&middle)[1], 50.0);
    let mut bottom = text(254.0);
    reach.chrome(&mut bottom);
    assert_eq!(rect_of(&bottom)[1], 298.0);
}

#[test]
fn the_footers_ticker_moves_with_the_bar_it_starts_a_unit_above() {
    // Pulse's footer marks start at 236 of 272 and its tip ticker at 235.
    let frame = crate::menu::Frame {
        marks: vec![Draw::Sprite {
            rect: [8.0, 236.0, 30.0, 16.0],
            uv: [0.0, 0.0, 1.0, 1.0],
            color: [1.0; 4],
        }],
        ..Default::default()
    };
    let reach = Reach::new(Space::PSP, PSP_4X3, &frame);
    let mut ticker = text(235.0);
    reach.chrome(&mut ticker);
    assert!((rect_of(&ticker)[1] - (235.0 + reach.extra)).abs() < 1.0e-3);
    // Something a text line higher stays.
    let mut higher = text(226.0);
    reach.chrome(&mut higher);
    assert_eq!(rect_of(&higher)[1], 226.0);
    // A table row starting on the ticker's own line is content and stays with its table, on a
    // screen with a footer among its widgets too.
    let mut row = text(235.0);
    reach.content_with_footer(&mut row);
    assert_eq!(rect_of(&row)[1], 235.0);
}

#[test]
fn content_stays_unless_the_screen_says_its_footer_is_in_it() {
    let reach = reach(44.0);
    // A full table's last rule, 252 of 272: it stays with its table either way.
    for moves in [false, true] {
        let mut rule = fill([0.0, 252.0, 240.0, 1.0]);
        let mut prompt = text(254.0);
        let mut heading = text(10.0);
        for draw in [&mut rule, &mut prompt, &mut heading] {
            if moves {
                reach.content_with_footer(draw);
            } else {
                reach.content(draw);
            }
        }
        assert_eq!(rect_of(&rule), [0.0, 252.0, 240.0, 1.0]);
        assert_eq!(rect_of(&prompt)[1], if moves { 298.0 } else { 254.0 });
        // A heading high in the content is not chrome: it stays with what it heads.
        assert_eq!(rect_of(&heading)[1], 10.0);
    }
}

#[test]
fn an_appended_footer_goes_by_position_and_a_wholly_footer_list_goes_down() {
    let reach = reach(44.0);
    // HD's legend hangs a caption at the top beside its prompts at the bottom.
    let mut legend = vec![text(10.0), text(254.0)];
    reach.appended(&mut legend);
    assert_eq!(rect_of(&legend[0])[1], -34.0);
    assert_eq!(rect_of(&legend[1])[1], 298.0);
    let mut photo = vec![text(212.0), text(242.0)];
    reach.down(&mut photo);
    assert_eq!(rect_of(&photo[0])[1], 256.0);
    assert_eq!(rect_of(&photo[1])[1], 286.0);
}

#[test]
fn a_full_grid_fill_stretches_and_a_full_grid_picture_scales() {
    let reach = reach(44.0);
    let mut dim = fill([0.0, 0.0, 480.0, 272.0]);
    reach.content(&mut dim);
    assert_eq!(rect_of(&dim), [0.0, -44.0, 480.0, 360.0]);
    let mut picture = Draw::Video {
        rect: [0.0, 0.0, 480.0, 272.0],
        frame: 0,
        position: 0,
        source: Video::Backdrop,
    };
    reach.chrome(&mut picture);
    let [x, y, w, h] = rect_of(&picture);
    assert_eq!((y, h), (-44.0, 360.0));
    // Uniform: the same factor both ways, centred.
    assert!((w / 480.0 - h / 272.0).abs() < 1.0e-4);
    assert!((x + w / 2.0 - 240.0).abs() < 1.0e-3);
}

#[test]
fn a_layers_flatten_applies_the_reach_once() {
    let mut layers = crate::menu::Layers {
        chrome: vec![text(19.0)],
        body: vec![text(100.0)],
        ..Default::default()
    };
    layers.reach = reach(44.0);
    let flat = layers.flatten();
    assert_eq!(rect_of(&flat[0])[1], -25.0);
    assert_eq!(rect_of(&flat[1])[1], 100.0);
}

/// 1920x1080 shows 1.78 columns beyond a 480:272 grid on each side, the shape itself none.
#[test]
fn a_wider_window_shows_columns_beside_the_grid() {
    let at = |width, height| extra_columns(Space::PSP, (0.0, 0.0, width, height));
    assert!(at(1440.0, 816.0).abs() < 1e-3);
    assert_eq!(at(960.0, 720.0), 0.0);
    assert!((at(1920.0, 1080.0) - 1.78).abs() < 0.01);
    assert!((at(2560.0, 1080.0) - 82.4).abs() < 0.1);
}

#[test]
fn on_a_wider_window_the_dim_and_full_width_strips_reach_the_sides_and_content_stays() {
    let wide = Reach {
        side: 80.0,
        ..reach(0.0)
    };
    let grown = |rect| {
        let mut draw = fill(rect);
        wide.content(&mut draw);
        rect_of(&draw)
    };
    assert_eq!(grown([0.0, 0.0, 480.0, 272.0]), [-80.0, 0.0, 640.0, 272.0]);
    assert_eq!(grown([0.0, 90.0, 480.0, 20.0]), [-80.0, 90.0, 640.0, 20.0]);
    assert_eq!(grown([20.0, 90.0, 440.0, 20.0]), [20.0, 90.0, 440.0, 20.0]);
    let mut title = text(10.0);
    wide.chrome(&mut title);
    assert_eq!(rect_of(&title), [10.0, 10.0, 0.0, 0.0]);
}
