use oag_display::space::Space;
use oag_tables::fexml::parse;

use super::*;

const AREA: [f32; 4] = [0.0, 0.0, 480.0, 272.0];

fn image(name: &str, y: i32, height: i32) -> String {
    format!(
        r#"<Image name="{name}"><Values x="10" y="{y}" width="20" height="{height}" Src="a.mip"/></Image>"#
    )
}

fn read(body: &str) -> (Layout, Anchors) {
    let tree = parse(&format!("<Screen>{body}</Screen>"));
    let layout = Layout::from_tree(&tree);
    let anchors = Anchors::read(&Authored::keep(tree), AREA, Vec::new());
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
    let anchors = Anchors::read(&Authored::keep(tree), AREA, vec!["Prox"]);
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
    let (_, whole) = read(&image("Box", 4, 8));
    let (layout, mut split) = read(&image("Box", 120, 8));
    assert_eq!(edge(&layout, &split, "Box"), Edge::Middle);
    split.inherit(&whole);
    assert_eq!(edge(&layout, &split, "Box"), Edge::Top);
}
