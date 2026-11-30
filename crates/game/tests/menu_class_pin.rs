//! The boot's menu trim words the SPEED CLASS pin as the booted disc does: dropping
//! `finish_definition`'s call to `Definition::relabel_pins` leaves the project's word.

use oag_ui::language::StringTable;
use oag_ui::menu::{Definition, Entry, Shows};

fn class_word(strings: &StringTable) -> String {
    let mut definition =
        Definition::built_in(&StringTable::default()).expect("the built-in menu parses");
    oag_game::menu_tree::finish_definition(
        &mut definition,
        oag_pulse::TITLE,
        oag_assets::Platform::Psp,
        strings,
        &|_| false,
    );
    definition
        .page("race")
        .expect("the RACE page")
        .entries
        .iter()
        .find_map(|entry| match entry {
            Entry::Choice { setting, pins, .. } if setting == "race.class" => {
                match &pins.first()?.shows {
                    Shows::Label { text, .. } => Some(text.clone()),
                    Shows::Option(_) => None,
                }
            }
            _ => None,
        })
        .expect("SPEED CLASS is pinned to a label")
}

#[test]
fn the_boot_trim_words_the_class_pin_as_the_disc_does() {
    assert_eq!(class_word(&StringTable::default()), "ZONE");
    let mut strings = StringTable::default();
    strings.merge(
        [("Zone".to_string(), "Zona".to_string())]
            .into_iter()
            .collect(),
    );
    assert_eq!(class_word(&strings), "Zona");
}
