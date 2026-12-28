//! The MODS list (`oag_game::mods::expand` on the shipped `mods` page): one row per mod with
//! its switch, in load order, Square writing the switch, and the detail page a row opens, with
//! its ORDER row. The rows' mechanics are `oag_ui`'s (`menu/tests/items.rs`).
//!
//! The listings are built here rather than read off a mods directory, so nothing touches disk.

use oag_game::mods::{self, Listing};
use oag_ui::language::StringTable;
use oag_ui::menu::{Definition, Entry, Menu, MenuEvent, Value, ValueSource};

use oag_core::buttons::{Button, Input};

fn listing(id: &str, name: &str, enabled: Option<bool>) -> Listing {
    Listing {
        id: id.to_string(),
        name: name.to_string(),
        version: "1.0.0".to_string(),
        authors: vec!["A. Modder".to_string()],
        license: enabled.map(|_| oag_mod::License::None),
        rows: Vec::new(),
        builtin: id == oag_mod::extras::ID,
        enabled,
        default_enabled: true,
        texture_pack: false,
        pictures: false,
        shaders: false,
        error: enabled.is_none().then(|| "not a zip".to_string()),
        problems: Vec::new(),
        publishes: Vec::new(),
        listens: Vec::new(),
    }
}

/// The built-in, an off mod, two on ones, another off one and a candidate that never opened.
fn five() -> Vec<Listing> {
    vec![
        listing(oag_mod::extras::ID, "OpenAntiGrav extras", Some(true)),
        listing("test.off", "Off", Some(false)),
        listing("test.on", "On", Some(true)),
        listing(
            "test.long",
            "A mod with a very long name indeed",
            Some(true),
        ),
        listing("test.also-off", "Also off", Some(false)),
        listing("broken.oagmod", "broken.oagmod", None),
    ]
}

fn model(listing: &[Listing]) -> Menu {
    model_in(listing, Some(24))
}

/// The skin's own answer to how many letters of a name a row holds: Pulse's bare-text rows
/// scroll the selected one, so they hold all of it ([`mods::name_room`]); HD's boxes cut.
fn model_in(listing: &[Listing], name_room: Option<usize>) -> Menu {
    let strings = StringTable::default();
    let mut definition = Definition::built_in(&strings).unwrap();
    mods::expand(&mut definition, listing, &strings, name_room);
    let mut model = Menu::new(definition);
    model.supply(
        ValueSource::Mods,
        &mods::choices(listing, &strings, name_room),
    );
    model.set_item_toggle_label("TOGGLE");
    model
}

fn press(model: &mut Menu, button: Button) -> Vec<MenuEvent> {
    let mut input = Input::new();
    input.begin_frame(1 << button.index());
    model.update(&mut input)
}

fn ids(model: &Menu) -> Vec<String> {
    model
        .page()
        .meta
        .iter()
        .filter_map(|meta| meta.id.clone())
        .collect()
}

fn focused(model: &Menu) -> String {
    model.page().meta[model.selected()]
        .id
        .clone()
        .unwrap_or_default()
}

fn shown(model: &Menu, id: &str) -> (String, String) {
    let page = model.page();
    let row = page.row_with_id(id).unwrap();
    let entry = &page.entries[row];
    let value = match entry.value() {
        Some(Value::Text(value)) => value,
        other => panic!("{id}: {other:?}"),
    };
    (entry.label().to_string(), value)
}

#[test]
fn the_list_has_a_row_per_mod_in_load_order() {
    let mut model = model(&five());
    assert!(model.open(mods::PAGE));
    assert_eq!(
        ids(&model),
        [
            oag_mod::extras::ID,
            "test.off",
            "test.on",
            "test.long",
            "test.also-off",
            "broken.oagmod"
        ]
    );
    assert_eq!(
        shown(&model, oag_mod::extras::ID),
        ("OpenAntiGrav extras".into(), "ALWAYS ON".into())
    );
    assert_eq!(shown(&model, "test.on"), ("On".into(), "ON".into()));
    assert_eq!(shown(&model, "test.off"), ("Off".into(), "OFF".into()));
    let (long, _) = shown(&model, "test.long");
    assert_eq!(long, "A mod with a very lon...");
    let broken = model.page().row_with_id("broken.oagmod").unwrap();
    assert_eq!(
        model.unavailable(&model.page().entries[broken]),
        Some("not a zip"),
        "its error is the note"
    );
    assert!(matches!(
        model.page().entries.last(),
        Some(Entry::Back { .. })
    ));
}

