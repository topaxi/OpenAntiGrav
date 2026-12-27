//! Pulse PSP's Multiplayer Tags on a real circuit: a two-person race puts each person's name
//! over the other's craft, and the option off puts nothing.
//!
//! The law is `oag_hud::player_tags` (`docs/ghidra/functions/psp-pulse-usa/hud-game-options.md`).
//! This is the other half: that the option reaches the readout of a race that is loaded for real.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game player_tags_ground_truth:: --run-ignored all
//! ```

use oag_gameplay::PlayerInputs;
use oag_raceplay as race;

const IMAGE: &str = "data/images/pulse-psp-usa.chd";

fn two_people(tags: bool) -> Option<race::Race> {
    let image = oag_testdata::image(IMAGE)?;
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::TimeTrial,
        views: 2,
        opponents: true,
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the race");
    assert!(
        loaded.view.track_sections.is_some(),
        "the circuit's section rows did not reach the view, so the tag gate would be off"
    );
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    oag_game::split_screen::apply(&mut race, 2, oag_render::viewport::Cut::Horizontal);
    race.set_player_tags(tags);
    race.set_player_tag_law(oag_pulse::TITLE.hud.player_tags.map(|tags| tags.law));
    Some(race)
}

/// Pure's own tags: its `MPTag_HUD.xml` faces them and its law prints three characters of the
/// name, over a person up to 300 units off.
#[test]
#[ignore = "needs data/images/pure-psp-usa.chd"]
fn pures_two_people_are_tagged_with_three_letters_of_their_name() {
    let Some(image) = oag_testdata::image("data/images/pure-psp-usa.chd") else {
        return;
    };
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::TimeTrial,
        views: 2,
        opponents: true,
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the race");
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    oag_game::split_screen::apply(&mut race, 2, oag_render::viewport::Cut::Horizontal);
    race.set_player_tags(true);
    race.set_player_tag_law(oag_pure::TITLE.hud.player_tags.map(|tags| tags.law));
    race.core
        .set_person_names(vec!["adalovelace".into(), "gracehopper".into()]);
    let seen = tags_seen(&mut race);
    assert!(
        seen.iter()
            .any(|(viewer, name, _)| *viewer == 0 && name == "gra"),
        "view 0 never tags the second person: {seen:?}"
    );
    assert!(
        seen.iter().all(|(_, name, _)| name.chars().count() == 3),
        "{seen:?}"
    );

    // With no name given, three letters of `Player N` would say the same for everyone.
    race.core.set_person_names(Vec::new());
    let unnamed = tags_seen(&mut race);
    assert!(
        unnamed
            .iter()
            .any(|(viewer, name, _)| *viewer == 0 && name == "P2"),
        "{unnamed:?}"
    );

    let mut archives = oag_pure::open(&image.display().to_string()).expect("open");
    let entry = oag_pure::TITLE.hud.player_tags.expect("Pure's tags").layout;
    let composed = oag_hud::compose(entry, |path| archives.read_name(path).ok())
        .expect("Pure's MPTag_HUD.xml composes");
    assert!(composed.layout.label("PlrTag0").is_some());
}

/// Every tag either view shows over ten seconds of racing: `(viewer, name, alpha)`.
fn tags_seen(race: &mut race::Race) -> Vec<(usize, String, f32)> {
    let mut seen = Vec::new();
    for _ in 0..600 {
        race.tick(&PlayerInputs::none());
        for viewer in 0..2 {
            for tag in race.readout_for(viewer).player_tags {
                seen.push((viewer, tag.name, tag.alpha));
            }
        }
    }
    seen
}

