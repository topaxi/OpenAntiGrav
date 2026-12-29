//! Rows the definition greys out, rows whose values come from a supplied
//! source, the restart note the renderer row raises, and the definitions the
//! loader refuses outright.
//!
//! Split out of `oag-ui`'s own `menu/tests.rs` under the file-length rule in
//! `scripts/check-file-size.py` - and, unlike its siblings that stayed there,
//! moved to an integration test of a crate above both rather than with it:
//! `an_offered_music_source_list_matches_crate_audio_s_own_enum` (below)
//! checks the shipped definition against `oag_sound`, which only a crate
//! that can see both `oag-ui` and `oag-sound` can assert.

use oag_gameplay::input::{Button, Input};
use oag_ui::frontend::Draw;
use oag_ui::menu::*;

/// The definition this build actually ships. Every test that can use it
/// does, so the file is exercised rather than a fixture standing in for it.
fn built_in() -> Definition {
    Definition::built_in(&oag_ui::language::StringTable::default())
        .expect("the built-in menu must parse")
}

/// One tick with `buttons` newly down, which is what the edges above read.
fn press(menu: &mut Menu, buttons: &[Button]) -> Vec<MenuEvent> {
    let mut input = Input::new();
    let mask = buttons.iter().fold(0u32, |mask, &b| mask | 1 << b.index());
    input.begin_frame(mask);
    menu.update(&mut input)
}

/// `Pulse_20.fnt`'s line height, per `docs/formats/fnt.md` and confirmed by
/// reading it back out of `Atlas::from_font`.
const PULSE_MENU_LINE_HEIGHT: f32 = 22.0;

/// The skin every test below draws with: Pulse's own table against the
/// 22-pixel face its menus name. Using the shipped table rather than a
/// fixture means a change to the recovered numbers shows up here, which is
/// the point - these tests are where the layout is pinned.
/// Opens `page` with the cursor on the row of `setting`.
fn open_on(menu: &mut Menu, page: &str, setting: &str) {
    assert!(menu.open(page), "the {page} page exists");
    let row = menu
        .page()
        .entries
        .iter()
        .position(|entry| entry.setting() == Some(setting))
        .unwrap_or_else(|| panic!("{setting} is on the {page} page"));
    for _ in 0..row {
        press(menu, &[Button::Down]);
    }
    assert_eq!(menu.selected(), row);
}

fn skin() -> Skin {
    Skin::new(
        oag_pulse::FRONT_END.menu.unwrap(),
        oag_display::space::Space::PSP,
        PULSE_MENU_LINE_HEIGHT,
    )
}

/// A stand-in for a real face's widths: every glyph six pixels wide.
fn measure(text: &str) -> f32 {
    text.chars().count() as f32 * 6.0
}

/// [`draw_list`] flattened, which is what every test below wants: the
/// layer split exists for the transition, and none of these animate.
fn list(
    menu: &Menu,
    bindings: &dyn Fn(Button) -> Vec<&'static str>,
    backdrop: Option<Backdrop>,
) -> Vec<Draw> {
    draw_list(
        menu,
        &skin(),
        bindings,
        &measure,
        backdrop.map(Picture::from),
        &Frame::default(),
        false,
    )
    .flatten()
}

/// A disabled row is selectable and readable and does not move, which is
/// three separate things a player would notice.
#[test]
fn a_disabled_row_is_inert_until_the_row_that_disables_it_moves_off_the_value() {
    let mut menu = Menu::new(built_in());
    assert!(menu.open("window"), "the WINDOW page exists");
    let row = menu
        .page()
        .entries
        .iter()
        .position(|entry| entry.setting() == Some("display.frame_limit"))
        .expect("the frame limit is on the WINDOW page");

    menu.seed("display.vsync", &Value::Text("on".to_string()));
    menu.seed("display.frame_limit", &Value::Text("60".to_string()));
    for _ in 0..row {
        press(&mut menu, &[Button::Down]);
    }
    assert_eq!(menu.selected(), row);

    // Right does nothing, and says nothing: an event here would persist a
    // change the player did not make.
    assert_eq!(press(&mut menu, &[Button::Right]), Vec::new());
    assert_eq!(press(&mut menu, &[Button::Cross]), Vec::new());
    assert_eq!(
        menu.page().entries[row].chosen(),
        Some(Value::Text("60".to_string()))
    );

    // And under either of the other two modes it is an ordinary row
    // again - `smooth` especially, where the limiter is the only thing
    // stopping the GPU rendering frames that get discarded.
    menu.seed("display.vsync", &Value::Text("smooth".to_string()));
    let events = press(&mut menu, &[Button::Right]);
    assert_eq!(events.len(), 1, "{events:?}");
    assert_ne!(
        menu.page().entries[row].chosen(),
        Some(Value::Text("60".to_string()))
    );
}

