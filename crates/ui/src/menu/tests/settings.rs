//! A page drawn the way the original's settings screen draws it: the rules,
//! the columns, the step arrows and the pointer regions that follow them.
//!
//! The fixture is the shape of Pulse's `Single Player` screen, three rows of
//! it; the disc-backed numbers are `crates/game/tests/pulse_settings_ground_truth.rs`.

use super::*;

use super::blocks::sprites;
use crate::frontend::Placed;
use crate::menu::frame::settings::Layout;
use crate::menu::pointer::{self, Part};

const SCREEN: &str = r#"
<Screen name="Single Player">
<LeftLayer>
<item OffsetX="50" OffsetY="33">
<Image><Values x="0" y="0" width="190" height="1" U="505" V="1" TxtrWidth="1" TxtrHeight="1" Color1="0x00ffffff" Color2="0x00ffffff" Color3="0xffffffff" Color4="0xffffffff" src="sheet.mip"></Values></Image>
<Image><Values x="190" y="0" width="190" height="1" U="505" V="1" TxtrWidth="1" TxtrHeight="1" Color1="0xffffffff" Color2="0xffffffff" Color3="0x00ffffff" Color4="0x00ffffff" src="sheet.mip"></Values></Image>
<Image><Values x="0" y="23" width="190" height="1" U="505" V="1" TxtrWidth="1" TxtrHeight="1" Color1="0x00ffffff" Color2="0x00ffffff" Color3="0xffffffff" Color4="0xffffffff" src="sheet.mip"></Values></Image>
</item>
<Text><Values idstring="A" font="small" x="50" y="35"></Values></Text>
<List name="A"><Values font="small" x="250" y="35"></Values><Entry idstring="X"></Entry></List>
<List name="B"><Values font="small" x="250" y="58"></Values><Entry idstring="X"></Entry></List>
</LeftLayer>
</Screen>"#;

fn spec() -> oag_title::MenuSettings {
    oag_pulse::FRONT_END
        .menu
        .and_then(|skin| skin.settings)
        .expect("Pulse's skin names a settings screen")
}

