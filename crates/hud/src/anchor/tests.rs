use oag_display::space::Space;
use oag_tables::fexml::parse;
use oag_title::hud::span::SpanLimits;

use super::*;

const PLAIN: SpanLimits = SpanLimits::PLAIN;
const AREA: [f32; 4] = [0.0, 0.0, 480.0, 272.0];

fn image(name: &str, y: i32, height: i32) -> String {
    format!(
        r#"<Image name="{name}"><Values x="10" y="{y}" width="20" height="{height}" Src="a.mip"/></Image>"#
    )
}

fn read(body: &str) -> (Layout, Anchors) {
    let tree = parse(&format!("<Screen>{body}</Screen>"));
    let layout = Layout::from_tree(&tree);
    let anchors = Anchors::read(&Authored::keep(tree), AREA, Vec::new(), PLAIN);
    (layout, anchors)
}

fn edge(layout: &Layout, anchors: &Anchors, name: &str) -> Edge {
    let sprite = layout.sprite(name).expect(name);
    anchors.edge(name, sprite.rect, AREA)
}

#[test]
fn a_group_hangs_from_one_edge_as_a_whole() {
    // The plate reaches into the middle of the screen; its group does not.
    let body = format!(
        r#"<Item name="Times" OffsetX="0" OffsetY="160">{}{}</Item>"#,
        image("Caption", 10, 10),
        image("Time", 90, 10),
    );
    let (layout, anchors) = read(&body);
    assert_eq!(edge(&layout, &anchors, "Caption"), Edge::Bottom);
    assert_eq!(edge(&layout, &anchors, "Time"), Edge::Bottom);
}

#[test]
fn a_group_across_the_screen_stays_whole_where_it_is() {
    // A gauge running the height of the screen: moving its ends apart would tear it.
    let body = format!(
        r#"<Item name="Gauge" OffsetX="0" OffsetY="0">{}{}{}</Item>"#,
        image("High", 10, 10),
        image("Half", 130, 10),
        image("Low", 250, 10),
    );
    let (layout, anchors) = read(&body);
    for name in ["High", "Half", "Low"] {
        assert_eq!(edge(&layout, &anchors, name), Edge::Middle, "{name}");
    }
}

#[test]
fn an_origin_just_off_the_screen_is_on_it_and_a_parked_one_is_not() {
    let body = r#"
        <Text name="Caption"><Values x="4" y="-1"/></Text>
        <Text name="Parked"><Values x="4" y="-277"/></Text>
        <Text name="Origin"><Values x="0" y="0"/></Text>"#;
    let (_, anchors) = read(body);
    assert_eq!(
        anchors.edge("Caption", [4.0, -1.0, 0.0, 0.0], AREA),
        Edge::Top
    );
    assert_eq!(
        anchors.edge("Parked", [4.0, -277.0, 0.0, 0.0], AREA),
        Edge::Middle
    );
    assert_eq!(
        anchors.edge("Origin", [0.0, 0.0, 0.0, 0.0], AREA),
        Edge::Middle
    );
}

#[test]
fn an_element_with_no_values_does_not_stretch_its_group() {
    let body = format!(
        r#"<Item name="Messages" OffsetX="0" OffsetY="40"><Text name="Holder">{}</Text></Item>"#,
        image("Line", 60, 10),
    );
    let (layout, anchors) = read(&body);
    assert_eq!(edge(&layout, &anchors, "Line"), Edge::Middle);
}

#[test]
fn what_rings_the_craft_stays() {
    let tree = parse(&format!(
        "<Screen>{}</Screen>",
        image("ProxBackground", 250, 10)
    ));
    let layout = Layout::from_tree(&tree);
    let anchors = Anchors::read(&Authored::keep(tree), AREA, vec!["Prox"], PLAIN);
    assert_eq!(edge(&layout, &anchors, "ProxBackground"), Edge::Middle);
}

#[test]
fn a_screen_of_the_grids_shape_or_wider_moves_nothing() {
    let space = Space::PSP;
    for target in [(480.0, 272.0), (960.0, 544.0), (2560.0, 1080.0)] {
        assert_eq!(vertical_margin(space, target), 0.0, "{target:?}");
    }
    let body = format!("{}{}", image("High", 10, 10), image("Low", 250, 10));
    let (layout, anchors) = read(&body);
    assert_eq!(
        anchors.reflow(&layout, AREA, [0.0; 2], false).sprites,
        layout.sprites,
        "a layout reflowed by nothing is the authored one"
    );
}

