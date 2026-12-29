//! What the value marquee is asserted to do.
//!
//! Its own file under the inline-test rule in `scripts/check-file-size.py`;
//! a move, with no change to a single assertion. `use super::*` still reaches
//! every private item, so every test keeps the path it had.

use super::*;

fn measure(text: &str) -> f32 {
    text.chars().count() as f32 * 6.0
}

fn fixture(value: &str) -> Menu {
    let definition = oag_ui::menu::Definition::parse(
        &format!(
            r#"
        toml-schema = {{ location = "https://openantigrav.pages.dev/mods/schemas/v1/menu.tosd", version = "1.0.0" }}
        root = "main"
        [[page]]
        id = "main"
        [[page.entry]]
        kind = "choice"
        label = "RENDERER"
        setting = "graphics.renderer"
        values = ["{value}"]
        "#
        ),
        &oag_ui::language::StringTable::default(),
    )
    .expect("parse");
    Menu::new(definition)
}

fn skin() -> Skin {
    Skin::new(
        oag_pulse::FRONT_END.menu.unwrap(),
        oag_display::space::Space::PSP,
        22.0,
    )
}

/// Two rows, cursor on the first: `RENDERER` (the second) overflows
/// while nothing has it focused - the case the machine this was written
/// on hit, where the cursor sits on a nearer row while the adapter
/// name's own row stays broken.
fn unfocused_fixture(value: &str) -> Menu {
    let definition = oag_ui::menu::Definition::parse(
        &format!(
            r#"
        toml-schema = {{ location = "https://openantigrav.pages.dev/mods/schemas/v1/menu.tosd", version = "1.0.0" }}
        root = "main"
        [[page]]
        id = "main"
        [[page.entry]]
        kind = "choice"
        label = "FILTERING"
        setting = "graphics.filtering"
        values = ["off"]
        [[page.entry]]
        kind = "choice"
        label = "RENDERER"
        setting = "graphics.renderer"
        values = ["{value}"]
        "#
        ),
        &oag_ui::language::StringTable::default(),
    )
    .expect("parse");
    Menu::new(definition)
}

#[test]
fn a_row_that_fits_is_left_exactly_as_drawn() {
    let menu = fixture("off");
    let before = oag_ui::menu::draw_list(
        &menu,
        &skin(),
        &|_| Vec::new(),
        &measure,
        None,
        &oag_ui::menu::Frame::default(),
        false,
    )
    .flatten();
    let (after, clip) = apply(before.clone(), &menu, &skin(), &measure, 5.0);
    assert_eq!(before, after);
    assert!(
        clip.is_empty(),
        "nothing to scroll, so nothing to clip either"
    );
}

/// Wider than any room a row leaves it, whatever its label takes.
const LONG_VALUE: &str = "vulkan: a very generationally long laptop gpu name with a driver version, a device id and \
     more besides";

/// Where the value of the row labelled `label` may start: [`label_gap`] after the label.
fn room_start(list: &[Draw], skin: &Skin, label: &str) -> f32 {
    let (_, Draw::Text { x, scale, .. }) = label_of(list, label) else {
        panic!("a text")
    };
    x + measure(label) * scale + label_gap(skin)
}

/// The row this test names is exactly the one the machine's own real
/// adapter name broke: 200 pixels does not fit `vulkan: llvmpipe (LLVM
/// 22.1.8, 256 bits) (cpu)`-length strings, which is the whole reason
/// this module exists.
#[test]
fn an_overflowing_row_slides_and_reports_where_to_clip() {
    let long = LONG_VALUE;
    let menu = fixture(long);
    let before = oag_ui::menu::draw_list(
        &menu,
        &skin(),
        &|_| Vec::new(),
        &measure,
        None,
        &oag_ui::menu::Frame::default(),
        false,
    )
    .flatten();
    let (after, clip) = apply(before.clone(), &menu, &skin(), &measure, 5.0);
    assert_ne!(before, after, "an overflowing value has to move");
    let Some(&(_, left, right)) = clip.first() else {
        panic!("an overflowing value needs a clip window");
    };
    assert!((left - room_start(&before, &skin(), "RENDERER")).abs() < 0.01);
    assert!((right - skin().value_right()).abs() < f32::EPSILON);
}

