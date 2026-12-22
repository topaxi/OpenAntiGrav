//! The 3D rows of the DISPLAY page (`docs/rendering/stereo.md`, "Wired").

use oag_ui::menu::Definition;

fn built_in() -> Definition {
    Definition::built_in(&oag_ui::language::StringTable::default())
        .expect("the built-in menu must parse")
}

/// The 3D rows are HD's alone, the one title with an eye law, and take HD 02.30's own words
/// where the disc has them.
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
    for title in [
        oag_pulse::TITLE,
        oag_pure::TITLE,
        oag_2048::TITLE,
        oag_omega::TITLE,
    ] {
        let mut definition = built_in();
        definition.adapt_stereo(title, &empty);
        assert_eq!(labels(&definition), Vec::<String>::new(), "{}", title.name);
    }
    let mut definition = built_in();
    definition.adapt_stereo(oag_hd::TITLE, &empty);
    assert_eq!(
        labels(&definition),
        ["3D MODE", "3D POWER", "3D OUTPUT", "3D EYE ORDER"]
    );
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
        ["3D", "3D Power", "3D OUTPUT", "3D EYE ORDER"]
    );
}
