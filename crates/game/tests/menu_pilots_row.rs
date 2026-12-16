//! OPTIONS lists no AI PILOTS row on any title, while the page itself still opens.

use oag_ui::language::StringTable;
use oag_ui::menu::{Definition, Entry, Menu};

fn rows_to_pilots(definition: &Definition) -> usize {
    let pilots = definition
        .pages
        .iter()
        .position(|page| page.id == "pilots")
        .expect("the pilots page is kept");
    definition
        .pages
        .iter()
        .flat_map(|page| &page.entries)
        .filter(|entry| matches!(entry, Entry::Submenu { target, .. } if *target == pilots))
        .count()
}

#[test]
fn no_title_lists_the_ai_pilots_row_and_the_page_still_opens() {
    let strings = StringTable::default();
    for (title, platform) in [
        (oag_pulse::TITLE, oag_assets::Platform::Psp),
        (oag_pulse::TITLE, oag_assets::Platform::Ps2),
        (oag_pure::TITLE, oag_assets::Platform::Psp),
        (oag_hd::TITLE, oag_assets::Platform::Ps3),
        (oag_2048::TITLE, oag_assets::Platform::Vita),
        (oag_omega::TITLE, oag_assets::Platform::Ps4),
    ] {
        let mut definition = Definition::built_in(&strings).expect("the built-in menu parses");
        assert_eq!(rows_to_pilots(&definition), 1, "the file links the page");
        oag_game::menu_tree::finish_definition(&mut definition, title, platform, &strings, &|_| {
            false
        });
        assert_eq!(rows_to_pilots(&definition), 0, "{}", title.name);
        assert!(Menu::new(definition).open("pilots"));
    }
}
