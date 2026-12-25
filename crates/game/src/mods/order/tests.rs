use super::*;

/// A mod as the order sees one: its id, and its date when it is a texture pack.
type Made = (&'static str, PackDate);

const PLAIN: PackDate = None;

fn dated(year: u32) -> PackDate {
    Some(Some((year, 1, 1)))
}

fn arranged(mods: &[Made], chosen: &[&str]) -> Vec<&'static str> {
    let mut mods = mods.to_vec();
    let chosen: Vec<String> = chosen.iter().map(ToString::to_string).collect();
    arrange(&mut mods, |m| m.0, |m| m.1, &chosen);
    mods.into_iter().map(|m| m.0).collect()
}

#[test]
fn packs_go_newest_first_in_the_places_packs_hold() {
    let mods = [
        ("rules", PLAIN),
        ("old", dated(2024)),
        ("tracks", PLAIN),
        ("undated", Some(None)),
        ("new", dated(2026)),
    ];
    assert_eq!(
        arranged(&mods, &[]),
        ["rules", "new", "tracks", "old", "undated"]
    );
}

#[test]
fn the_players_order_wins_over_dates() {
    let mods = [("a", dated(2026)), ("b", dated(2024)), ("c", PLAIN)];
    assert_eq!(arranged(&mods, &["c", "b", "a"]), ["c", "b", "a"]);
}

/// A mod installed after the player ordered theirs stands where it would have by default,
/// and one that is gone leaves no hole.
#[test]
fn a_new_mod_keeps_its_default_place_and_a_removed_one_does_nothing() {
    let chosen = ["b", "gone", "a"];
    let mods = [
        ("a", dated(2024)),
        ("b", dated(2025)),
        ("newer", dated(2026)),
    ];
    assert_eq!(arranged(&mods, &chosen), ["newer", "b", "a"]);
}

#[test]
fn a_move_puts_the_mod_at_its_new_place() {
    let ids: Vec<String> = ["a", "b", "c"].map(String::from).to_vec();
    assert_eq!(moved(&ids, "c", 1).unwrap(), ["c", "a", "b"]);
    assert_eq!(moved(&ids, "a", 3).unwrap(), ["b", "c", "a"]);
    assert_eq!(moved(&ids, "a", 9).unwrap(), ["b", "c", "a"]);
    assert_eq!(moved(&ids, "b", 2), None, "already there");
    assert_eq!(moved(&ids, "z", 1), None);
}
