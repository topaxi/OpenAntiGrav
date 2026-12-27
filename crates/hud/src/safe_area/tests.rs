use super::*;

const HD: Space = Space::HD;

fn text(x: f32, y: f32, scale: f32) -> Draw {
    Draw::Text {
        x,
        y,
        scale,
        color: [1.0; 4],
        border: None,
        align: oag_ui::frontend::Align::Left,
        text: "SPEED".into(),
        wrap_width: None,
    }
}

#[test]
fn full_size_places_nothing() {
    assert!(placement(HD, 1.0).is_none());
}

#[test]
fn a_widget_moves_in_about_the_centre_and_shrinks() {
    let at = placement(HD, 0.96).expect("an inset");
    let Some(Draw::Fill { rect, .. }) = inset(
        &Draw::Fill {
            rect: [160.0, 56.0, 1600.0, 954.0],
            color: [1.0; 4],
        },
        &at,
        HD,
    ) else {
        panic!("a fill stays a fill");
    };
    // The measured frame of the original at the comparison save's 96: x 192..1728.
    assert!((rect[0] - 192.0).abs() < 0.01, "{rect:?}");
    assert!((rect[0] + rect[2] - 1728.0).abs() < 0.01, "{rect:?}");
    let Some(Draw::Text { x, y, scale, .. }) = inset(&text(960.0, 540.0, 2.0), &at, HD) else {
        panic!("text stays text");
    };
    assert!(
        (x - 960.0).abs() < 0.01 && (y - 540.0).abs() < 0.01,
        "the centre stays"
    );
    assert!((scale - 1.92).abs() < 1e-4, "{scale}");
}

#[test]
fn the_picture_behind_the_widgets_is_not_moved() {
    let at = placement(HD, 0.9).expect("an inset");
    let clear = Draw::Fill {
        rect: [0.0, 0.0, 1920.0, 1080.0],
        color: [0.0, 0.0, 0.0, 1.0],
    };
    assert_eq!(inset(&clear, &at, HD), None);
    let video = Draw::Video {
        rect: [0.0, 0.0, 1920.0, 1080.0],
        frame: 0,
        position: 0,
        source: oag_ui::frontend::Video::Backdrop,
    };
    assert_eq!(inset(&video, &at, HD), None);
}

#[test]
fn the_fly_by_panel_moves_with_the_widgets_where_a_backdrop_movie_does_not() {
    let at = placement(HD, 0.96).expect("an inset");
    let panel = |source| Draw::Video {
        rect: [500.0, 190.0, 260.0, 170.0],
        frame: 0,
        position: 0,
        source,
    };
    let Some(Draw::Video { rect, .. }) = inset(&panel(oag_ui::frontend::Video::FlyBy), &at, HD)
    else {
        panic!("the fly-by panel is a widget and stays a video draw");
    };
    // The measured frame of the original at the comparison save's 96: the picture's box
    // starts at (518, 204) px and is 250 wide.
    assert!((rect[0] - 518.4).abs() < 0.01, "{rect:?}");
    assert!((rect[1] - 204.0).abs() < 0.01, "{rect:?}");
    assert!((rect[2] - 249.6).abs() < 0.01, "{rect:?}");
    assert_eq!(
        inset(&panel(oag_ui::frontend::Video::Backdrop), &at, HD),
        None
    );
}

#[test]
fn a_pointer_lands_on_the_widget_drawn_under_it() {
    let at = placement(HD, 0.96).expect("an inset");
    let Some(Draw::Text { x, y, .. }) = inset(&text(300.0, 200.0, 1.0), &at, HD) else {
        panic!("text");
    };
    let (gx, gy) = uninset((x, y), 0.96, HD);
    assert!(
        (gx - 300.0).abs() < 0.01 && (gy - 200.0).abs() < 0.01,
        "{gx} {gy}"
    );
}