/// The clip names a draw by index, so a page drawn inside a **frame** has
/// to name the same one.
///
/// The frame's clear and marks go in front of everything in the flattened
/// list, which shifts every index in it. That is safe because the index is
/// computed over the list this returns rather than over some earlier one -
/// and "safe because of how it happens to be written" is exactly the kind of
/// thing that stops being true silently, so it is pinned. Wipeout HD is the
/// only title with a frame today, and every other test in this module passes
/// an empty one.
#[test]
fn a_framed_page_still_clips_the_value_and_not_the_frame() {
    let long = LONG_VALUE;
    let menu = fixture(long);
    let framed = oag_ui::menu::Frame {
        film: None,
        clear: Some(Draw::Fill {
            rect: [0.0, 0.0, 480.0, 272.0],
            color: [0.0, 0.0, 0.0, 1.0],
        }),
        marks: vec![Draw::Sprite {
            rect: [10.0, 10.0, 100.0, 8.0],
            uv: [0.0, 0.0, 8.0, 8.0],
            color: [1.0, 1.0, 1.0, 1.0],
        }],
        floor: None,
        ink: Some([1.0, 1.0, 1.0, 1.0]),
        blocks: None,
        tab_selected: None,
        settings: None,
        select_arrow: None,
        scroll_arrows: [None, None],
        music_list: None,
        heading_scales: Vec::new(),
    };
    let before = oag_ui::menu::draw_list(
        &menu,
        &skin(),
        &|_| Vec::new(),
        &measure,
        None,
        &framed,
        false,
    )
    .flatten();
    let (after, clip) = apply(before, &menu, &skin(), &measure, 5.0);
    let Some(&(index, _, _)) = clip.first() else {
        panic!("an overflowing value needs a clip window");
    };
    assert!(
        matches!(&after[index], Draw::Text { text, .. } if text.contains("vulkan")),
        "the clip names the value, not a mark: {:?}",
        after[index]
    );
}

/// The bug this whole module exists to fix: a long adapter name buries
/// its own label whether or not the cursor happens to be sitting on that
/// row. An unfocused overflowing row gets no motion, but it must still
/// stop covering its label.
#[test]
fn an_unfocused_overflowing_row_is_still_clipped_though_not_scrolled() {
    let long = LONG_VALUE;
    let menu = unfocused_fixture(long);
    assert_eq!(menu.selected(), 0, "FILTERING, not RENDERER, is focused");
    let before = oag_ui::menu::draw_list(
        &menu,
        &skin(),
        &|_| Vec::new(),
        &measure,
        None,
        &oag_ui::menu::Frame::default(),
        false,
    )
    .flatten();
    let (after, clip) = apply(before.clone(), &menu, &skin(), &measure, 5.0);
    assert_ne!(
        before, after,
        "RENDERER's value still has to stop overflowing"
    );
    // At rest it shows its end, clipped from the column's start, as the scrolled row ends.
    let [(index, left, right)] = clip[..] else {
        panic!("one clip, for the value: {clip:?}");
    };
    let Draw::Text {
        x,
        text,
        scale,
        align,
        ..
    } = &after[index]
    else {
        panic!("the clip names the value");
    };
    assert_eq!(*align, Align::Left);
    assert_eq!(text, long, "whole, so the cut edge has something to fade");
    assert!(
        (x + measure(text) * scale - right).abs() < 1e-3,
        "ends at the column"
    );
    assert!(*x < left, "and starts before it");
    let room = room_start(&after, &skin(), "RENDERER");
    assert!(left >= room - 1e-3, "{left} {room}");
}

/// [`Timer`] starts at zero and only resets when the identity it is
/// handed actually changes.
#[test]
fn the_timer_keeps_running_while_focus_is_unchanged() {
    let mut timer = Timer::default();
    let key = Some(("graphics".to_string(), 2, "vulkan: a gpu".to_string()));
    timer.tick(0.5, key.clone());
    timer.tick(0.5, key);
    assert!((timer.elapsed() - 1.0).abs() < f32::EPSILON);
}

#[test]
fn changing_the_value_under_an_unmoved_cursor_resets_the_timer() {
    let mut timer = Timer::default();
    timer.tick(
        0.5,
        Some(("graphics".to_string(), 2, "vulkan: a gpu".to_string())),
    );
    timer.tick(
        0.5,
        Some(("graphics".to_string(), 2, "vulkan: another gpu".to_string())),
    );
    assert_eq!(
        timer.elapsed(),
        0.5,
        "a new value is a fresh row to read, timed from this tick rather than \
         carrying the old row's clock forward"
    );
}

