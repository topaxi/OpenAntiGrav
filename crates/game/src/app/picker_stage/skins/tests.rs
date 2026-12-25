use oag_livery::user_skin::{Listing, UserSkin};

use super::*;

fn skin(name: &str, len: u64) -> UserSkin {
    UserSkin {
        name: name.to_string(),
        path: format!("/skins/{name}.png").into(),
        stamp: [(len, None), (0, None)],
        info: Default::default(),
        hull: None,
    }
}

fn pairs(rows: &[(&str, &str)]) -> Vec<(String, String)> {
    rows.iter()
        .map(|(a, b)| ((*a).to_string(), (*b).to_string()))
        .collect()
}

#[test]
fn a_new_list_replaces_the_players_rows_and_keeps_the_teams() {
    let variants = pairs(&[("", "Classic"), ("Alternative", "Alt"), ("user:Old", "Old")]);
    let paints = pairs(&[
        ("Alternative", "a.dat"),
        ("user:Old", "user:/skins/Old.png"),
    ]);

    let (variants, paints) = with_own(variants, paints, &[&skin("New", 1)]);

    assert_eq!(
        variants,
        pairs(&[("", "Classic"), ("Alternative", "Alt"), ("user:New", "New")])
    );
    assert_eq!(
        paints,
        pairs(&[
            ("Alternative", "a.dat"),
            ("user:New", "user:/skins/New.png")
        ])
    );
}

#[test]
fn a_saved_file_changes_its_stamp_and_no_other() {
    let listing = |len| Listing::from([("Feisar".to_string(), vec![skin("A", len), skin("B", 1)])]);
    let (before, after) = (listing(1), listing(2));

    assert_ne!(
        stamp_of(&before, "Feisar", "user:A"),
        stamp_of(&after, "Feisar", "user:A")
    );
    assert_eq!(
        stamp_of(&before, "Feisar", "user:B"),
        stamp_of(&after, "Feisar", "user:B")
    );
    assert_eq!(stamp_of(&after, "Qirex", "user:A"), None);
}