#[test]
fn square_toggles_the_mod_the_row_names_and_the_switch_keeps_it() {
    let listing = five();
    let mut model = model(&listing);
    assert!(model.open(mods::PAGE));
    model.point_item(mods::PAGE, "test.also-off");
    let events = press(&mut model, Button::Square);
    let [MenuEvent::Changed { setting, value }] = events.as_slice() else {
        panic!("{events:?}");
    };
    let id = mods::item_of(setting).expect("a list row's setting");
    assert_eq!(id, "test.also-off");
    assert_eq!(value, &Value::Text("on".into()));
    let mut switches = oag_game::settings::Mods {
        disabled: ["test.also-off".to_string(), "test.off".to_string()].into(),
        ..Default::default()
    };
    let mod_ = listing.iter().find(|m| m.id == id).unwrap();
    assert!(mods::switch(&mut switches, id, true, mod_.default_enabled));
    assert_eq!(
        switches.disabled.iter().collect::<Vec<_>>(),
        ["test.off"],
        "that mod on, the others left"
    );

    for fixed in [oag_mod::extras::ID, "broken.oagmod"] {
        model.point_item(mods::PAGE, fixed);
        assert!(press(&mut model, Button::Square).is_empty(), "{fixed}");
        assert_eq!(model.reset_offered(), None, "{fixed}");
    }
    assert_eq!(mods::item_of(mods::SELECTED), None);
    assert_eq!(mods::item_of(mods::ENABLED), None);
}

#[test]
fn cross_opens_the_rows_mod_and_back_returns_to_it_or_to_the_mod_the_page_moved_to() {
    let listing = five();
    let strings = StringTable::default();
    let mut model = model(&listing);
    assert!(model.push(mods::PAGE));
    model.point_item(mods::PAGE, "test.long");
    assert_eq!(
        press(&mut model, Button::Cross),
        [MenuEvent::OpenItem("test.long".into())]
    );
    mods::open_item(&mut model, "test.long", &listing, &strings);
    assert_eq!(model.page().id, mods::DETAIL);
    assert_eq!(mods::selection(&model).as_deref(), Some("test.long"));
    let table = mods::table_for(&model, &listing, &strings).unwrap();
    assert!(table.iter().any(|(_, v)| v == "test.long"), "{table:?}");
    press(&mut model, Button::Circle);
    assert_eq!(model.page().id, mods::PAGE);
    assert_eq!(focused(&model), "test.long");

    // The detail page's MOD row steps on: the list's cursor goes with it.
    press(&mut model, Button::Cross);
    mods::open_item(&mut model, "test.long", &listing, &strings);
    model.seed(mods::SELECTED, &Value::Text("test.off".into()));
    model.point_item(mods::PAGE, "test.off");
    press(&mut model, Button::Circle);
    assert_eq!(focused(&model), "test.off");
}

/// The ORDER row's value and whether it is on the detail page of the mod `id`.
fn order_row(listing: &[Listing], id: &str) -> Option<String> {
    let strings = StringTable::default();
    let mut model = model(listing);
    mods::open_item(&mut model, id, listing, &strings);
    model
        .page()
        .entries
        .iter()
        .find(|entry| entry.setting() == Some(mods::ORDER))
        .map(|entry| match entry.value() {
            Some(Value::Text(label)) => label,
            other => panic!("{id}: {other:?}"),
        })
}

#[test]
fn the_order_row_names_the_place_among_the_installed_mods() {
    let listing = five();
    assert_eq!(order_row(&listing, "test.off").as_deref(), Some("1 OF 4"));
    assert_eq!(
        order_row(&listing, "test.also-off").as_deref(),
        Some("4 OF 4")
    );
    for fixed in [oag_mod::extras::ID, "broken.oagmod"] {
        assert_eq!(order_row(&listing, fixed), None, "{fixed}");
    }
    assert_eq!(order_row(&listing[..2], "test.off"), None, "one mod alone");
}

/// A move rebuilds the menus; the cursor stays on the ORDER row, which a rebuilt tree only
/// offers once its MOD row is set.
#[test]
fn a_rebuild_after_a_move_keeps_the_cursor_on_the_order_row() {
    let listing = five();
    let strings = StringTable::default();
    let mut old = model(&listing);
    mods::open_item(&mut old, "test.on", &listing, &strings);
    let on_order =
        |menu: &Menu| menu.page().entries[menu.selected()].setting() == Some(mods::ORDER);
    while !on_order(&old) {
        press(&mut old, Button::Down);
    }
    let trail = old.trail();
    let mut rebuilt = model(&listing);
    // As the session builds it: the MOD row on the built-in, which has no ORDER row.
    mods::resupply_switch(&mut rebuilt, &listing, &strings);
    assert!(mods::restore(
        &mut rebuilt,
        &trail,
        Some("test.on"),
        &listing,
        &strings
    ));
    assert!(on_order(&rebuilt));
}

