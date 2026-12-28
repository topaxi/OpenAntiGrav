use std::collections::BTreeMap;

use super::*;
use crate::menu::{Definition, Entry, Menu, MenuEvent, Value};
use crate::strings::project_table;

/// `setting -> (stored values, labels)` of every `choice` row the tree spells out.
fn rows(definition: &Definition) -> BTreeMap<String, (Vec<String>, Vec<String>)> {
    definition
        .pages
        .iter()
        .flat_map(|page| &page.entries)
        .filter_map(|entry| match entry {
            Entry::Choice {
                setting, values, ..
            } if !values.is_empty() => Some((
                setting.clone(),
                (
                    values.iter().map(|c| c.value.clone()).collect(),
                    values.iter().map(|c| c.label.clone()).collect(),
                ),
            )),
            _ => None,
        })
        .collect()
}

fn built(language: &str) -> Definition {
    Definition::built_in(&project_table(Some(language))).expect("the built-in menu parses")
}

/// Steps the first row editing `setting` once and returns what it reports to be saved.
fn step(definition: Definition, setting: &str) -> Value {
    let mut menu = Menu::new(definition);
    let (page, row) = menu
        .definition
        .pages
        .iter()
        .enumerate()
        .find_map(|(page, entries)| {
            let row = entries.entries.iter().position(
                |entry| matches!(entry, Entry::Choice { setting: key, .. } if key == setting),
            )?;
            Some((page, row))
        })
        .expect("the row exists");
    menu.stack = vec![page];
    menu.cursor[page] = row;
    match menu.adjust(1) {
        Some(MenuEvent::Changed { value, .. }) => value,
        other => panic!("{setting} did not change: {other:?}"),
    }
}

#[test]
fn english_rows_show_the_stored_spelling() {
    for (setting, (values, labels)) in rows(&built("English")) {
        assert_eq!(values, labels, "{setting}");
    }
}

#[test]
fn translated_rows_word_their_values_and_store_the_same_ones() {
    let english = rows(&built("English"));
    for (language, off, low) in [
        ("German", "AUS", "NIEDRIG"),
        ("French", "NON", "BAS"),
        ("PortugueseBR", "DESLIGADO", "BAIXO"),
    ] {
        let translated = rows(&built(language));
        for (setting, (values, _)) in &translated {
            assert_eq!(values, &english[setting].0, "{language} {setting}");
        }
        let blur = &translated["graphics.motion_blur"].1;
        assert_eq!(blur[0], off, "{language}");
        assert_eq!(blur[1], low, "{language}");
        let mode = &translated["display.window_mode"].1;
        assert_ne!(mode[0], "windowed", "{language}");
        for setting in ["graphics.motion_blur", "display.window_mode"] {
            assert_eq!(
                step(built(language), setting),
                step(built("English"), setting),
                "{language} {setting}: the settings file takes the stored value"
            );
        }
    }
}

#[test]
fn the_discs_own_word_is_used_before_ours() {
    let mut strings = project_table(Some("German"));
    strings.merge([("FE_ON".to_string(), "Ein".to_string())].into());
    let words = translated(&strings);
    assert_eq!(words["on"], "Ein");
    assert_eq!(words["off"], "AUS");
}

#[test]
fn the_disc_strings_reword_a_tree_parsed_without_them() {
    let mut strings = project_table(Some("German"));
    strings.merge([("FE_ON".to_string(), "Ein".to_string())].into());
    let mut definition = built("German");
    definition.relabel_from_disc(&strings);
    assert_eq!(
        rows(&definition)["display.pause_on_focus_loss"].1,
        ["Ein", "AUS"]
    );
    assert_eq!(
        definition.words["on"], "Ein",
        "lists supplied later take it too"
    );
}

#[test]
fn a_supplied_list_of_our_words_is_worded_and_a_list_of_names_is_not() {
    let off = [Choice::plain("off")];
    let mut menu = Menu::new(built("German"));
    let words = menu.definition.words.clone();
    assert_eq!(
        supplied(&words, ValueSource::MsaaLevels, &off)[0].label,
        "AUS"
    );
    assert_eq!(supplied(&words, ValueSource::Teams, &off)[0].label, "off");
    menu.supply(ValueSource::MsaaLevels, &off);
    assert_eq!(rows(&menu.definition)["graphics.msaa"].1, ["AUS"]);
}