#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn the_option_on_names_each_person_over_the_other_and_off_names_nobody() {
    let Some(mut on) = two_people(true) else {
        return;
    };
    let seen = tags_seen(&mut on);
    assert!(
        !seen.is_empty(),
        "no tag was ever visible with the option on"
    );
    assert!(
        seen.iter()
            .any(|(viewer, name, _)| *viewer == 0 && name == "Player 2"),
        "view 0 never names the second person: {seen:?}"
    );
    assert!(
        seen.iter().all(|(viewer, name, alpha)| {
            *alpha > 0.0
                && *alpha <= 1.0
                && (*viewer, name.as_str()) != (0, "Player 1")
                && (*viewer, name.as_str()) != (1, "Player 2")
        }),
        "a view tags its own craft or draws an invisible tag: {seen:?}"
    );

    let mut off = two_people(false).unwrap();
    assert_eq!(
        tags_seen(&mut off),
        Vec::new(),
        "tags drew with the option off"
    );
}

/// The lobby's names win over the stop-gap `Player N`.
#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn a_lobby_name_replaces_the_stop_gap() {
    let Some(mut race) = two_people(true) else {
        return;
    };
    race.core
        .set_person_names(vec!["ada".into(), "grace".into()]);
    let seen = tags_seen(&mut race);
    assert!(
        seen.iter()
            .any(|(viewer, name, _)| *viewer == 0 && name == "grace")
    );
    assert!(seen.iter().all(|(_, name, _)| name != "Player 2"));
}

/// The stored player name is the tag over seat 1's craft in the other seat's view; seat 2 has
/// none stored and keeps `Player 2`, and a player with no name stored keeps `Player 1`.
#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn the_stored_name_is_seat_ones_tag_and_seat_two_keeps_its_stop_gap() {
    let Some(mut named) = two_people(true) else {
        return;
    };
    let player = oag_ui_screens::player::Player {
        name: "Ada".into(),
        ..Default::default()
    };
    oag_game::split_screen::name_first_seat(&mut named, &player, &oag_pulse::TITLE.profile);
    assert_eq!(
        named.core.player_slot(),
        0,
        "seat 1 is the grid's first slot"
    );
    assert_eq!(named.core.tag_name(0), "Ada");
    assert_eq!(named.core.tag_name(1), "Player 2");
    // View 1 does not have seat 1's craft in frame in this fixture, so the drawn tag over it is
    // checked on a captured frame (`split_screen_ground_truth`); here the name it would carry.
    let seen = tags_seen(&mut named);
    assert!(
        seen.iter()
            .any(|(viewer, name, _)| *viewer == 0 && name == "Player 2"),
        "view 0 lost seat 2's stop gap: {seen:?}"
    );

    let mut blank = two_people(true).unwrap();
    oag_game::split_screen::name_first_seat(
        &mut blank,
        &oag_ui_screens::player::Player::default(),
        &oag_pulse::TITLE.profile,
    );
    assert_eq!(blank.core.tag_name(0), "Player 1");
    assert_eq!(blank.core.tag_name(1), "Player 2");

    // A title that keeps no name (2048, Omega) is not named from the shared one.
    let mut other = two_people(true).unwrap();
    oag_game::split_screen::name_first_seat(&mut other, &player, &oag_2048::TITLE.profile);
    assert_eq!(other.core.tag_name(0), "Player 1");
}

/// The face the tags are drawn in comes off the disc's `MPTag_HUD.xml`, and the eight labels
/// share it.
#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn the_eight_plrtag_labels_share_one_face() {
    let Some(image) = oag_testdata::image(IMAGE) else {
        return;
    };
    let mut archives = oag_pulse::open(&image.display().to_string()).expect("open");
    let composed = oag_hud::compose(oag_pulse::hud::layouts::MP_TAG, |path| {
        archives.read_name(path).ok()
    })
    .expect("MPTag_HUD.xml composes");
    let first = composed.layout.label("PlrTag0").expect("PlrTag0").clone();
    for n in 1..8 {
        let label = composed.layout.label(&format!("PlrTag{n}")).expect("label");
        assert_eq!(
            (label.font, label.scale, label.align, label.color),
            (first.font, first.scale, first.align, first.color),
            "PlrTag{n}"
        );
    }
}