fn settings_layout() -> oag_ui::menu::SettingsLayout {
    use oag_ui::frontend::Placed;
    use oag_ui::menu::SettingsLayout;

    let spec = oag_pulse::FRONT_END
        .menu
        .and_then(|s| s.settings)
        .expect("Pulse settings spec");
    let screen = r#"
        <Screen name="Single Player">
        <LeftLayer>
        <Text><Values idstring="A" font="small" x="50" y="35"></Values></Text>
        <List name="A"><Values font="small" x="250" y="35"></Values><Entry idstring="X"></Entry></List>
        <List name="B"><Values font="small" x="250" y="58"></Values><Entry idstring="X"></Entry></List>
        </LeftLayer>
        </Screen>"#;
    let sheet = (
        spec.sheet.to_string(),
        Placed {
            x: 0,
            y: 0,
            width: 512,
            height: 128,
            quad_extent: None,
            quad_centre: None,
            blend: None,
            scale: [1.0, 1.0],
        },
    );
    SettingsLayout::read(screen, &Default::default(), spec, &[sheet]).unwrap()
}

#[test]
fn settings_layout_clips_overflowing_labels_and_marquees_focused_one() {
    use oag_ui::menu::Frame;

    let layout = settings_layout();
    let frame = Frame {
        settings: Some(layout.clone()),
        ..Frame::default()
    };
    let definition = oag_ui::menu::Definition::parse(
        r#"
        toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/menu.tosd", version = "1.0.0" }
        root = "graphics_advanced"
        [[page]]
        id = "graphics_advanced"
        [[page.entry]]
        kind = "choice"
        label = "SCREEN FILTER STRENGTH AND MORE"
        setting = "graphics.filter"
        values = ["off"]
        [[page.entry]]
        kind = "choice"
        label = "ANISOTROPIC FILTERING AND MORE"
        setting = "graphics.af"
        values = ["16x"]
        "#,
        &oag_ui::language::StringTable::default(),
    )
    .unwrap();
    let menu = Menu::new(definition);
    let list = oag_ui::menu::draw_list(
        &menu,
        &skin(),
        &|_| Vec::new(),
        &measure,
        None,
        &frame,
        false,
    )
    .flatten();
    let (after, clips) = apply_settings(
        list,
        &menu,
        &skin(),
        &layout,
        &|_, text| text.chars().count() as f32 * 8.0,
        1.5,
    );
    assert_eq!(clips.len(), 2, "both overflowing labels are clipped");
    let faced = |_: Option<&str>, text: &str| text.chars().count() as f32 * 8.0;
    let drawn = oag_ui::menu::draw_list(
        &menu,
        &skin(),
        &|_| Vec::new(),
        &measure,
        None,
        &frame,
        false,
    )
    .flatten();
    let (_, dispatched) = apply_page(drawn, &menu, &skin(), &frame, &faced, &measure, 1.5);
    assert_eq!(
        dispatched, clips,
        "a settings page goes to the settings marquee"
    );
    for &(_, left, right) in &clips {
        assert_eq!(left, 50.0);
        assert_eq!(right, 222.0);
    }
    let focused_x = after
        .iter()
        .find_map(|d| match d {
            Draw::FacedText { x, text, .. } if text == "SCREEN FILTER STRENGTH AND MORE" => {
                Some(*x)
            }
            _ => None,
        })
        .unwrap();
    let unfocused_x = after
        .iter()
        .find_map(|d| match d {
            Draw::FacedText { x, text, .. } if text == "ANISOTROPIC FILTERING AND MORE" => Some(*x),
            _ => None,
        })
        .unwrap();
    assert!(focused_x < 50.0, "focused overflowing label scrolls left");
    assert_eq!(unfocused_x, 50.0, "unfocused overflowing label stays still");
}

