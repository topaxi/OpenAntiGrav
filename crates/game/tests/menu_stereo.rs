//! The rows of the DISPLAY, 3D page (`docs/rendering/stereo.md`, "Wired").

use oag_ui::menu::{Definition, Menu, Value};

fn built_in() -> Definition {
    Definition::built_in(&oag_ui::language::StringTable::default())
        .expect("the built-in menu must parse")
}

/// The 3D rows are offered to a title with an eye law: HD's measured one and the others' (ours).
/// They take HD 02.30's own words where the disc has them.
#[test]
fn the_3d_rows_are_offered_where_there_is_an_eye_law() {
    let labels = |definition: &Definition| -> Vec<String> {
        definition
            .pages
            .iter()
            .flat_map(|page| page.entries.iter())
            .filter(|entry| {
                entry
                    .setting()
                    .is_some_and(|key| key.starts_with("stereo."))
            })
            .map(|entry| entry.label().to_string())
            .collect()
    };
    let empty = oag_ui::language::StringTable::default();
    let mut looks = *oag_hd::TITLE.looks;
    looks.stereo = None;
    let lawless = Box::leak(Box::new(oag_title::Title {
        looks: Box::leak(Box::new(looks)),
        ..*oag_hd::TITLE
    }));
    let mut definition = built_in();
    definition.adapt_stereo(lawless, &empty);
    assert_eq!(
        labels(&definition),
        Vec::<String>::new(),
        "a title with no law"
    );
    for title in [
        oag_pulse::TITLE,
        oag_pure::TITLE,
        oag_hd::TITLE,
        oag_omega::TITLE,
        oag_2048::TITLE,
    ] {
        let mut definition = built_in();
        definition.adapt_stereo(title, &empty);
        assert_eq!(
            labels(&definition),
            [
                "3D MODE",
                "3D DEPTH",
                "3D OUTPUT",
                "3D EYE ORDER",
                "3D BUTTON"
            ],
            "{}",
            title.name
        );
    }
    let mut definition = built_in();
    definition.adapt_stereo(oag_hd::TITLE, &empty);
    let mut disc = oag_ui::language::StringTable::default();
    disc.merge(
        [("3D", "3D"), ("3D_STRENGTH", "3D Power")]
            .into_iter()
            .map(|(id, text)| (id.to_string(), text.to_string()))
            .collect(),
    );
    definition.adapt_stereo(oag_hd::TITLE, &disc);
    assert_eq!(
        labels(&definition),
        ["3D", "3D Power", "3D OUTPUT", "3D EYE ORDER", "3D BUTTON"]
    );
}

/// While `3D MODE` is on, SCENERY SORT is greyed, shows `depth` over the player's stored
/// `original` and says why; with it off the player's choice is shown and can be moved.
#[test]
fn scenery_sort_is_pinned_at_depth_while_3d_is_on() {
    let definition = built_in();
    let page = definition
        .pages
        .iter()
        .position(|page| {
            page.entries
                .iter()
                .any(|entry| entry.setting() == Some("graphics.scenery_sort"))
        })
        .expect("a page with SCENERY SORT");
    let row = definition.pages[page]
        .entries
        .iter()
        .position(|entry| entry.setting() == Some("graphics.scenery_sort"))
        .expect("the row");
    let mut menu = Menu::new(definition);
    menu.seed(
        "graphics.scenery_sort",
        &Value::Text("original".to_string()),
    );
    for (mode, shows, pinned) in [("off", "original", false), ("on", "depth", true)] {
        menu.seed("stereo.mode", &Value::Text(mode.to_string()));
        let entry = menu.definition().pages[page].entries[row].clone();
        assert_eq!(
            menu.shown(&entry),
            Some(Value::Text(shows.to_string())),
            "{mode}"
        );
        assert_eq!(menu.is_disabled(&entry), pinned, "{mode}");
        assert_eq!(menu.warning(&entry).is_some(), pinned, "{mode}");
    }
}