#[test]
fn a_taller_screen_moves_each_group_out_by_the_letterbox() {
    let space = Space::PSP;
    let margin = vertical_margin(space, (1024.0, 768.0));
    // 1024 wide fits the grid at 1024 x 580, so 94 px are left above and below it: 44 grid units.
    assert!((margin - 44.0).abs() < 0.5, "{margin}");
    let body = format!("{}{}", image("High", 10, 10), image("Low", 250, 10));
    let (layout, anchors) = read(&body);
    let moved = anchors.reflow(&layout, AREA, [0.0, margin], false);
    let y = |layout: &Layout, name: &str| layout.sprite(name).expect(name).rect[1];
    assert_eq!(y(&moved, "High"), y(&layout, "High") - margin);
    assert_eq!(y(&moved, "Low"), y(&layout, "Low") + margin);
    assert_eq!(
        moved.sprite("High").expect("High").rect[2..],
        layout.sprite("High").expect("High").rect[2..]
    );
}

#[test]
fn a_split_layout_takes_the_whole_screens_edge_by_name() {
    let (_, whole) = read(&image("Box", 4, 8).replace(r#"x="10""#, r#"x="230""#));
    let (layout, mut split) = read(&image("Box", 120, 8));
    assert_eq!(edge(&layout, &split, "Box"), Edge::Middle);
    split.inherit(&whole);
    assert_eq!(edge(&layout, &split, "Box"), Edge::Top);
    let rect = layout.sprite("Box").expect("Box").rect;
    assert_eq!(split.hang("Box", rect, AREA).side, Side::Left);
}

/// Untouched, the rows give exactly the margins a screen's shape gave without them: none
/// across, and the letterbox band down.
#[test]
fn untouched_rows_move_nothing_the_shape_did_not() {
    for space in [Space::PSP, Space::VITA] {
        for target in [
            (1024.0, 768.0),
            (1280.0, 800.0),
            (1920.0, 1080.0),
            (3440.0, 1440.0),
        ] {
            assert_eq!(
                Span::default().margins(PLAIN, space, target),
                [0.0, vertical_margin(space, target)],
                "{target:?}"
            );
        }
    }
}

/// The rows span their share of the screen: at 100 the grid's edges land on the screen's, and
/// below it the groups come in towards the middle.
#[test]
fn a_row_spans_its_share_of_the_screen() {
    let space = Space::PSP;
    let target = (3440.0, 1440.0);
    let [scale, _] = oag_display::space::letterbox_in((3440, 1440), space.display_aspect);
    for percent in [
        lowest_width(PLAIN, space, target),
        PLAIN.lowest_width,
        80,
        100,
    ] {
        let span = Span {
            hud_width: Some(percent),
            hud_height: None,
        };
        let [across, _] = span.margins(PLAIN, space, target);
        let spanned = (space.size.0 + 2.0 * across) * scale / space.size.0;
        assert!(
            (spanned - f32::from(percent) / 100.0).abs() < 1.0e-5,
            "{percent}: {spanned}"
        );
    }
    let below = Span {
        hud_width: Some(10),
        hud_height: Some(10),
    };
    let lowest = Span {
        hud_width: Some(lowest_width(PLAIN, space, target)),
        hud_height: Some(MIN_HEIGHT),
    };
    assert_eq!(
        below.margins(PLAIN, space, target),
        lowest.margins(PLAIN, space, target)
    );
    assert_eq!(default_width(PLAIN, space, (1920.0, 1080.0)), 100);
    assert_eq!(default_width(PLAIN, space, target), 74);
}

#[test]
fn pulled_in_rows_move_each_group_towards_the_middle() {
    let body = format!("{}{}", image("High", 10, 10), image("Low", 250, 10));
    let (layout, anchors) = read(&body);
    let moved = anchors.reflow(&layout, AREA, [-40.0, -30.0], false);
    let at = |layout: &Layout, name: &str| layout.sprite(name).expect(name).rect;
    assert_eq!(at(&moved, "High")[0], at(&layout, "High")[0] + 40.0);
    assert_eq!(at(&moved, "High")[1], at(&layout, "High")[1] + 30.0);
    assert_eq!(at(&moved, "Low")[1], at(&layout, "Low")[1] - 30.0);
}

/// A column reaching past the middle stays where it is while its list is drawn, and comes down
/// with its neighbours while it is not.
#[test]
fn a_tall_column_holds_only_while_its_list_is_drawn() {
    let body = format!(
        r#"<Item name="Score" OffsetX="0" OffsetY="0">{}{}</Item>"#,
        image("Head", 10, 10),
        image("Row", 170, 10),
    );
    let (layout, anchors) = read(&body);
    let y = |listed| {
        anchors
            .reflow(&layout, AREA, [0.0, -30.0], listed)
            .sprite("Head")
            .expect("Head")
            .rect[1]
    };
    let authored = layout.sprite("Head").expect("Head").rect[1];
    assert_eq!(y(true), authored);
    assert_eq!(y(false), authored + 30.0);
}

#[test]
fn a_squeezed_view_takes_that_share_of_the_pull() {
    let span = Span {
        hud_width: Some(66),
        hud_height: Some(70),
    };
    let screen = (1920.0, 1080.0);
    let halves = [(1920.0, 540.0), (960.0, 1080.0)].map(|view| span.in_view(view, screen));
    assert_eq!(
        (halves[0].hud_width, halves[0].hud_height),
        (Some(66), Some(85))
    );
    assert_eq!(
        (halves[1].hud_width, halves[1].hud_height),
        (Some(95), Some(70))
    );
    assert_eq!(span.in_view((960.0, 540.0), screen), span);
    assert_eq!(
        Span::default().in_view((1920.0, 540.0), screen),
        Span::default()
    );
}

#[test]
fn a_drawn_list_stops_the_height_row_higher() {
    let span = Span {
        hud_width: Some(70),
        hud_height: Some(MIN_HEIGHT),
    };
    assert_eq!(span.for_list(false), span);
    assert_eq!(span.for_list(true).hud_height, Some(MIN_HEIGHT_LISTED));
    assert_eq!(span.for_list(true).hud_width, Some(70));
    assert_eq!(Span::default().for_list(true), Span::default());
}

#[test]
fn the_lowest_width_follows_the_screens_shape() {
    for (space, screen, lowest, untouched) in [
        (Space::PSP, (1024.0, 768.0), 68, 100),
        (Space::PSP, (1920.0, 1080.0), 68, 100),
        (Space::PSP, (2560.0, 1080.0), 52, 74),
        (Space::PSP, (3440.0, 1440.0), 52, 74),
        (Space::PSP, (3840.0, 1080.0), 34, 50),
    ] {
        assert_eq!(lowest_width(PLAIN, space, screen), lowest, "{screen:?}");
        assert_eq!(default_width(PLAIN, space, screen), untouched, "{screen:?}");
    }
}

#[test]
fn a_value_under_the_screens_lowest_is_drawn_at_it() {
    let span = |width, height| Span {
        hud_width: Some(width),
        hud_height: Some(height),
    };
    let screen = (1024.0, 768.0);
    assert_eq!(
        span(40, 40).margins(PLAIN, Space::PSP, screen),
        span(68, 70).margins(PLAIN, Space::PSP, screen)
    );
    assert_eq!(
        span(40, 40).on_screen(PLAIN, Space::PSP, screen),
        span(68, 70)
    );
    let ultrawide = (3840.0, 1080.0);
    assert_eq!(
        span(40, 90).on_screen(PLAIN, Space::PSP, ultrawide),
        span(40, 90)
    );
}

/// A title's own lowest width is a share of its grid's shape, so it follows the screen's too.
#[test]
fn a_titles_lowest_width_follows_the_screens_shape() {
    let limits = SpanLimits {
        lowest_width: 76,
        ..PLAIN
    };
    for (screen, lowest) in [
        ((1024.0, 768.0), 76),
        ((1920.0, 1080.0), 76),
        ((2560.0, 1080.0), 58),
        ((3840.0, 1080.0), 38),
    ] {
        assert_eq!(
            lowest_width(limits, Space::PSP, screen),
            lowest,
            "{screen:?}"
        );
    }
}

/// The lap-line time gap box follows its side as far as the title says and stays there, on a
/// screen of any shape; the rest of that side goes on.
#[test]
fn the_time_gap_box_stops_where_the_title_says() {
    let body = format!(
        r#"<Item OffsetX="10" OffsetY="20"><Text name="TimeDiffText"><Values x="10" y="0"/></Text></Item>{}"#,
        image("Other", 20, 10)
    );
    let tree = parse(&format!("<Screen>{body}</Screen>"));
    let layout = Layout::from_tree(&tree);
    let limits = SpanLimits {
        gap_box_stops: Some(94),
        ..PLAIN
    };
    let anchors = Anchors::read(&Authored::keep(tree), AREA, Vec::new(), limits);
    let moved = |width: u8| {
        let span = Span {
            hud_width: Some(width),
            hud_height: None,
        };
        // A screen of the grid's own shape.
        let margins = span.margins(limits, Space::PSP, (960.0, 544.0));
        let out = anchors.reflow(&layout, AREA, margins, false);
        let text = out.labels.iter().find(|l| l.name == "TimeDiffText");
        [
            text.expect("the gap").x - 20.0,
            out.sprite("Other").expect("Other").rect[0] - 10.0,
        ]
    };
    let [gap, other] = moved(96);
    assert!((gap - other).abs() < 1.0e-3, "{gap} {other}");
    let held = 0.03 * AREA[2];
    for width in [94, 80, 70] {
        assert!(
            (moved(width)[0] - held).abs() < 1.0e-3,
            "{width}: {:?}",
            moved(width)
        );
    }
    assert!(moved(70)[1] > held * 4.0, "{:?}", moved(70));
}
