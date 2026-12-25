//! `--skin-template` takes a team by the name the game shows
//! (`docs/gameplay/player-skins.md`, "A starting picture").

use oag_game::skin_template;

#[test]
#[ignore = "needs a disc image under data/images/"]
fn a_team_is_named_as_the_game_shows_it() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let image = image.to_str().expect("a UTF-8 path");
    let scratch = oag_testdata::scratch::dir("skin-template");
    // A name the archive spells with `_`, two it spells without the space or hyphen, and one
    // Ship Select shows under another id.
    for name in ["AG Systems", "Goteki 45", "EG-X", "feisar"] {
        let out = scratch.path().join("template.png");
        skin_template::write(image, &[], name, Some(&out))
            .unwrap_or_else(|why| panic!("{name}: {why:#}"));
        assert!(out.is_file(), "{name}");
        std::fs::remove_file(&out).expect("removing");
    }
    let why = skin_template::write(image, &[], "Nobody", Some(&scratch.path().join("x.png")))
        .expect_err("no such team");
    assert!(format!("{why:#}").contains("AG_Systems"), "{why:#}");
}