fn layout() -> Layout {
    let sheet = (
        spec().sheet.to_string(),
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
    Layout::read(SCREEN, &Default::default(), spec(), &[sheet]).expect("the fixture reads")
}

fn race_menu() -> Menu {
    Menu::new(
        Definition::parse(
            r#"
            toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/menu.tosd", version = "1.0.0" }
            root = "race"
            [[page]]
            id = "race"
            title = "RACE"
            [[page.entry]]
            kind = "choice"
            label = "MODE"
            setting = "race.mode"
            values = ["a", "b"]
            [[page.entry]]
            kind = "choice"
            label = "CLASS"
            setting = "race.class"
            values = ["a", "b"]
            [[page.entry]]
            kind = "action"
            label = "START"
            action = "launch_race"
            "#,
            &crate::language::StringTable::default(),
        )
        .expect("the fixture parses"),
    )
}

fn frame() -> Frame {
    Frame {
        settings: Some(layout()),
        ..Frame::default()
    }
}

fn draw(menu: &Menu, frame: &Frame) -> Vec<Draw> {
    draw_list(menu, &skin(), &no_bindings, &measure, None, frame, false).flatten()
}

#[test]
fn the_numbers_are_the_screens_own() {
    let layout = layout();
    assert_eq!(
        (layout.label_x, layout.value_x, layout.first_y, layout.pitch),
        (50.0, 250.0, 35.0, 23.0)
    );
    assert_eq!(layout.rules.len(), 3, "every <Image> in the <item>");
    assert!(
        matches!(layout.rules[0], Draw::GradientFill { rect, .. } if rect == [50.0, 33.0, 190.0, 1.0]),
        "the item's offset is folded in: {:?}",
        layout.rules[0]
    );
    assert!((layout.band_offset() + 2.0).abs() < f32::EPSILON);
}

/// The authored lines under rows a short page has not are left out.
#[test]
fn a_page_shorter_than_the_screen_draws_no_lines_below_its_last_row() {
    let mut frame = frame();
    let layout = frame.settings.as_mut().expect("the fixture's layout");
    let line = layout.rules[2].clone();
    for row in 2..6 {
        let mut line = line.clone();
        if let Draw::GradientFill { rect, .. } = &mut line {
            rect[1] = 33.0 + 23.0 * row as f32;
        }
        layout.rules.push(line);
    }
    let lowest = draw(&race_menu(), &frame)
        .iter()
        .filter_map(|draw| match draw {
            Draw::GradientFill { rect, .. } => Some(rect[1]),
            _ => None,
        })
        .reduce(f32::max);
    assert_eq!(lowest, Some(33.0 + 3.0 * 23.0), "the line under START");
}

#[test]
fn a_page_in_the_list_draws_rules_columns_and_arrows() {
    let menu = race_menu();
    let list = draw(&menu, &frame());

    assert_eq!(
        list.iter()
            .filter(|d| matches!(d, Draw::GradientFill { .. }))
            .count(),
        7,
        "the screen's rules plus extended rules for all 3 rows"
    );
    let label = list.iter().find_map(|d| match d {
        Draw::FacedText {
            role, x, y, text, ..
        } if text == "MODE" => Some((*role, *x, *y)),
        _ => None,
    });
    assert_eq!(
        label,
        Some(("Title", 50.0, 35.0)),
        "the label column, in the title's face"
    );
    let value = list.iter().find_map(|d| match d {
        Draw::FacedText { x, y, text, .. } if text.eq_ignore_ascii_case("a") => Some((*x, *y)),
        _ => None,
    });
    assert_eq!(value, Some((250.0, 35.0)), "the value column, left aligned");

    // Two plain arrows on each stepping row, and the halo pair under the
    // focused one's; the action row has none.
    let sprites = sprites(&list);
    let plain = |u: f32| {
        sprites
            .iter()
            .filter(|(_, uv)| uv[0] == u && uv[2] == 9.0)
            .count()
    };
    assert_eq!((plain(289.0), plain(314.0)), (2, 2));
    let halo = sprites.iter().filter(|(_, uv)| uv[2] == 20.0).count();
    assert_eq!(halo, 2, "the focused row's arrows glow, no other row's");
}

/// The focused value of a settings page blooms (Pulse's glow stamp rides its glyphs), and a value the row cannot use
/// (dimmed, with its reason) does not.
#[test]
fn only_a_usable_focused_value_blooms() {
    let definition = Definition::parse(
        r#"
        toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/menu.tosd", version = "1.0.0" }
        root = "race"
        [[page]]
        id = "race"
        title = "RACE"
        [[page.entry]]
        kind = "choice"
        label = "TRACK"
        setting = "race.track"
        values_from = "tracks"
        "#,
        &crate::language::StringTable::default(),
    )
    .expect("parses");
    let mut menu = Menu::new(definition);
    menu.supply(
        ValueSource::Tracks,
        &[
            Choice::labelled("good", "GOOD"),
            Choice::labelled("bad", "BAD").unusable("no lap loop"),
        ],
    );
    let glow_text = |menu: &Menu| {
        draw(menu, &frame())
            .iter()
            .filter(|d| matches!(d, Draw::GlowText { .. }))
            .count()
    };
    assert_eq!(glow_text(&menu), 1, "the focused, usable value blooms");
    press(&mut menu, &[Button::Right]);
    assert_eq!(
        glow_text(&menu),
        0,
        "an unavailable value is dimmed and does not bloom"
    );
}

#[test]
fn dropping_the_layout_gives_back_the_plain_column() {
    let menu = race_menu();
    let list = draw(&menu, &Frame::default());
    assert!(list.iter().all(|d| !matches!(d, Draw::GradientFill { .. })));
    assert!(sprites(&list).is_empty());
}

#[test]
fn a_page_outside_the_list_is_untouched() {
    let mut menu = Menu::new(fixture());
    press(&mut menu, &[Button::Cross]);
    let list = draw(&menu, &frame());
    assert!(list.iter().all(|d| !matches!(d, Draw::GradientFill { .. })));
}

#[test]
fn the_pointer_follows_the_new_rows_and_the_arrows_step() {
    let menu = race_menu();
    let regions = pointer::regions(&menu, &skin(), &frame(), &measure);
    let layout = layout();
    // Row 1's band: from its rule to the next, 23 high.
    let second = regions
        .iter()
        .find(|r| r.row == 1 && r.part == Part::Row)
        .expect("a region per row");
    assert_eq!(second.rect[1], 58.0 - 2.0);
    assert_eq!(second.rect[3], 23.0);
    // The arrows are regions of their own, on the rows that step.
    let [left, right] = layout.arrow_rects(35.0);
    let at = |rect: [f32; 4]| (rect[0] + 1.0, 40.0);
    assert_eq!(
        hit(&regions, at(left)).map(|r| (r.row, r.part)),
        Some((0, Part::StepBack))
    );
    assert_eq!(
        hit(&regions, at(right)).map(|r| (r.row, r.part)),
        Some((0, Part::StepForward))
    );
    assert!(
        !regions.iter().any(|r| r.row == 2 && r.part != Part::Row),
        "START has nothing to step"
    );
}

use crate::menu::pointer::hit;

/// The help line of a settings page goes under its rows, which are too close for
/// [`oag_title::HelpText::offset_y`], and wraps between the margins.
#[test]
fn the_help_line_goes_under_the_rows() {
    let menu = Menu::new(
        Definition::parse(
            r#"
            toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/menu.tosd", version = "1.0.0" }
            root = "race"
            [[page]]
            id = "race"
            title = "RACE"
            [[page.entry]]
            kind = "choice"
            label = "MODE"
            setting = "race.mode"
            values = ["a", "b"]
            subtitle = "what the mode is"
            [[page.entry]]
            kind = "choice"
            label = "CLASS"
            setting = "race.class"
            values = ["a", "b"]
            "#,
            &crate::language::StringTable::default(),
        )
        .expect("the fixture parses"),
    );
    let help = |list: Vec<Draw>| {
        list.into_iter().find_map(|d| match d {
            Draw::FacedText {
                y,
                wrap_width,
                text,
                ..
            } if text == "what the mode is" => Some((y, wrap_width)),
            _ => None,
        })
    };
    let below_the_rows = 35.0 + 2.0 * 23.0 + skin().message_gap();
    assert_eq!(
        help(draw(&menu, &frame())),
        Some((below_the_rows, Some(480.0 - 2.0 * 50.0)))
    );
}
