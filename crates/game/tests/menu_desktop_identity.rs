//! The desktop serves every row: adapting a title's tree to it leaves what the
//! screen trims alone left (`docs/architecture/menus.md`, "A host that serves
//! less").

use oag_assets::Platform;
use oag_game::menu_tree::mods_menu;
use oag_game::mods::Mods;
use oag_ui::menu::{Entry, Support};

fn rows(entries: &[Entry]) -> Vec<String> {
    entries.iter().map(|entry| format!("{entry:?}")).collect()
}

#[test]
fn a_desktop_keeps_every_row_of_every_titles_tree_in_order() {
    let titles: [(&'static oag_title::Title, Platform); 6] = [
        (oag_pulse::TITLE, Platform::Psp),
        (oag_pulse::TITLE, Platform::Ps2),
        (oag_pure::TITLE, Platform::Psp),
        (oag_hd::TITLE, Platform::Ps3),
        (oag_omega::TITLE, Platform::Ps4),
        (oag_2048::TITLE, Platform::Vita),
    ];
    let mods = Mods::load_from(&[], &oag_game::settings::Mods::default()).expect("the extras");
    for (title, platform) in titles {
        let (built, _, _) = mods_menu(&mods, None, title, platform, false).expect("builds");
        let mut screens = built.clone();
        screens.drop_rows_picked_on_screen(title);
        let mut desktop = built;
        desktop.adapt_to_host(title, &Support::desktop());
        for (was, is) in screens.pages.iter().zip(&desktop.pages) {
            let shown: Vec<Entry> = was
                .entries
                .iter()
                .zip(&was.meta)
                .filter(|(_, meta)| !meta.only_where_named)
                .map(|(entry, _)| entry.clone())
                .collect();
            assert_eq!(rows(&is.entries), rows(&shown), "{title:?} page {}", was.id);
        }
        assert_eq!(screens.pages.len(), desktop.pages.len());
    }
}
