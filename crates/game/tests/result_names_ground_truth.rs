//! What the built-in results table calls a computer opponent, over a real loaded race of each
//! title: its team, never its grid slot.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this project does not
//! ship. See `docs/architecture/adr/0006-no-copyrighted-content.md`.

use oag_gameplay::PlayerInputs;
use oag_raceplay as race;
use oag_ui::frontend::Draw;

/// A two-person single race whose people have crossed, read off the table it draws.
fn opponents_are_named(path: &str, views: u32) {
    let Some(image) = oag_testdata::image(path) else {
        return;
    };
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        mode: oag_race::Mode::SingleRace,
        views: views as _,
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the race");
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    oag_game::split_screen::apply(&mut race, views as _, oag_render::viewport::Cut::Horizontal);
    for seat in 0..views as usize {
        race.core.sim.world.race[seat].finished = true;
    }
    race.tick(&PlayerInputs::none());
    let board = race.core.results().expect("every person finished");
    assert_eq!(board.persons(), views as usize);

    let texts: Vec<String> = oag_game::scoreboard::draw_list(board, 12.0, None)
        .into_iter()
        .filter_map(|draw| match draw {
            Draw::Text { text, .. } => Some(text),
            _ => None,
        })
        .collect();
    let mut opponents = Vec::new();
    for row in board.rows.iter().filter(|row| !row.player) {
        let name = row
            .name
            .as_deref()
            .unwrap_or_else(|| panic!("{path}: slot {} has no name", row.slot));
        // A string table miss answers with the key itself, which is no name.
        assert!(!name.is_empty() && !name.contains('_'), "{path}: {name}");
        assert!(texts.contains(&name.to_uppercase()), "{path}: {name}");
        opponents.push(name.to_string());
    }
    assert!(!opponents.is_empty(), "{path}: nobody to name");
    assert!(
        !texts.iter().any(|text| text.starts_with("SLOT ")),
        "{path}: {texts:?}"
    );
    eprintln!("{path} ({views} people): {opponents:?}");
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn pulse_psp_names_its_opponents() {
    opponents_are_named("data/images/pulse-psp-eu.chd", 2);
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn pulse_names_its_opponents_with_four_people() {
    opponents_are_named("data/images/pulse-psp-eu.chd", 4);
}

#[test]
#[ignore = "needs data/images/pulse-ps2-eu.chd"]
fn pulse_ps2_names_its_opponents() {
    opponents_are_named("data/images/pulse-ps2-eu.chd", 2);
}

#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn pure_names_its_opponents() {
    opponents_are_named("data/images/pure-psp-eu.chd", 2);
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn hd_names_its_opponents() {
    opponents_are_named("data/images/hdfury-ps3-eu-dec.iso", 2);
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn vita_2048_names_its_opponents() {
    opponents_are_named("data/extracted/vita/PCSF00007", 2);
}

#[test]
#[ignore = "needs data/images/omega-ps4-eu.pkg"]
fn omega_names_its_opponents() {
    opponents_are_named("data/images/omega-ps4-eu.pkg", 2);
}
