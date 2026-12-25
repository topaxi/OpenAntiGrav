//! What a support list's test checks, shared by the 3DS's and the PSP's.

use std::collections::BTreeSet;

use oag_ui::language::StringTable;
use oag_ui::menu::{Definition, Entry, For, Support, row_key};

/// The whole tree for Pulse, before any host's trims.
fn full() -> Definition {
    let target = For {
        title: oag_pulse::TITLE,
        platform: oag_assets::Platform::Psp,
        updated: false,
    };
    Definition::built_in_for(&StringTable::default(), Some(target)).expect("the tree")
}

/// The words of every row of Pulse's pause screens, each saying its own id.
pub fn pause_words() -> StringTable {
    let pause = oag_pulse::TITLE.pause_menu.expect("Pulse's pause screen");
    let words = std::iter::once(pause.heading)
        .chain(pause.screens.iter().flat_map(|screen| screen.rows).map(|row| row.word));
    let entries: String = words
        .map(|word| format!(r#"<Entry ID="{word}" String="{word}"/>"#))
        .collect();
    StringTable::from_xml(&format!("<Strings>{entries}</Strings>"))
}

/// Every key of the menu and of the pause screens is in `list`, and `list` names no other.
pub fn decides_every_row(list: &str) {
    let mut full = full();
    let pause = oag_pulse::TITLE.pause_menu.expect("Pulse's pause screen");
    for screen in pause.screens {
        let mut paused = self::full();
        let mode = pause
            .by_mode
            .iter()
            .find(|(_, name)| *name == screen.name)
            .map_or("single_race", |(mode, _)| mode);
        paused.open_on_pause_screen(pause, mode, &pause_words());
        let page = paused.page(oag_ui::menu::PAUSE_PAGE).expect("a pause page").clone();
        full.pages.push(page);
    }
    let support = Support::parse(list).expect("the list reads");
    let keys: BTreeSet<String> = full
        .pages
        .iter()
        .flat_map(|page| &page.entries)
        .filter_map(|entry| row_key(&full, entry))
        .collect();
    let undecided: Vec<&String> = keys.iter().filter(|key| !support.decided(key)).collect();
    assert!(
        undecided.is_empty(),
        "neither served nor lacked: {undecided:?}"
    );
    let stale: Vec<&str> = list
        .lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            matches!(words.next(), Some("serves" | "lacks")).then(|| words.next())?
        })
        .filter(|key| !keys.contains(*key))
        .collect();
    assert!(stale.is_empty(), "the menu has no such key: {stale:?}");
}

/// `page: LABEL` for every row a player reaches from the root of `definition`.
pub fn rows(definition: &Definition) -> Vec<String> {
    let mut rows = Vec::new();
    let mut pages = vec![definition.root];
    let mut at = 0;
    while at < pages.len() {
        let page = &definition.pages[pages[at]];
        for entry in &page.entries {
            rows.push(format!("{}: {}", page.id, entry.label()));
            if let Entry::Submenu { target, .. } = entry
                && !pages.contains(target)
            {
                pages.push(*target);
            }
        }
        at += 1;
    }
    rows
}