/// **The first source whose answer is routinely nothing.** `music_sources` is
/// empty on every machine with one Pulse disc, most of them, so the empty case
/// is the common one: the row is left out of the page (nothing to choose), and
/// nothing panics on a `rem_euclid(0)` or an index into an empty list.
#[test]
fn a_row_whose_source_has_nothing_is_not_shown() {
    let mut menu = Menu::new(built_in());
    assert_eq!(
        menu.supply(ValueSource::MusicSources, &[]),
        1,
        "the AUDIO page has exactly one such row"
    );
    assert!(menu.open("audio"));
    assert!(
        menu.page()
            .entries
            .iter()
            .all(|entry| entry.setting() != Some("audio.music_source")),
        "the row is hidden"
    );
    let drawn = list(&menu, &|_| vec!["X"], None);
    assert!(
        !drawn.iter().any(|draw| matches!(
            draw,
            Draw::Text { text, .. } if text == "MUSIC SOURCE"
        )),
        "and not drawn"
    );
    for buttons in [
        &[Button::Down],
        &[Button::Left],
        &[Button::Right],
        &[Button::Cross],
    ] {
        let _ = press(&mut menu, buttons);
    }
}

/// A machine that has both discs gets the three values, and the row keeps
/// whatever the settings file seeded it with - which is what stops the
/// first nudge of the row persisting `auto` over a player's `ps2`.
#[test]
fn a_supplied_music_source_row_keeps_the_value_it_was_seeded_with() {
    let mut menu = Menu::new(built_in());
    let offered: Vec<Choice> = oag_sound::MusicSource::ALL
        .iter()
        .map(|source| Choice::plain(source.name()))
        .collect();
    assert_eq!(menu.supply(ValueSource::MusicSources, &offered), 1);
    menu.seed("audio.music_source", &Value::Text("ps2".to_string()));

    assert!(menu.open("audio"));
    let entry = menu
        .page()
        .entries
        .iter()
        .find(|entry| entry.setting() == Some("audio.music_source"))
        .expect("the row");
    assert_eq!(entry.chosen(), Some(Value::Text("ps2".to_string())));
}

/// The visible half: a disabled row draws dim, so "this does nothing" is
/// something a player can see rather than something they discover.
#[test]
fn a_disabled_row_is_drawn_dimmed_even_when_it_is_selected() {
    let mut menu = Menu::new(built_in());
    assert!(menu.open("window"));
    let row = menu
        .page()
        .entries
        .iter()
        .position(|entry| entry.setting() == Some("display.frame_limit"))
        .expect("the frame limit is on the WINDOW page");
    for _ in 0..row {
        press(&mut menu, &[Button::Down]);
    }

    let label_colour = |menu: &Menu| {
        let list = list(menu, &|_| vec!["X"], None);
        list.iter()
            .find_map(|draw| match draw {
                Draw::Text { color, text, .. } if text == "FRAME LIMIT" => Some(*color),
                _ => None,
            })
            .expect("the row is drawn")
    };

    menu.seed("display.vsync", &Value::Text("on".to_string()));
    assert_eq!(label_colour(&menu), DIMMED);
    menu.seed("display.vsync", &Value::Text("off".to_string()));
    assert_eq!(label_colour(&menu), skin().selected());
    menu.seed("display.vsync", &Value::Text("smooth".to_string()));
    assert_eq!(label_colour(&menu), skin().selected());
}

/// `disabled_by` naming something nothing edits is a row that is never
/// greyed out, which looks exactly like a working one.
#[test]
fn a_condition_on_a_setting_nothing_edits_is_refused() {
    let text = r#"
toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/menu.tosd", version = "1.0.0" }
root = "main"
[[page]]
id = "main"
[[page.entry]]
kind = "choice"
label = "LIMIT"
setting = "a.limit"
disabled_by = { setting = "a.nothing", value = "on" }
values = ["1", "2"]
"#;
    let e = Definition::parse(text, &oag_ui::language::StringTable::default())
        .expect_err("must not load");
    assert!(matches!(e, Error::BadCondition { .. }), "{e}");
    assert!(e.to_string().contains("a.nothing"), "{e}");
}