/// A row with no arrows gives its label the room up to the value, or the whole column with no
/// value; a line drawn between rows is no label and is left alone.
#[test]
fn a_settings_label_stops_where_its_own_row_draws_something() {
    let layout = settings_layout();
    let menu = labelled_in("graphics_advanced", &[("ONE", "ON"), ("TWO", "ON")]);
    let skin = skin();
    let text = |x: f32, y: f32| {
        Draw::in_role(
            Some("Title"),
            x,
            y,
            1.0,
            [1.0; 4],
            Align::Left,
            LONG_LABEL.to_string(),
        )
    };
    let (first, second) = (layout.first_y, layout.first_y + layout.pitch);
    let list = vec![
        text(layout.label_x, first),
        text(layout.label_x, second),
        text(layout.value_x, second),
        text(layout.label_x, first + layout.pitch * 0.5),
    ];
    let measure = |_: Option<&str>, t: &str| t.chars().count() as f32 * 8.0;
    let (after, clips) = apply_settings(list.clone(), &menu, &skin, &layout, &measure, 2.0);
    let right_of = |at: usize| clips.iter().find(|c| c.0 == at).map(|c| c.2);
    assert_eq!(
        right_of(0),
        Some(222.0),
        "a stepping row stops at its arrows"
    );
    assert_eq!(right_of(3), None, "a line between rows is not a label");
    assert_eq!(after[3], list[3]);

    let bare = vec![text(layout.label_x, first)];
    let action = Menu::new(
        oag_ui::menu::Definition::parse(
            r#"
        toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/menu.tosd", version = "1.0.0" }
        root = "main"
        [[page]]
        id = "main"
        [[page.entry]]
        kind = "action"
        label = "BACK"
        action = "quit"
        "#,
            &oag_ui::language::StringTable::default(),
        )
        .expect("parse"),
    );
    let (_, clips) = apply_settings(bare, &action, &skin, &layout, &measure, 2.0);
    assert_eq!(
        clips.first().map(|c| c.2),
        Some(skin.value_right()),
        "no value and no arrows: the whole column"
    );
}

fn labelled(rows: &[(&str, &str)]) -> Menu {
    labelled_in("main", rows)
}

fn labelled_in(page: &str, rows: &[(&str, &str)]) -> Menu {
    let entries: String = rows
        .iter()
        .map(|(label, value)| {
            format!(
                r#"
        [[page.entry]]
        kind = "choice"
        label = "{label}"
        setting = "graphics.renderer"
        values = ["{value}"]
        "#
            )
        })
        .collect();
    let definition = oag_ui::menu::Definition::parse(
        &format!(
            r#"
        toml-schema = {{ location = "https://openantigrav.pages.dev/mods/schemas/v1/menu.tosd", version = "1.0.0" }}
        root = "{page}"
        [[page]]
        id = "{page}"
        {entries}
        "#
        ),
        &oag_ui::language::StringTable::default(),
    )
    .expect("parse");
    Menu::new(definition)
}

fn drawn(menu: &Menu, skin: &Skin) -> Vec<Draw> {
    oag_ui::menu::draw_list(
        menu,
        skin,
        &|_| Vec::new(),
        &measure,
        None,
        &oag_ui::menu::Frame::default(),
        false,
    )
    .flatten()
}

fn label_of<'a>(list: &'a [Draw], text: &str) -> (usize, &'a Draw) {
    list.iter()
        .enumerate()
        .find(
            |(_, draw)| matches!(draw, Draw::Text { text: t, align: Align::Left, .. } if t == text),
        )
        .expect("the label is drawn")
}

const LONG_LABEL: &str = "AN EXTREMELY LONG COMMUNITY MOD NAME THAT CANNOT POSSIBLY FIT";

/// The selected row's label, too wide for the room between the margin and its value, slides
/// left as time passes and is clipped to that room; at time zero it rests at the margin.
#[test]
fn a_selected_label_too_wide_for_its_room_scrolls_inside_a_clip() {
    let menu = labelled(&[(LONG_LABEL, "ON")]);
    let skin = skin();
    let before = drawn(&menu, &skin);
    let (_, Draw::Text { x: margin, .. }) = label_of(&before, LONG_LABEL) else {
        panic!("a text")
    };
    let (rest, rest_clips) = apply(before.clone(), &menu, &skin, &measure, 0.0);
    let (moved, clips) = apply(before.clone(), &menu, &skin, &measure, 2.0);
    let (at, Draw::Text { x: rest_x, .. }) = label_of(&rest, LONG_LABEL) else {
        panic!("a text")
    };
    let (_, Draw::Text { x: moved_x, .. }) = label_of(&moved, LONG_LABEL) else {
        panic!("a text")
    };
    assert_eq!(rest_x, margin, "at rest the label starts at the margin");
    assert!(moved_x < margin, "two seconds in, the label has slid left");
    let &(clip_at, left, right) = clips.first().expect("a scrolling label is clipped");
    assert_eq!(clip_at, at, "the clip names the label's own draw");
    assert_eq!(rest_clips.first().map(|c| c.0), Some(at));
    assert_eq!(left, *margin);
    assert!(
        right < skin.value_right(),
        "the room ends before the value ({right} against {})",
        skin.value_right()
    );
}

