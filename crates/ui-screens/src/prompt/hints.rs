//! The words under a name or tag prompt, and which press each of them names.

use oag_gameplay::input::Button;
use oag_ui::language::StringTable;

/// The word for a face button in a hint, in the player's language: `circle`, `triangle`. Any other
/// button is named as it is.
pub fn button_word(strings: Option<&StringTable>, button: Button) -> String {
    let id = match button {
        Button::Circle => "OAG_HINTS_BUTTON_CIRCLE",
        Button::Triangle => "OAG_HINTS_BUTTON_TRIANGLE",
        other => return other.to_string(),
    };
    strings
        .and_then(|table| table.get(id))
        .map_or_else(|| button.to_string(), str::to_string)
}

/// The line under the on-screen keyboard's grid. `%s` is the word for the Back button.
pub fn keyboard_hint(strings: Option<&StringTable>, back: Button) -> String {
    strings
        .and_then(|table| table.get("OAG_KEYBOARD_HINT"))
        .unwrap_or("CROSS TYPE   SQUARE DELETE   START ACCEPT   %s CANCEL")
        .replace("%s", &button_word(strings, back).to_uppercase())
}

/// The line under Pulse's own `TagInput` row. `%s` is the word for the Back button.
pub fn tag_entry_hint(strings: Option<&StringTable>, back: Button) -> String {
    strings
        .and_then(|table| table.get("OAG_TAG_ENTRY_HINT"))
        .unwrap_or("LEFT/RIGHT CELL   UP/DOWN GLYPH   CROSS/START ACCEPT   %s CANCEL")
        .replace("%s", &button_word(strings, back).to_uppercase())
}

/// [`keyboard_hint`] for a player at a keyboard: the keys that act while a prompt is open
/// (the desktop's typing keys). Letters type themselves, so there is no entry for typing.
pub fn keyboard_keys_hint(strings: Option<&StringTable>) -> String {
    strings
        .and_then(|table| table.get("OAG_KEYBOARD_HINT_KEYS"))
        .unwrap_or("BACKSPACE DELETE   ENTER ACCEPT   ESCAPE CANCEL")
        .to_string()
}

/// [`tag_entry_hint`] for a player at a keyboard. The arrows move and step the cells.
pub fn tag_entry_keys_hint(strings: Option<&StringTable>) -> String {
    strings
        .and_then(|table| table.get("OAG_TAG_ENTRY_HINT_KEYS"))
        .unwrap_or(
            "LEFT/RIGHT CELL   UP/DOWN GLYPH   BACKSPACE DELETE   ENTER ACCEPT   ESCAPE CANCEL",
        )
        .to_string()
}

/// What a pad calls the buttons the two prompt hints name, where the disc's words are not its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ButtonNames {
    pub accept: &'static str,
    pub delete: &'static str,
    pub back: &'static str,
}

impl ButtonNames {
    /// [`tag_entry_hint`]'s `line` with this pad's names in it.
    #[must_use]
    pub fn tag_entry_hint(&self, line: &str) -> String {
        let accept = format!("{}/START", self.accept);
        with_keys(line, &[None, None, Some(&accept), Some(self.back)])
    }

    /// [`keyboard_hint`]'s `line` with this pad's names in it.
    #[must_use]
    pub fn keyboard_hint(&self, line: &str) -> String {
        with_keys(
            line,
            &[Some(self.accept), Some(self.delete), None, Some(self.back)],
        )
    }
}

/// `line` with the key, the first word, of entry `i` replaced by `keys[i]`. An entry is `KEY WORD`
/// in every language, so the words stay the language's own.
fn with_keys(line: &str, keys: &[Option<&str>]) -> String {
    line.split("   ")
        .map(str::trim)
        .enumerate()
        .map(
            |(index, entry)| match (keys.get(index).copied().flatten(), entry.split_once(' ')) {
                (Some(key), Some((_, word))) => format!("{key} {word}"),
                _ => entry.to_string(),
            },
        )
        .collect::<Vec<_>>()
        .join("   ")
}