/// And a value that row can never hold is the same failure one level down:
/// the setting exists, the condition is simply unreachable, and the row
/// stays live forever.
#[test]
fn a_condition_on_a_value_no_row_can_hold_is_refused() {
    let text = r#"
toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/menu.tosd", version = "1.0.0" }
root = "main"
[[page]]
id = "main"
[[page.entry]]
kind = "choice"
label = "VSYNC"
setting = "a.vsync"
values = ["off", "on"]
[[page.entry]]
kind = "choice"
label = "LIMIT"
setting = "a.limit"
disabled_by = { setting = "a.vsync", value = "onn" }
values = ["1", "2"]
"#;
    let e = Definition::parse(text, &oag_ui::language::StringTable::default())
        .expect_err("must not load");
    assert!(matches!(e, Error::BadCondition { .. }), "{e}");
    assert!(e.to_string().contains("onn"), "{e}");
    assert!(e.to_string().contains("off, on"), "{e}");
}

/// A number cannot be told apart from the text a choice row stores, so it
/// is refused rather than guessed at.
#[test]
fn a_condition_value_that_is_not_text_or_a_flag_is_refused() {
    let text = r#"
toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/menu.tosd", version = "1.0.0" }
root = "main"
[[page]]
id = "main"
[[page.entry]]
kind = "choice"
label = "LIMIT"
setting = "a.limit"
disabled_by = { setting = "a.limit", value = 60 }
values = ["1", "2"]
"#;
    let e = Definition::parse(text, &oag_ui::language::StringTable::default())
        .expect_err("must not load");
    assert!(matches!(e, Error::BadCondition { .. }), "{e}");
}

/// And on a kind that cannot be adjusted it would parse and do nothing,
/// which is the whole class of mistake this loader exists to refuse.
#[test]
fn only_an_adjustable_row_may_be_disabled() {
    let text = r#"
toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/menu.tosd", version = "1.0.0" }
root = "main"
[[page]]
id = "main"
[[page.entry]]
kind = "toggle"
label = "VSYNC"
setting = "a.vsync"
[[page.entry]]
kind = "back"
label = "BACK"
disabled_by = { setting = "a.vsync", value = true }
"#;
    let e = Definition::parse(text, &oag_ui::language::StringTable::default())
        .expect_err("must not load");
    assert!(matches!(e, Error::BadEntry { .. }), "{e}");
    assert!(e.to_string().contains("disabled_by"), "{e}");
}

/// The RENDERER row is the one setting on either page that a running game
/// cannot act on, so it is the one row that has to say so. Pinned to the
/// asset because losing the field is invisible: the row keeps working, keeps
/// storing, and simply stops explaining why nothing changed.
#[test]
fn the_renderer_row_says_a_restart_is_needed() {
    let definition = built_in();
    let entry = definition
        .pages
        .iter()
        .flat_map(|page| page.entries.iter())
        .find(|entry| entry.setting() == Some("graphics.renderer"))
        .expect("nothing edits graphics.renderer");
    let restart = entry.restart().expect("the renderer defers to a restart");
    assert!(
        restart.message.to_uppercase().contains("RESTART"),
        "the message has to say the word: {:?}",
        restart.message
    );
    // Every other row on the two settings pages applies this run. A third
    // one appearing here is not necessarily wrong, but it is a claim about
    // what the game can do live and it should be made deliberately.
    //
    // `graphics.msaa` is the second, and deliberately: the whole row is the
    // sample count every scene pipeline is built with, so none of it can
    // apply this frame. **Unconditional since ADR-0041**, where this used to
    // be the half of a combined anti-aliasing row that `Session::open_menus`
    // had to tell apart from the live half by sample count.
    //
    // `graphics.boost_fov_kick` is the third, for the same shape of
    // reason as MSAA: `Race::set_boost_fov_kick` is only ever called once,
    // at `Race::start`, so a race already running keeps whatever it was
    // built with until the next one starts.
    //
    // `graphics.boost_zoom` is the fourth: the borrowed ring is decided when the
    // race loads (`race::Options::boost_zoom`), so a race running keeps its own.
    //
    // `display.hud_style` is the fifth, on the same terms: the skin is resolved when the
    // race loads (`race::Options::hud_style`), so a race running keeps its own.
    //
    //
    // `graphics.wingtip_contrails` is the seventh: the lent config and texture are read when the
    // race loads (`race::Options::wingtip_contrails`).
    //
    // `graphics.own_shield` is the eighth, on the same terms (`race::Options::own_shield`).
    //
    // `graphics.quake_fx` is the ninth: the road spans are marked when the race loads
    // (`race::Options::quake_fx`).
    //
    // `display.opponent_paint` is the sixth of the list: the field's paint is chosen when the
    // race loads (`race::Options::opponent_paint`).
    //
    // `graphics.advert_cards` is the tenth: the boards' redraw mode is read when the race
    // loads (`race::Options::advert_cards`).
    let deferred: Vec<&str> = definition
        .pages
        .iter()
        .flat_map(|page| page.entries.iter())
        .filter(|entry| entry.restart().is_some())
        .filter_map(Entry::setting)
        .collect();
    assert_eq!(
        deferred,
        [
            "graphics.boost_fov_kick",
            "graphics.boost_zoom",
            "display.hud_style",
            "display.opponent_paint",
            "graphics.msaa",
            "graphics.wingtip_contrails",
            "graphics.own_shield",
            "graphics.quake_fx",
            "graphics.advert_cards",
            "graphics.renderer"
        ]
    );
}