/// A label the room holds is drawn as `menu::draw_list` drew it; a too-wide label on a row
/// the cursor is not on stays where it was drawn but is clipped short of its value.
#[test]
fn a_label_that_fits_is_left_and_an_unselected_long_one_is_clipped_still() {
    let skin = skin();
    let menu = labelled(&[("RENDERER", "ON")]);
    let before = drawn(&menu, &skin);
    let (after, clips) = apply(before.clone(), &menu, &skin, &measure, 5.0);
    assert_eq!(before, after);
    assert!(clips.is_empty());

    let menu = labelled(&[("SHORT", "ON"), (LONG_LABEL, "ON")]);
    assert_eq!(menu.selected(), 0);
    let before = drawn(&menu, &skin);
    let (after, clips) = apply(before.clone(), &menu, &skin, &measure, 5.0);
    assert_eq!(before, after, "a long label nobody selected does not move");
    let (at, Draw::Text { x: margin, .. }) = label_of(&after, LONG_LABEL) else {
        panic!("a text")
    };
    let &(clip_at, left, right) = clips.first().expect("the long label is clipped");
    assert_eq!((clip_at, left), (at, *margin));
    assert!(right < skin.value_right(), "it stops before its value");
}

/// The label's room stops short of its own value: a longer value leaves less of it, and a
/// row with no value gets the whole column.
#[test]
fn a_label_stops_short_of_its_value() {
    let skin = skin();
    let room = |value: &str| {
        let menu = labelled(&[(LONG_LABEL, value)]);
        let (_, clips) = apply(drawn(&menu, &skin), &menu, &skin, &measure, 2.0);
        clips.first().expect("clipped").2
    };
    assert!(room("ALWAYS ON") < room("ON"));
}

/// Wipeout HD's rows are boxes drawn another way: a label there is never slid by this
/// module, whatever its width.
#[test]
fn a_skin_with_row_blocks_keeps_its_labels() {
    let skin = Skin::new(
        oag_hd::frontend::FRONT_END.menu.unwrap(),
        oag_display::space::Space::PSP,
        22.0,
    );
    assert!(skin.blocks().is_some(), "HD's skin carries row blocks");
    let menu = labelled(&[(LONG_LABEL, "ON")]);
    let before = drawn(&menu, &skin);
    let (after, _) = apply(before.clone(), &menu, &skin, &measure, 5.0);
    assert_eq!(before, after);
}

/// A value wider than [`MIN_WIDTH`] that the row still has room for, beside a short label, is
/// drawn as `menu::draw_list` drew it: nothing cut, slid or clipped, focused or not.
#[test]
fn a_value_that_fits_beside_its_label_is_drawn_whole() {
    let skin = skin();
    let value = "A VALUE WIDER THAN THE FLOOR OF 200";
    let menu = labelled(&[("ONE", value), ("TWO", value)]);
    let before = drawn(&menu, &skin);
    let width = before
        .iter()
        .find_map(|draw| match draw {
            Draw::Text { text, scale, .. } if text == value => Some(measure(text) * scale),
            _ => None,
        })
        .expect("the value is drawn");
    assert!(
        width > MIN_WIDTH,
        "{width}: the fixture must pass the floor"
    );
    let (after, clips) = apply(before.clone(), &menu, &skin, &measure, 5.0);
    assert_eq!(before, after);
    assert!(clips.is_empty(), "{clips:?}");
}

/// Beside a long label the value keeps [`MIN_WIDTH`] and the label gives way.
#[test]
fn a_long_label_leaves_its_value_the_floor() {
    let skin = skin();
    let menu = labelled(&[(LONG_LABEL, LONG_VALUE)]);
    let (_, clips) = apply(drawn(&menu, &skin), &menu, &skin, &measure, 2.0);
    let &(_, left, right) = clips.first().expect("the value is clipped");
    assert!((right - left - MIN_WIDTH).abs() < 0.01);
    assert!((clips[1].2 - (left - label_gap(&skin))).abs() < 0.01);
}