/// The entries of a hint line the strings word as `KEY WORD   KEY WORD   ...` (three spaces between
/// entries, in every language), each paired with the press the entry names, by position. A line
/// with more entries than presses leaves the rest words only.
pub fn legend_entries(
    line: &str,
    presses: &[Option<oag_ui::hints::Press>],
) -> Vec<oag_ui::hints::Entry> {
    line.split("   ")
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .enumerate()
        .map(|(index, entry)| {
            let press = presses.get(index).copied().flatten();
            oag_ui::hints::Entry::new(press, entry).after(if index == 0 { "" } else { "   " })
        })
        .collect()
}

/// The presses of [`keyboard_hint`]'s entries: type, delete, accept, cancel.
pub fn keyboard_hint_presses(back: Button) -> [Option<oag_ui::hints::Press>; 4] {
    use oag_ui::hints::Press::Button as B;
    [
        Some(B(Button::Cross)),
        Some(B(Button::Square)),
        Some(B(Button::Start)),
        Some(B(back)),
    ]
}

/// The presses of [`tag_entry_hint`]'s entries: cell and glyph name directions (no one control),
/// then accept, then cancel.
pub fn tag_entry_hint_presses(back: Button) -> [Option<oag_ui::hints::Press>; 4] {
    use oag_ui::hints::Press::Button as B;
    [None, None, Some(B(Button::Cross)), Some(B(back))]
}

/// The presses of [`keyboard_keys_hint`]'s entries: delete, accept, cancel.
pub fn keyboard_keys_hint_presses() -> [Option<oag_ui::hints::Press>; 3] {
    use oag_ui::hints::Press::{Button as B, Escape};
    [
        Some(B(Button::Square)),
        Some(B(Button::Start)),
        Some(Escape),
    ]
}

