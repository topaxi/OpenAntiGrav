//! What a support list's test checks, shared by the 3DS's and the PSP's.

use std::collections::BTreeSet;

use oag_ui::language::StringTable;
use oag_raceplay::front::Offer;
use oag_raceplay::front::options::Options;
use oag_ui::menu::{Definition, Entry, For, Menu, Support, row_key};

/// A data folder's `choices.txt` with one of each.
pub const CHOICES: &str = "title\tWipeout Pulse\tWipeout Pulse\n\
                           mode\tsingle_race\tSINGLE RACE\n\
                           mode\ttime_trial\tTIME TRIAL\n\
                           kills\t5\t5\n\
                           circuit\t16_Track\tTALON\tData\\Environments\\16_Track\\track.vex\n\
                           team\tAssegai\tASSEGAI\n\
                           class\tVENOM\tVENOM\n\
                           weapons\tOn\tON\n\
                           weapons\tOff\tOFF\n";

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
    pause_words_saying("")
}

/// Every word of the pause screens, saying `prefix` and then itself.
pub fn pause_words_saying(prefix: &str) -> StringTable {
    let pause = oag_pulse::TITLE.pause_menu.expect("Pulse's pause screen");
    let words = std::iter::once(pause.heading).chain(
        pause
            .screens
            .iter()
            .flat_map(|screen| screen.rows)
            .map(|row| row.word),
    );
    let entries: String = words
        .map(|word| format!(r#"<Entry ID="{word}" String="{prefix}{word}"/>"#))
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

/// Every setting row a player reaches is one the port does something with: the race picks
/// or the OPTIONS rows take it, or it is one of `own`, which the port handles itself.
pub fn every_setting_row_does_something(definition: &Definition, own: &[&str]) {
    let mut menu = Menu::new(definition.clone());
    let offer = Offer::parse(CHOICES).expect("choices");
    let mut pick = offer.first();
    let mut options = Options::default();
    let mut idle = Vec::new();
    for entry in definition.pages.iter().flat_map(|page| &page.entries) {
        let Some(setting) = row_key(definition, entry)
            .and_then(|key| key.strip_prefix("setting:").map(str::to_owned))
        else {
            continue;
        };
        let taken = own.contains(&setting.as_str())
            || options.change(&setting, "25")
            || pick.change(
                &mut menu,
                oag_pulse::TITLE,
                (&offer.circuits, &Default::default()),
                &setting,
                String::new(),
            );
        if !taken {
            idle.push(setting);
        }
    }
    assert!(idle.is_empty(), "shown and nothing takes them: {idle:?}");
}