/// The note is about what the *game* is doing, not about what the settings
/// file holds - which is why it stays quiet until it has been told, and why
/// it goes quiet again when the row comes back.
#[test]
fn the_restart_note_appears_only_once_the_row_leaves_what_is_running() {
    let mut menu = Menu::new(built_in());
    open_on(&mut menu, "system", "graphics.renderer");
    let adapters = ["default", "vulkan: Card", "vulkan: Other (cpu)"]
        .map(|name| Choice::plain(name.to_string()));
    menu.supply(ValueSource::Renderers, &adapters);
    menu.seed(
        "graphics.renderer",
        &Value::Text("vulkan: Card".to_string()),
    );
    let row = |menu: &Menu| {
        menu.page()
            .entries
            .iter()
            .find(|entry| entry.setting() == Some("graphics.renderer"))
            .expect("the renderer is on the SYSTEM page")
            .clone()
    };

    // Seeded, listed, and nothing has said what is running: silent. The
    // alternative is a note on a menu nobody has touched.
    assert!(menu.restart_note(&row(&menu)).is_none());

    assert!(menu.in_effect(
        "graphics.renderer",
        &[Value::Text("vulkan: Card".to_string())]
    ));
    assert!(
        menu.restart_note(&row(&menu)).is_none(),
        "the row still holds what the game is drawing with"
    );

    // Moving it is the whole point, and the row is *not* greyed: it is the
    // way back from an adapter that will not draw.
    let events = press(&mut menu, &[Button::Right]);
    assert_eq!(events.len(), 1, "{events:?}");
    assert!(menu.restart_note(&row(&menu)).is_some());

    // And back again, because a note that never clears teaches a player to
    // ignore it.
    press(&mut menu, &[Button::Left]);
    assert!(menu.restart_note(&row(&menu)).is_none());
}

/// A game that let wgpu pick is on `default` *and* on whatever wgpu picked.
/// Naming that adapter changes the settings file and nothing about the
/// picture, so a note telling the player to restart for it would be false.
#[test]
fn naming_the_adapter_the_default_already_resolved_to_is_not_a_change() {
    let mut menu = Menu::new(built_in());
    open_on(&mut menu, "system", "graphics.renderer");
    let adapters =
        ["default", "vulkan: Card", "vulkan: Other"].map(|name| Choice::plain(name.to_string()));
    menu.supply(ValueSource::Renderers, &adapters);
    menu.seed("graphics.renderer", &Value::Text("default".to_string()));
    menu.in_effect(
        "graphics.renderer",
        &[
            Value::Text("default".to_string()),
            Value::Text("vulkan: Card".to_string()),
        ],
    );
    let row = |menu: &Menu| {
        menu.page()
            .entries
            .iter()
            .find(|entry| entry.setting() == Some("graphics.renderer"))
            .expect("the renderer is on the SYSTEM page")
            .clone()
    };

    // `default` -> `vulkan: Card`, the adapter it already resolved to.
    press(&mut menu, &[Button::Right]);
    assert_eq!(
        row(&menu).chosen(),
        Some(Value::Text("vulkan: Card".to_string()))
    );
    assert!(menu.restart_note(&row(&menu)).is_none());

    // One further along is a different card, and that does need a restart.
    press(&mut menu, &[Button::Right]);
    assert!(menu.restart_note(&row(&menu)).is_some());
}

