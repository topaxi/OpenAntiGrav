//! The boot's menu trim words the SPEED CLASS pin and the value words (ON, OFF) as the booted
//! disc does: dropping `finish_definition`'s call to `Definition::relabel_from_disc` leaves the
//! project's words.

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

fn pause_values(strings: &StringTable) -> Vec<String> {
    let german = oag_ui::strings::project_table(Some("German"));
    let mut definition = Definition::built_in(&german).expect("the built-in menu parses");
    let mut merged = german;
    merged.merge(
        ["FE_ON", "FE_OFF"]
            .iter()
            .filter_map(|id| Some(((*id).to_string(), strings.get(id)?.to_string())))
            .collect(),
    );
    oag_game::menu_tree::finish_definition(
        &mut definition,
        oag_pulse::TITLE,
        oag_assets::Platform::Psp,
        &merged,
        &|_| false,
    );
    definition
        .pages
        .iter()
        .flat_map(|page| &page.entries)
        .find_map(|entry| match entry {
            Entry::Choice {
                setting, values, ..
            } if setting == "display.pause_on_focus_loss" => {
                Some(values.iter().map(|choice| choice.label.clone()).collect())
            }
            _ => None,
        })
        .expect("PAUSE ON FOCUS LOSS is a choice")
}

#[test]
fn the_boot_trim_words_on_and_off_as_the_disc_does() {
    assert_eq!(pause_values(&StringTable::default()), ["AN", "AUS"]);
    let mut disc = StringTable::default();
    disc.merge(
        [("FE_ON", "Ein"), ("FE_OFF", "Aus")]
            .map(|(id, text)| (id.to_string(), text.to_string()))
            .into_iter()
            .collect(),
    );
    assert_eq!(pause_values(&disc), ["Ein", "Aus"]);
}

/// HUD STYLE's list is supplied from the title, outside the tree.
#[test]
fn the_hud_style_off_is_the_discs_word() {
    let mut strings = oag_ui::strings::project_table(Some("German"));
    strings.merge(
        [("FE_OFF".to_string(), "Aus".to_string())]
            .into_iter()
            .collect(),
    );
    let choices = oag_ui::menu::hud_style_choices(oag_hd::TITLE, &strings, |_| true);
    assert_eq!(choices.last().map(|c| c.label.as_str()), Some("Aus"));
}
