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
fn a_list_keeps_the_picture_behind_its_widgets() {
    let clear = Draw::Fill {
        rect: [0.0, 0.0, 1920.0, 1080.0],
        color: [1.0, 1.0, 1.0, 1.0],
    };
    let backdrop = Draw::Sprite {
        rect: [0.0, 0.0, 1920.0, 1080.0],
        uv: [0.0, 0.0, 1.0, 1.0],
        color: [1.0, 1.0, 1.0, 1.0],
    };
    let list = [clear.clone(), backdrop.clone(), text(960.0, 540.0, 2.0)];
    let moved = inset_list(&list, 0.9, HD);
    assert_eq!(moved.len(), 3);
    assert_eq!(moved[0], clear);
    assert_eq!(moved[1], backdrop);
    assert_ne!(moved[2], list[2]);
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

/// Whatever the HUD draws on a craft ([`anchor_to_craft`]) lands back on the craft once the
/// frame is scaled by the safe area: near a corner, in the middle and near the far edge, on HD's
/// grid and Pulse's, at the slider's ends and the default.
#[test]
fn a_mark_on_a_craft_stays_on_it_inside_the_safe_area() {
    for space in [Space::HD, Space::PSP] {
        let (w, h) = space.size;
        let places = [
            [w * 0.03, h * 0.05],
            [w * 0.5, h * 0.5],
            [w * 0.96, h * 0.9],
        ];
        for scale in [0.8, 0.9, 1.0] {
            for craft in places {
                let readout = Readout {
                    player_tags: vec![tag(craft)],
                    rear_markers: vec![marker(craft)],
                    score_popups: popups(craft),
                    ..Readout::default()
                };
                let moved = anchor_to_craft(&readout, scale, space, None);
                let popup = moved.score_popups[0].expect("the popup");
                for at in [
                    moved.player_tags[0].screen,
                    moved.rear_markers[0].screen,
                    [popup.x, popup.y],
                ] {
                    let [x, y] = drawn(at, scale, space);
                    assert!(
                        (x - craft[0]).abs() < 0.01 && (y - craft[1]).abs() < 0.01,
                        "{scale} {craft:?}: drawn at {x}, {y}"
                    );
                }
            }
        }
    }
}

/// The same under the `Dynamic HUD` warp, which bends the frame after the inset.
#[test]
fn a_mark_on_a_craft_stays_on_it_on_a_bent_hud() {
    let space = Space::PSP;
    let amplitude = crate::concave::AMPLITUDE;
    for scale in [0.9, 1.0] {
        for craft in [[20.0, 20.0], [240.0, 40.0], [430.0, 240.0]] {
            let readout = Readout {
                player_tags: vec![tag(craft)],
                ..Readout::default()
            };
            let moved = anchor_to_craft(&readout, scale, space, Some((amplitude, [0.0; 2])));
            let [x, y] = drawn(moved.player_tags[0].screen, scale, space);
            let y = y + crate::concave::dy(x, y, space.size, amplitude);
            assert!(
                (x - craft[0]).abs() < 0.01 && (y - craft[1]).abs() < 0.01,
                "{scale} {craft:?}: drawn at {x}, {y}"
            );
        }
    }
}

#[test]
fn a_reticle_on_a_craft_stays_on_it_inside_the_safe_area() {
    let space = Space::HD;
    for craft in [[60.0, 40.0], [960.0, 540.0], [1850.0, 1000.0]] {
        let mut sight = oag_race::sight::Sight::new([space.size.0, space.size.1]);
        sight.follow(
            1.0 / 60.0,
            Some(oag_race::sight::Projected {
                screen: craft,
                distance: 40.0,
            }),
            true,
        );
        for _ in 0..200 {
            sight.follow(
                1.0 / 60.0,
                Some(oag_race::sight::Projected {
                    screen: craft,
                    distance: 40.0,
                }),
                true,
            );
        }
        assert!(sight.visible());
        let was = sight.centre();
        let readout = Readout {
            sight: Some(sight),
            ..Readout::default()
        };
        let moved = anchor_to_craft(&readout, 0.9, space, None);
        let [x, y] = drawn(moved.sight.expect("the sight").centre(), 0.9, space);
        assert!(
            (x - was[0]).abs() < 0.01 && (y - was[1]).abs() < 0.01,
            "{craft:?}: drawn at {x}, {y}, not {was:?}"
        );
    }
}

/// Where `safe_area_frame` draws a point of a frame's text.
fn drawn(at: [f32; 2], scale: f32, space: Space) -> [f32; 2] {
    let frame = Frame {
        hud_text: vec![text(at[0], at[1], 1.0)],
        ..Frame::default()
    };
    let [Draw::Text { x, y, .. }] = safe_area_frame(frame, scale, space.size).hud_text[..] else {
        panic!("the text stays");
    };
    [x, y]
}

fn tag(screen: [f32; 2]) -> crate::player_tags::PlayerTag {
    crate::player_tags::PlayerTag {
        screen,
        alpha: 1.0,
        name: "A".into(),
        scale: 1.0,
    }
}

fn marker(screen: [f32; 2]) -> crate::reverse_view::RearMarker {
    crate::reverse_view::RearMarker {
        slot: 1,
        screen,
        distance: 40.0,
        armed: false,
    }
}

fn popups([x, y]: [f32; 2]) -> [Option<crate::score_popup::ScorePopup>; crate::SCORE_POPUPS] {
    let mut popups = [None; crate::SCORE_POPUPS];
    popups[0] = Some(crate::score_popup::ScorePopup {
        points: 1.0,
        style: oag_title::eliminator::PopupStyle::HD,
        x,
        y,
        alpha: 255,
    });
    popups
}