/// The visible half: an amber marker in the margin and one line under the
/// rows, the same channel a warning uses, because to a player they are the
/// same sentence - this row is not doing what it says.
#[test]
fn a_restart_note_is_drawn_in_the_margin_and_under_the_rows() {
    let mut menu = Menu::new(built_in());
    open_on(&mut menu, "system", "graphics.renderer");
    let adapters = ["default", "vulkan: Card"].map(|name| Choice::plain(name.to_string()));
    menu.supply(ValueSource::Renderers, &adapters);
    menu.seed("graphics.renderer", &Value::Text("default".to_string()));
    menu.in_effect("graphics.renderer", &[Value::Text("default".to_string())]);
    // An unseeded `choice` opens on its list's *first* option, and this page
    // now holds a pair of rows that warn about each other: RENDER SCALE would
    // read 50 and DYNAMIC RESOLUTION FLOOR would read 50, which is a genuine
    // warning about a floor with nowhere to fall. The game seeds every row -
    // `every_settings_row_is_one_the_game_seeds` proves it - so this is the
    // harness owing the page a starting state, not a warning worth silencing.
    menu.seed("graphics.render_scale", &Value::Text("100".to_string()));

    let amber = |menu: &Menu| {
        list(menu, &|_| vec!["X"], None)
            .into_iter()
            .filter_map(|draw| match draw {
                Draw::Text { color, text, .. } if color == WARNING => Some(text),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert!(amber(&menu).is_empty(), "nothing has been changed yet");

    press(&mut menu, &[Button::Right]);
    let drawn = amber(&menu);
    assert_eq!(drawn.len(), 2, "a marker and a message: {drawn:?}");
    assert_eq!(drawn[0], "!");
    assert!(drawn[1].to_uppercase().contains("RESTART"), "{drawn:?}");
}

/// `Menu::warning` picks between the RECONSTRUCTION row's two declared
/// warnings rather than assuming there is only one - the runtime half of
/// `Entry::warnings` being a list.
///
/// **Both warnings live on one row since ADR-0041**, where they used to be one
/// each on the anti-aliasing and upscaler rows, so this is now a test that the
/// runtime discriminates between two warnings on the *same* entry rather than
/// merely finding the first. They stay disjoint by construction: one names
/// `fsr1` and fires below render scale 100, the other names the spatial passes
/// and fires only at 200, and no value is on both lists.
#[test]
fn the_anti_aliasing_row_shows_whichever_of_its_two_warnings_currently_applies() {
    let mut menu = Menu::new(built_in());
    assert!(menu.open("resolution"));
    let row = |menu: &Menu| {
        menu.page()
            .entries
            .iter()
            .find(|entry| entry.setting() == Some("graphics.reconstruction"))
            .expect("reconstruction is on the RESOLUTION page")
            .clone()
    };
    menu.seed("graphics.target_fps", &Value::Text("off".to_string()));

    menu.seed("graphics.reconstruction", &Value::Text("fxaa".to_string()));
    menu.seed("graphics.render_scale", &Value::Text("100".to_string()));
    assert!(
        menu.warning(&row(&menu)).is_none(),
        "neither warning applies to fxaa at 100%"
    );

    menu.seed("graphics.reconstruction", &Value::Text("fsr1".to_string()));
    let entry = row(&menu);
    let warning = menu
        .warning(&entry)
        .expect("fsr1 at render scale 100 is a magnifier with nothing to magnify");
    assert!(
        warning.message.to_uppercase().contains("NO EFFECT"),
        "{warning:?}"
    );

    menu.seed("graphics.reconstruction", &Value::Text("fxaa".to_string()));
    menu.seed("graphics.render_scale", &Value::Text("200".to_string()));
    let entry = row(&menu);
    let warning = menu
        .warning(&entry)
        .expect("fxaa at 200% render scale is redundant on its own");
    assert!(
        warning.message.to_uppercase().contains("REDUNDANT"),
        "{warning:?}"
    );
}

/// A row nothing supplies is silent, which is the one way this mechanism
/// can fail invisibly - so `in_effect` reports whether anybody took it, and
/// the composition root says so on stderr.
#[test]
fn telling_a_setting_no_row_defers_reports_it() {
    let mut menu = Menu::new(built_in());
    assert!(menu.in_effect("graphics.renderer", &[Value::Text("default".to_string())]));
    assert!(
        !menu.in_effect("display.vsync", &[Value::Text("off".to_string())]),
        "the vsync row applies live and declares no restart"
    );
    assert!(!menu.in_effect("nothing.at.all", &[Value::Flag(true)]));
}

/// A marker with nothing to read is a puzzle: it says something is wrong
/// and not what to do about it.
#[test]
fn a_restart_required_with_no_message_is_refused() {
    let text = r#"
toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/menu.tosd", version = "1.0.0" }
root = "main"
[[page]]
id = "main"
[[page.entry]]
kind = "choice"
label = "RENDERER"
setting = "a.renderer"
values = ["one", "two"]
restart_required = ""
"#;
    let e = Definition::parse(text, &oag_ui::language::StringTable::default())
        .expect_err("must not load");
    assert!(matches!(e, Error::BadEntry { .. }), "{e}");
    assert!(e.to_string().contains("restart_required"), "{e}");
}

/// And on a kind that cannot be adjusted it would parse and do nothing -
/// the same refusal `disabled_by` gets, for the same reason.
#[test]
fn only_an_adjustable_row_may_need_a_restart() {
    let text = r#"
toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/menu.tosd", version = "1.0.0" }
root = "main"
[[page]]
id = "main"
[[page.entry]]
kind = "back"
label = "BACK"
restart_required = "RESTART THE GAME"
"#;
    let e = Definition::parse(text, &oag_ui::language::StringTable::default())
        .expect_err("must not load");
    assert!(matches!(e, Error::BadEntry { .. }), "{e}");
}

#[test]
fn a_schema_major_this_build_does_not_know_is_refused() {
    let error = Definition::parse(
        "toml-schema = { location = \"https://openantigrav.pages.dev/mods/schemas/v9/menu.tosd\", version = \"1.0.0\" }\nroot = \"main\"",
        &oag_ui::language::StringTable::default(),
    )
    .expect_err("refused");
    assert!(
        matches!(
            error,
            Error::Schema(oag_schema::Error::UnknownMajor {
                found: 9,
                supported: 1,
                ..
            })
        ),
        "{error}"
    );
}

#[test]
fn a_dangling_target_is_refused() {
    let error = Definition::parse(
        r#"
        toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/menu.tosd", version = "1.0.0" }
        root = "main"
        [[page]]
        id = "main"
        [[page.entry]]
        kind = "submenu"
        label = "NOWHERE"
        target = "does_not_exist"
        "#,
        &oag_ui::language::StringTable::default(),
    )
    .expect_err("refused");
    assert!(matches!(error, Error::NoSuchPage { .. }), "{error}");
}

#[test]
fn an_unknown_action_is_refused_and_says_what_is_known() {
    let error = Definition::parse(
        r#"
        toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/menu.tosd", version = "1.0.0" }
        root = "main"
        [[page]]
        id = "main"
        [[page.entry]]
        kind = "action"
        label = "DO IT"
        action = "make_tea"
        "#,
        &oag_ui::language::StringTable::default(),
    )
    .expect_err("refused");
    let message = error.to_string();
    assert!(message.contains("make_tea"), "{message}");
    assert!(message.contains("launch_race"), "{message}");
}

/// The orphan case: a page that parses and resolves, and that nothing links
/// to. This is the only one `resolve` cannot catch a row at a time.
#[test]
fn a_page_nothing_links_to_is_refused() {
    let error = Definition::parse(
        r#"
        toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/menu.tosd", version = "1.0.0" }
        root = "main"
        [[page]]
        id = "main"
        [[page.entry]]
        kind = "action"
        label = "QUIT"
        action = "quit"
        [[page]]
        id = "orphan"
        [[page.entry]]
        kind = "back"
        label = "BACK"
        "#,
        &oag_ui::language::StringTable::default(),
    )
    .expect_err("refused");
    assert!(
        matches!(&error, Error::Unreachable(id) if id == "orphan"),
        "{error}"
    );
}