/// The presses of [`tag_entry_keys_hint`]'s entries.
pub fn tag_entry_keys_hint_presses() -> [Option<oag_ui::hints::Press>; 5] {
    let [delete, accept, cancel] = keyboard_keys_hint_presses();
    [None, None, delete, accept, cancel]
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    /// The keyboard and tag-entry hints name the Back button, uppercase, in the language.
    #[test]
    fn the_keyboard_hints_name_the_back_button_and_leave_no_placeholder() {
        let none = None;
        for back in [Button::Circle, Button::Triangle] {
            let word = back.to_string().to_uppercase();
            assert!(keyboard_hint(none, back).ends_with(&format!("{word} CANCEL")));
            assert!(tag_entry_hint(none, back).ends_with(&format!("{word} CANCEL")));
        }
    }

    /// A pad with its own button names keeps each language's words.
    #[test]
    fn a_pad_names_its_own_buttons_in_every_language() {
        let names = ButtonNames {
            accept: "A",
            delete: "Y",
            back: "B",
        };
        for (language, file) in [
            (
                "english",
                include_str!("../../../../assets/ui/strings/english.toml"),
            ),
            (
                "french",
                include_str!("../../../../assets/ui/strings/french.toml"),
            ),
            (
                "german",
                include_str!("../../../../assets/ui/strings/german.toml"),
            ),
            (
                "portuguesebr",
                include_str!("../../../../assets/ui/strings/portuguesebr.toml"),
            ),
        ] {
            let line = |id: &str| {
                file.lines()
                    .find_map(|line| line.strip_prefix(&format!("{id} = {{ text = \"")))
                    .and_then(|rest| rest.split('"').next())
                    .unwrap_or_else(|| panic!("{language} has no {id}"))
                    .replace("%s", "CIRCLE")
            };
            let words = |line: &str| -> Vec<String> {
                line.split("   ")
                    .filter_map(|entry| entry.split_once(' '))
                    .map(|(_, word)| word.to_string())
                    .collect()
            };
            let keys = |line: &str| -> Vec<String> {
                line.split("   ")
                    .filter_map(|entry| entry.split_once(' '))
                    .map(|(key, _)| key.to_string())
                    .collect()
            };
            let grid = line("OAG_KEYBOARD_HINT");
            let named = names.keyboard_hint(&grid);
            assert_eq!(
                keys(&named),
                ["A", "Y", "START", "B"],
                "{language}: {named}"
            );
            assert_eq!(words(&named), words(&grid), "{language}: {named}");
            let row = line("OAG_TAG_ENTRY_HINT");
            let named = names.tag_entry_hint(&row);
            assert_eq!(keys(&named)[2..], ["A/START", "B"], "{language}: {named}");
            assert_eq!(keys(&named)[..2], keys(&row)[..2], "{language}: {named}");
            assert_eq!(words(&named), words(&row), "{language}: {named}");
        }
    }

    /// Each language's keyboard line splits into four entries, and the ones that name a control are
    /// the presses of that control (the cell and glyph entries of the tag row name no one).
    #[test]
    fn the_keyboard_and_tag_hint_entries_carry_the_presses_of_their_keys() {
        use oag_ui::hints::Press::Button as B;
        let presses = |entries: &[oag_ui::hints::Entry]| {
            entries.iter().map(|entry| entry.press).collect::<Vec<_>>()
        };
        for back in [Button::Circle, Button::Triangle] {
            let keyboard = legend_entries(&keyboard_hint(None, back), &keyboard_hint_presses(back));
            assert_eq!(
                presses(&keyboard),
                [
                    Some(B(Button::Cross)),
                    Some(B(Button::Square)),
                    Some(B(Button::Start)),
                    Some(B(back))
                ]
            );
            assert!(keyboard[3].text.ends_with("CANCEL"));
            let tag = legend_entries(&tag_entry_hint(None, back), &tag_entry_hint_presses(back));
            assert_eq!(
                presses(&tag),
                [None, None, Some(B(Button::Cross)), Some(B(back))]
            );
        }
    }

    /// A keyboard player's lines name the keys that act with a prompt open, in every language,
    /// and each entry's click is the press its words say.
    #[test]
    fn the_keyboard_players_lines_name_keys_and_press_what_they_say() {
        use oag_ui::hints::Press::{Button as B, Escape};
        for (language, escape, file) in [
            (
                "english",
                "ESCAPE",
                include_str!("../../../../assets/ui/strings/english.toml"),
            ),
            (
                "french",
                "ÉCHAP",
                include_str!("../../../../assets/ui/strings/french.toml"),
            ),
            (
                "german",
                "ESC",
                include_str!("../../../../assets/ui/strings/german.toml"),
            ),
            (
                "portuguesebr",
                "ESC",
                include_str!("../../../../assets/ui/strings/portuguesebr.toml"),
            ),
        ] {
            let table = |id: &str| {
                let line = file
                    .lines()
                    .find(|line| line.starts_with(&format!("{id} = ")))
                    .unwrap_or_else(|| panic!("{language} has no {id}"));
                line.split('"').nth(1).expect("a quoted text").to_string()
            };
            let mut strings = StringTable::default();
            strings.merge(HashMap::from(
                ["OAG_KEYBOARD_HINT_KEYS", "OAG_TAG_ENTRY_HINT_KEYS"]
                    .map(|id| (id.to_string(), table(id))),
            ));
            let grid = legend_entries(
                &keyboard_keys_hint(Some(&strings)),
                &keyboard_keys_hint_presses(),
            );
            let tag = legend_entries(
                &tag_entry_keys_hint(Some(&strings)),
                &tag_entry_keys_hint_presses(),
            );
            assert_eq!(grid.len(), 3, "{language}");
            assert_eq!(tag.len(), 5, "{language}");
            for entries in [&grid[..], &tag[2..]] {
                for (entry, (key, press)) in entries.iter().zip([
                    ("BACKSPACE", B(Button::Square)),
                    ("ENTER", B(Button::Start)),
                    (escape, Escape),
                ]) {
                    assert!(entry.text.starts_with(key), "{language}: {}", entry.text);
                    assert_eq!(entry.press, Some(press), "{language}: {}", entry.text);
                }
            }
        }
    }
}