#[test]
fn a_move_remembers_the_listed_mods_and_leaves_the_others_in_place() {
    let listing = five();
    let mut switches = oag_game::settings::Mods {
        order: ["test.long", "other.title", "test.off"]
            .map(String::from)
            .to_vec(),
        ..Default::default()
    };
    assert!(mods::reorder(&mut switches, &listing, "test.also-off", 1));
    assert_eq!(
        switches.order,
        [
            "test.also-off",
            "other.title",
            "test.off",
            "test.on",
            "test.long"
        ],
        "the built-in and the unopened candidate are left out; a mod not listed stays"
    );
    assert!(!mods::reorder(&mut switches, &listing, "test.off", 1));
    assert!(!mods::reorder(
        &mut switches,
        &listing,
        oag_mod::extras::ID,
        2
    ));
}

/// A front end whose rows scroll the selected label keeps a long mod name whole, in the list
/// and on the detail page's MOD row; one with fixed boxes cuts it.
#[test]
fn a_front_end_that_scrolls_labels_gets_whole_names() {
    let name = "A mod with a very long name indeed";
    let pulse = oag_ui::menu::Skin::new(
        oag_pulse::FRONT_END.menu.unwrap(),
        oag_display::space::Space::PSP,
        22.0,
    );
    let hd = oag_ui::menu::Skin::new(
        oag_hd::frontend::FRONT_END.menu.unwrap(),
        oag_display::space::Space::PSP,
        22.0,
    );
    assert_eq!(mods::name_room(&pulse), None, "Pulse scrolls the label");
    assert!(mods::name_room(&hd).is_some(), "HD's boxes are fixed");

    let mut whole = model_in(&five(), mods::name_room(&pulse));
    assert!(whole.open(mods::PAGE));
    assert_eq!(shown(&whole, "test.long").0, name);
    let mut cut = model_in(&five(), mods::name_room(&hd));
    assert!(cut.open(mods::PAGE));
    assert_eq!(shown(&cut, "test.long").0, "A mod with a very lon...");
}

/// The ink of the `text` of every draw that says `text`.
fn inks(menu: &Menu, text: &str) -> Vec<[f32; 4]> {
    use oag_ui::frontend::Draw;
    let skin = oag_ui::menu::Skin::new(
        oag_pulse::FRONT_END.menu.unwrap(),
        oag_display::space::Space::PSP,
        22.0,
    );
    oag_ui::menu::draw_list(
        menu,
        &skin,
        &|_| Vec::new(),
        &|text| text.len() as f32 * 8.0,
        None,
        &oag_ui::menu::Frame::default(),
        false,
    )
    .flatten()
    .into_iter()
    .filter_map(|draw| match draw {
        Draw::FacedText {
            text: found, color, ..
        }
        | Draw::Text {
            text: found, color, ..
        } if found == text => Some(color),
        _ => None,
    })
    .collect()
}

/// A mod that is off fades its whole row, the selected one less; a toggle changes it at once,
/// and a mod that did not load is not drawn as off (`docs/ui/mods-page.md`).
#[test]
fn a_mod_that_is_off_fades_its_whole_row_and_a_toggle_changes_it_at_once() {
    let mods = five();
    let mut menu = model(&mods);
    assert!(menu.open(mods::PAGE));
    let alpha = |menu: &Menu, text: &str| inks(menu, text)[0][3];
    assert_eq!(alpha(&menu, "On"), 1.0);
    assert_eq!(alpha(&menu, "Off"), 0.5);
    let values: Vec<f32> = inks(&menu, "OFF").iter().map(|ink| ink[3]).collect();
    assert_eq!(
        values,
        [0.5, 0.5, 1.0],
        "two off mods fade, the failed one does not"
    );
    assert_eq!(
        alpha(&menu, "broken.oagmod"),
        1.0,
        "a failed mod is not off"
    );

    while focused(&menu) != "test.off" {
        press(&mut menu, Button::Down);
    }
    assert_eq!(alpha(&menu, "Off"), 0.75, "off and selected");
    press(&mut menu, Button::Square);
    assert_eq!(alpha(&menu, "Off"), 1.0);
}

/// Pure's rows are bare light text on white, so its off rows fade less than the others'.
#[test]
fn pures_off_row_fades_less_on_its_light_ground() {
    let skin = |front: &'static oag_title::MenuSkin| {
        oag_ui::menu::Skin::new(front, oag_display::space::Space::PSP, 22.0)
    };
    let pure = skin(oag_pure::FRONT_END.menu.unwrap());
    let pulse = skin(oag_pulse::FRONT_END.menu.unwrap());
    assert_eq!(pure.faded([1.0; 4], false)[3], 0.68);
    assert_eq!(pulse.faded([1.0; 4], false)[3], 0.5);
}
