use super::*;
use crate::language::StringTable;
use crate::menu::{Menu, Value, ValueSource};

const PAGES: &str = r#"
toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/menu.tosd", version = "1.0.0" }
root = "main"

[[page]]
id = "main"
title = "MAIN"

[[page.entry]]
kind = "submenu"
label = "RACE"
target = "race"

[[page.entry]]
kind = "submenu"
label = "OUTER"
target = "outer"

[[page]]
id = "race"
title = "RACE"

[[page.entry]]
kind = "choice"
label = "MODE"
setting = "race.mode"
values = ["single_race", "zone"]

[[page.entry]]
kind = "choice"
label = "AI DIFFICULTY"
setting = "ai.difficulty"
values = ["novice", "elite"]
disabled_by = { setting = "race.mode", value = "zone" }

[[page.entry]]
kind = "choice"
label = "POWER"
setting = "host.power"
values = ["a", "b"]
only_where_named = true

[[page.entry]]
kind = "back"
label = "BACK"

[[page]]
id = "outer"
title = "OUTER"

[[page.entry]]
kind = "submenu"
label = "INNER"
target = "inner"

[[page.entry]]
kind = "back"
label = "BACK"

[[page]]
id = "inner"
title = "INNER"

[[page.entry]]
kind = "action"
label = "QUIT"
action = "quit"

[[page.entry]]
kind = "back"
label = "BACK"
"#;

fn pages() -> Definition {
    Definition::parse(PAGES, &StringTable::default()).expect("parses")
}

fn labels(definition: &Definition, page: &str) -> Vec<String> {
    let page = definition
        .pages
        .iter()
        .find(|p| p.id == page)
        .expect("page");
    page.entries.iter().map(|e| e.label().to_string()).collect()
}

#[test]
fn a_desktop_drops_only_the_rows_a_host_must_name() {
    let before = pages();
    let mut desktop = before.clone();
    desktop.keep_served(&Support::desktop());
    assert_eq!(labels(&desktop, "race"), ["MODE", "AI DIFFICULTY", "BACK"]);
    assert_eq!(labels(&desktop, "main"), labels(&before, "main"));
    assert_eq!(labels(&desktop, "outer"), labels(&before, "outer"));
}

#[test]
fn a_host_serves_the_keys_it_names_and_an_unnamed_key_is_left_out() {
    let support = Support::parse(
        "no-selection-screens\n\
         serves page:race\n\
         serves setting:ai.difficulty\n\
         serves setting:host.power\n\
         lacks setting:race.mode one mode only\n",
    )
    .expect("reads");
    let mut port = pages();
    port.keep_served(&support);
    assert_eq!(labels(&port, "race"), ["AI DIFFICULTY", "POWER", "BACK"]);
    assert_eq!(labels(&port, "main"), ["RACE"]);
}

#[test]
fn a_page_left_with_back_takes_the_rows_that_open_it_and_theirs() {
    // OUTER holds only the row to INNER, and INNER's only row is not served.
    let support = Support::parse(
        "serves page:race\nserves page:outer\nserves page:inner\nserves setting:race.mode\n",
    )
    .expect("reads");
    let mut port = pages();
    port.keep_served(&support);
    assert_eq!(labels(&port, "main"), ["RACE"]);
}

#[test]
fn a_row_that_depended_on_a_dropped_one_is_live() {
    let support =
        Support::parse("serves page:race\nserves setting:ai.difficulty\n").expect("reads");
    let mut port = pages();
    port.keep_served(&support);
    let mut menu = Menu::new(port);
    menu.seed("race.mode", &Value::Text("zone".to_string()));
    menu.supply(ValueSource::RaceModes, &[]);
    let race = menu
        .definition()
        .pages
        .iter()
        .find(|p| p.id == "race")
        .expect("race");
    assert!(!menu.is_disabled(&race.entries[0]));
}

#[test]
fn a_list_states_a_key_once_and_says_why_it_lacks_one() {
    for text in [
        "serves a:b\nlacks a:b why",
        "lacks a:b",
        "serves a:b because",
        "offers a:b",
        "serves",
    ] {
        assert!(Support::parse(text).is_err(), "{text:?} reads");
    }
}
