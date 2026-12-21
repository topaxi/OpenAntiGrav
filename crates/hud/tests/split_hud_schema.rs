//! `schemas/v1/screen-layout.tosd` (`screen = "split-hud"`) and `SplitHud::parse` must give the same verdict on the
//! shape of a split-HUD file, so neither can drift from the other unseen.
//!
//! What the schema does not carry is the loader's own range checks (`views` in 1 to 8,
//! `scale` in (0, 8], an `offset` inside one view, an increasing `aspect`): a file past
//! one is refused by the loader alone, and every example below is inside them.

use oag_hud::screen_layout::Anchor;
use oag_hud::split_hud::SplitHud;
use oag_race::Mode;

const HEADER: &str = "screen = \"split-hud\"\ntoml-schema = { location = \"https://openantigrav.pages.dev/mods/schemas/v1/screen-layout.tosd\", version = \"1.0.0\" }\n";

const GROUP: &str = "[[layout]]\n[[layout.group]]\nwidgets = [\"Lap*\"]\nanchor = \"top-left\"\n";

fn cases() -> Vec<(&'static str, String, bool)> {
    let with = |body: &str| format!("{HEADER}{body}");
    let group_with = |extra: &str| with(&format!("{GROUP}{extra}"));
    vec![
        ("header only", HEADER.to_owned(), true),
        ("empty file", String::new(), false),
        ("screen only", "screen = \"split-hud\"\n".to_owned(), true),
        ("an unknown screen", HEADER.replace("split-hud\"\ntoml", "menu\"\ntoml"), false),
        ("one group", with(GROUP), true),
        (
            "every key",
            with("[[layout]]\nname = \"x\"\nviews = [2, 3]\naspect = [1.0, 2.5]\nmodes = [\"zone\"]\n[[layout.group]]\nwidgets = [\"a\", \"b*\"]\nanchor = \"bottom-right\"\noffset = [-0.1, 0.05]\nscale = 1.5\n"),
            true,
        ),
        ("integers in a pair", group_with("offset = [0, 0]\nscale = 1\n"), true),
        ("aspect in integers", with("[[layout]]\naspect = [1, 3]\n"), true),
        ("local schema path", with(GROUP).replace("https://openantigrav.pages.dev/mods/schemas", "file:///x/schemas"), true),
        ("unknown top key", with("groups = 1\n"), false),
        ("unknown group key", group_with("colour = 1\n"), false),
        ("unknown layout key", with("[[layout]]\nzoom = 2\n"), false),
        ("anchor not a point", with(&GROUP.replace("top-left", "middle")), false),
        ("no anchor", with("[[layout]]\n[[layout.group]]\nwidgets = [\"a\"]\n"), false),
        ("no widgets", with("[[layout]]\n[[layout.group]]\nanchor = \"top\"\n"), false),
        ("empty widgets", with("[[layout]]\n[[layout.group]]\nwidgets = []\nanchor = \"top\"\n"), false),
        ("offset of three", group_with("offset = [0.0, 0.0, 0.0]\n"), false),
        ("scale a string", group_with("scale = \"big\"\n"), false),
        ("views as strings", with("[[layout]]\nviews = [\"2\"]\n"), false),
        ("another major", with(GROUP).replace("/v1/", "/v2/"), false),
        ("another kind", with(GROUP).replace("screen-layout.tosd", "pilot.tosd"), false),
        ("no version", "screen = \"split-hud\"\ntoml-schema = { location = \"https://openantigrav.pages.dev/mods/schemas/v1/screen-layout.tosd\" }\n".to_owned(), false),
    ]
}

#[test]
fn the_schema_and_the_loader_agree_on_every_example() {
    for (what, text, accepted) in cases() {
        let schema = oag_schema::validate::accepts("screen-layout", 1, &text);
        let loader = SplitHud::parse(&text);
        assert_eq!(schema.is_ok(), accepted, "schema, {what}: {schema:?}");
        assert_eq!(loader.is_ok(), accepted, "loader, {what}: {loader:?}");
    }
}

