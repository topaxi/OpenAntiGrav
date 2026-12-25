//! Of two mods that set one thing the first in load order wins, and `[mods] order` changes
//! which one that is (`docs/tools/mods.md`, "Mod order").

use std::path::Path;

use oag_game::mods::Mods;

/// A mod `id` in its own folder, naming itself in the string `TEST_WINNER`.
fn folder(base: &Path, id: &str) {
    let root = base.join(id);
    std::fs::create_dir_all(root.join("strings")).unwrap();
    std::fs::write(
        root.join("oag-mod.toml"),
        format!(
            "toml-schema = {{ location = \"https://openantigrav.pages.dev/mods/schemas/v1/mod.tosd\", \
             version = \"1.0.0\" }}\n\n[mod]\nid = \"{id}\"\nname = \"{id}\"\nversion = \"1.0.0\"\n\
             authors = [\"A. Modder\"]\nlicense = \"CC0-1.0\"\ndescription = \"One string.\"\n"
        ),
    )
    .unwrap();
    std::fs::write(
        root.join("strings/english.toml"),
        format!("[strings]\nTEST_WINNER = {{ text = \"{id}\", human = true }}\n"),
    )
    .unwrap();
}

/// The winner of `TEST_WINNER`, and the mods the MODS page lists, under the player's `order`.
fn built(base: &Path, order: &[&str]) -> (String, Vec<String>) {
    let switches = oag_game::settings::Mods {
        order: order.iter().map(ToString::to_string).collect(),
        ..Default::default()
    };
    let mods = Mods::load_from(&[base.to_path_buf()], &switches).unwrap();
    let built = mods.build(oag_ui::menu::BUILT_IN, None, None).unwrap();
    let listed = built.listing.iter().skip(1).map(|m| m.id.clone()).collect();
    (
        built.strings.get_or_fallback("TEST_WINNER", "").to_string(),
        listed,
    )
}

#[test]
fn the_first_in_load_order_wins_a_string_and_the_player_chooses_which_is_first() {
    let base = oag_testdata::scratch::dir("mods-order");
    folder(&base, "test.a");
    folder(&base, "test.b");

    let (winner, listed) = built(&base, &[]);
    assert_eq!(listed, ["test.a", "test.b"], "search order");
    assert_eq!(winner, "test.a");

    let (winner, listed) = built(&base, &["test.b", "test.a"]);
    assert_eq!(listed, ["test.b", "test.a"]);
    assert_eq!(winner, "test.b");
}