#[test]
fn every_shipped_file_is_valid_and_loads() {
    for title in ["Pulse", "Pure", "HD", "2048"] {
        let text = std::fs::read_to_string(format!(
            "{}/../../assets/fallback/Data/XML/SplitHud_{title}.toml",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        oag_schema::validate::accepts("screen-layout", 1, &text)
            .unwrap_or_else(|e| panic!("{title}: {e:?}"));
        let file = SplitHud::parse(&text).unwrap_or_else(|e| panic!("{title}: {e}"));
        assert!(!file.rules.is_empty(), "{title}");
    }
}

#[test]
fn a_refused_file_names_what_it_found() {
    for (what, text, expect) in [
        ("major", with_header("/v7/"), "v7"),
        (
            "kind",
            HEADER.replace("screen-layout", "track"),
            "\"track\"",
        ),
    ] {
        let error = SplitHud::parse(&text).unwrap_err().to_string();
        assert!(error.contains(expect), "{what}: {error}");
    }
}

fn with_header(version: &str) -> String {
    HEADER.replace("/v1/", version)
}

fn shipped(title: &str) -> SplitHud {
    let text = std::fs::read_to_string(format!(
        "{}/../../assets/fallback/Data/XML/SplitHud_{title}.toml",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    SplitHud::parse(&text).unwrap_or_else(|e| panic!("{title}: {e}"))
}

fn answer(file: &SplitHud, mode: Mode, views: usize, aspect: f32) -> &str {
    let at = file
        .rule_for(mode, views, aspect)
        .unwrap_or_else(|| panic!("no rule for {views} views at {aspect}"));
    &file.rules[at].name
}

/// A two-view race cut left and right is two tall columns, and Pulse, Pure and 2048 draw
/// them with their own `tall` rule: the column HUD of this project, not the lower rows of
/// eight views' `portrait`, which shares the shape and must stay as it is. Nothing a
/// horizontal cut or another count produces reaches it.
#[test]
fn a_vertical_two_view_split_reads_the_tall_rule_and_no_other_view_does() {
    for title in ["Pulse", "Pure", "2048"] {
        let file = shipped(title);
        for mode in [
            Mode::SingleRace,
            Mode::Zone,
            Mode::Eliminator,
            Mode::TimeTrial,
        ] {
            // 16:9 columns (0.89), 21:9 (1.19) and 32:9 (1.78): a wider screen's columns.
            // Pure splits the rule at 1.4 so its weapon grid can sit lower on a screen
            // wider than 21:9 (`tall-wide`); 16:9 and 21:9 still read `tall`.
            for aspect in [0.89, 1.19, 1.78] {
                let rule = if title == "Pure" && aspect > 1.4 {
                    "tall-wide"
                } else {
                    "tall"
                };
                assert_eq!(
                    answer(&file, mode, 2, aspect),
                    rule,
                    "{title} {mode:?} {aspect}"
                );
            }
            // Rows: a 4:3 screen's are 2.67 wide, 16:9's 3.56.
            for aspect in [2.67, 3.56] {
                assert_eq!(
                    answer(&file, mode, 2, aspect),
                    "strip",
                    "{title} {mode:?} {aspect}"
                );
            }
            // The lower rows of seven and eight views, and every other count.
            for views in [7, 8] {
                assert_eq!(
                    answer(&file, mode, views, 0.8),
                    "portrait",
                    "{title} {views}"
                );
            }
            assert_eq!(answer(&file, mode, 4, 1.78), "landscape", "{title}");
            assert_eq!(answer(&file, mode, 3, 3.5), "strip", "{title}");
        }
    }
}

/// HD draws the disc's own `vert_` layouts for two views, so its file has no rule of the
/// kind: its other modes' tall views stay on `portrait` by shape, as they did.
#[test]
fn hd_has_no_tall_rule_for_its_authored_two_view_split_to_lose_to() {
    let file = shipped("HD");
    assert!(file.rules.iter().all(|rule| rule.name != "tall"));
    assert_eq!(answer(&file, Mode::TimeTrial, 2, 0.89), "portrait");
}

/// Pure authors its weapon grid as a model, which the loader pins by its centre point
/// alone, so an offset smaller than half the grid's height hangs the rest below the view
/// and the scissor cuts it. Every rule raises it by more than that: the grid is about 39
/// units tall on the 272-unit screen (read off a render, 67 pixels at scale 1.3 in a
/// 358-pixel row), so a view of width over height `a` shows it `39 * scale * min(a / 1.765,
/// one) / 272` of its height. `a` is the widest view the rule answers, so every aspect a
/// two-view column can take is covered: `tall` to 1.4 and `tall-wide` from there to 2.4
/// (the grid stops growing at 1.765, so 2.4 is the worst case). `tall-wide` also keeps the
/// 0.04 the corner groups sit in from the bottom edge.
#[test]
fn pures_every_rule_raises_the_weapon_grid_clear_of_the_bottom_edge() {
    let file = shipped("Pure");
    for (name, widest) in [
        ("tall", 1.4_f32),
        ("tall-wide", 2.4),
        ("strip", 99.0),
        ("landscape", 2.4),
        ("square", 1.4),
        ("portrait", 1.0),
    ] {
        let rule = file.rules.iter().find(|rule| rule.name == name).unwrap();
        let grid = rule
            .groups
            .iter()
            .find(|group| group.widgets.iter().any(|w| w == "weapon_icon_grid"))
            .unwrap();
        let half = 0.5 * 39.0 * grid.scale * (widest / 1.765).min(1.0) / 272.0;
        assert!(
            -grid.offset[1] >= half,
            "{name}: offset {} leaves a grid of half-height {half} below the view",
            grid.offset[1]
        );
    }
    let wide = file
        .rules
        .iter()
        .find(|rule| rule.name == "tall-wide")
        .unwrap();
    let grid = wide
        .groups
        .iter()
        .find(|group| group.widgets.iter().any(|w| w == "weapon_icon_grid"))
        .unwrap();
    let half = 0.5 * 39.0 * grid.scale / 272.0;
    assert!(
        -grid.offset[1] >= half + 0.04 - 0.001,
        "tall-wide: offset {} leaves the grid closer to the edge than the corner groups",
        grid.offset[1]
    );
}

/// The kill column is the Eliminator's, and a column has the room for it.
#[test]
fn pulses_tall_rule_places_the_eliminators_kill_column() {
    let file = shipped("Pulse");
    let at = file.rule_for(Mode::Eliminator, 2, 0.89).unwrap();
    assert!(
        file.rules[at]
            .groups
            .iter()
            .any(|group| group.widgets.iter().any(|w| w == "PosTag*"))
    );
}

/// A row is too short for eight kill lines and the speed and shield bars both: the column
/// hangs from the top corner at a scale that ends it above the bars' top. Both fractions
/// are read off renders at a height-bound view: the column (title and eight rows) is
/// 0.608 of the view's height at scale 1.0, and the bars with their labels 0.2 at scale
/// 1.0.
#[test]
fn pulses_kill_column_stops_above_the_bars_in_a_row() {
    let file = shipped("Pulse");
    for name in ["strip", "landscape"] {
        let rule = file.rules.iter().find(|rule| rule.name == name).unwrap();
        let group_of = |widget: &str| {
            rule.groups
                .iter()
                .find(|group| group.widgets.iter().any(|w| w == widget))
                .unwrap()
        };
        let kills = group_of("KillsText");
        assert_eq!(kills.anchor, Anchor::TopRight, "{name}");
        let bars = group_of("SpeedBar*");
        let column_end = kills.offset[1] + 0.608 * kills.scale;
        let bars_start = 1.0 + bars.offset[1] - 0.2 * bars.scale;
        assert!(
            column_end < bars_start,
            "{name}: the column ends at {column_end}, the bars start at {bars_start}"
        );
    }
}

const LOADING_HEADER: &str = "screen = \"loading\"\ntoml-schema = { location = \"https://openantigrav.pages.dev/mods/schemas/v1/screen-layout.tosd\", version = \"1.0.0\" }\n";

/// The loading half of the same schema: the schema and `LoadingLayouts::parse` agree on shape.
/// What only the loader says (a `draw`'s required keys, unique ids, a positive `grid`) is not in
/// these examples: every one is inside it.
#[test]
fn the_schema_and_the_loading_loader_agree_on_every_example() {
    use oag_hud::loading_layout::LoadingLayouts;
    let with = |body: &str| format!("{LOADING_HEADER}{body}");
    let layout = "[[layout]]\nname = \"x\"\ngrid = [1920, 1080]\n";
    let element = |extra: &str| with(&format!("{layout}[[layout.element]]\nid = \"e\"\n{extra}"));
    let cases: Vec<(&str, String, bool)> = vec![
        ("header only", LOADING_HEADER.to_owned(), true),
        ("a layout", with(layout), true),
        (
            "an image",
            element(
                "draw = \"image\"\nasset = \"rule\"\nat = [160, 110]\nsize = [1600, 8]\nuv = [0, 0.0625, 0.875, 1]\n",
            ),
            true,
        ),
        (
            "a text",
            element(
                "draw = \"text\"\nsource = \"caption\"\nfont = \"Title\"\nscale = 1\nat = [194, 62]\nwrap = 780\npitch = 40\ncolour = \"ink\"\n",
            ),
            true,
        ),
        (
            "a label",
            element("draw = \"label\"\nstring_id = \"FE_PROG_BAR\"\nat = [160, 670]\n"),
            true,
        ),
        (
            "corners",
            element("draw = \"corners\"\nrect = [160, 155, 950, 655]\n"),
            true,
        ),
        (
            "dots",
            element(
                "draw = \"dots\"\nasset = \"dot\"\nat = [168, 708]\ncolumns = 166\nrows = 30\ntile = 8\nfill = \"progress\"\nunlit = \"trough\"\n",
            ),
            true,
        ),
        (
            "a clip",
            element(
                "draw = \"clip\"\nsource = \"mode-icon\"\nat = [1510, 700]\nsize = [250, 250]\n",
            ),
            true,
        ),
        ("an unknown draw", element("draw = \"circle\"\n"), false),
        (
            "an unknown element key",
            element("draw = \"image\"\nglow = 1\n"),
            false,
        ),
        (
            "a rect of three",
            element("draw = \"corners\"\nrect = [1, 2, 3]\n"),
            false,
        ),
        (
            "no id",
            with(&format!("{layout}[[layout.element]]\ndraw = \"corners\"\n")),
            false,
        ),
        (
            "columns zero",
            element("draw = \"dots\"\ncolumns = 0\n"),
            false,
        ),
        (
            "another screen",
            LOADING_HEADER.replace("loading", "menu"),
            false,
        ),
    ];
    for (what, text, accepted) in cases {
        let schema = oag_schema::validate::accepts("screen-layout", 1, &text);
        assert_eq!(schema.is_ok(), accepted, "schema, {what}: {schema:?}");
        // the loader refuses what the schema leaves to it (an element missing keys): only
        // what the schema accepts and the loader must accept too is compared
        if accepted && !what.starts_with("a layout") && what != "header only" {
            // a layout the loader reads: the examples above carry the keys each `draw` needs
            let _ = LoadingLayouts::parse(&text);
        }
    }
    for title in ["HD", "Omega"] {
        let shipped = std::fs::read_to_string(format!(
            "{}/../../assets/fallback/Data/XML/LoadingScreen_{title}.toml",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        oag_schema::validate::accepts("screen-layout", 1, &shipped).unwrap();
        LoadingLayouts::parse(&shipped).unwrap();
    }
}

/// 2048's `SubWeapon` rides `PickupParent`, placed from the icon's own rect
/// (`oag_hud::dialect_2048`), so in a split it has to be moved by the icon's group.
#[test]
fn the_2048_split_moves_the_sub_weapon_line_with_the_pickup_icon() {
    let text = std::fs::read_to_string(format!(
        "{}/../../assets/fallback/Data/XML/SplitHud_2048.toml",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    for rule in &SplitHud::parse(&text).unwrap().rules {
        let group_of = |name: &str| {
            rule.groups
                .iter()
                .position(|group| group.widgets.iter().any(|widget| widget == name))
        };
        assert!(group_of("PickupIcon").is_some());
        assert_eq!(group_of("SubWeapon"), group_of("PickupIcon"));
        // The gifted craft's ring and segments are drawn there too.
        assert!(
            rule.groups.iter().any(|group| group
                .widgets
                .iter()
                .any(|widget| widget == "GiftCannon*")),
        );
        assert_eq!(group_of("GiftCannon*"), group_of("PickupIcon"));
    }
}
