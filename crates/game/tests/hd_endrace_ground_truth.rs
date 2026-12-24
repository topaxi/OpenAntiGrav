//! Races a full single race on a real Wipeout HD/Fury circuit until the flag
//! falls, then reads that title's own `EndRace Results`/`EndRace Menu` off
//! the same disc and draws them from the finished race's own board - the
//! end-to-end path `Session::build_endrace`/`EndRaceRuntime` drive live,
//! minus the GPU device neither needs to reach here.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this
//! project does not ship. See
//! `docs/architecture/adr/0006-no-copyrighted-content.md`.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game --run-ignored all \
//!     hd_endrace_ground_truth
//! ```
//!
//! # Why this stops short of `EndRaceRuntime`
//!
//! `crate::app::race_stage::endrace::EndRaceRuntime` and
//! `crate::app::session::endrace::Session::build_endrace` are the binary
//! crate's own (`crates/game/src/app/`), not `[lib]` `oag_game`'s - a
//! `crates/game/tests/*.rs` integration test only ever sees the library, the
//! same reason every other ground-truth file in this directory reaches for
//! `oag_raceplay`/`oag_game::endrace` rather than `crate::app::*`. What
//! those two hold beyond what this test exercises is thin, GPU-touching
//! glue: opening a renderer. The `Board` rows become `FieldRow`s in
//! `oag_game::results_tables`, which has its own fast, disc-free unit tests and
//! is called here directly. This test is the disc-backed half: a real race, a real board, a
//! real `EndRace_Definition.xml`, and a real draw list built from both.

use std::path::PathBuf;

use oag_gameplay::PlayerInputs;
use oag_raceplay as race;

/// The same generous "did it ever finish" bound
/// `race_finish_ground_truth.rs` uses, for the same reason.
const CAP: u64 = 30_000;

fn image() -> Option<PathBuf> {
    oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso")
}

/// A single race on HD's own default circuit and team - both resolved from
/// [`oag_title::RaceDefaults`] the same way a bare `--race hdfury...iso
/// --mode single_race` does, which is what a live cold walk into `RACE
/// CAMPAIGN` confirmed reaches a real, playing race (`docs/ui/campaign-screens.md`'s
/// 2026-09-21 live entry).
fn autopiloted_hd_race() -> Option<race::Race> {
    let image = image()?;
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        mode: oag_race::Mode::SingleRace,
        // Weapons off: both tests read the Results screen, and a weapon hit that destroys the
        // autopilot ends the race without the line (`docs/gameplay/ai.md`, "Opponents raise a
        // held Shield").
        weapons_override: Some(false),
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the race");
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    race.core.sim.set_autopilot(true);
    Some(race)
}

fn race_to_the_flag(race: &mut race::Race) {
    while !race.core.sim.finished() && race.core.sim.world.tick < CAP {
        race.tick(&PlayerInputs::none());
    }
    assert!(
        race.core.sim.finished(),
        "the race was still running after {CAP} ticks; the player reached lap {} of {:?}",
        race.core.sim.world.primary_race().lap,
        race.core.sim.world.laps_target()
    );
}

/// Opens the disc fresh the way `Session::build_endrace` does - a second,
/// independent open from the one `race::load` already made, since that is
/// what the live flow actually does (the archives a race scene loaded
/// meshes from are not the ones `oag_game::endrace::load` reads screens
/// through).
fn open_hd_archives(source: &str) -> oag_assets::Archives {
    oag_source::title::open_source(source, Vec::new(), Vec::new())
        .expect("HD's own disc opens")
        .archives
}

/// The full path: a real HD race, driven to its own finish, reaches
/// `EndRace Results` with the field populated - the whole field, not only
/// the player, at real positions with real times, off the real disc's own
/// `EndRace_Definition.xml`.
#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn a_finished_hd_race_reaches_endrace_results_with_the_field_populated() {
    let Some(mut race) = autopiloted_hd_race() else {
        return;
    };
    race_to_the_flag(&mut race);

    let board = race
        .core
        .results()
        .expect("a finished race has results")
        .clone();
    assert!(!board.rows.is_empty(), "the board should carry the field");
    assert!(
        board.rows.iter().any(|row| row.player),
        "the player's own row should be on the board"
    );

    let rows = oag_game::results_tables::field_rows(
        Some(&board),
        &oag_game::results_tables::team_keys(oag_hd::TITLE, race.core.slot_teams()),
    );
    let model = oag_ui_screens::endrace::FieldResults {
        detonator: None,
        zone_run: None,
        lap_table: None,
        loyalty: None,
        headline: oag_ui_screens::endrace::Headline::Position(
            rows.iter()
                .find(|row| row.player)
                .map(|row| row.place)
                .unwrap_or(1),
        ),
        rows,
    };

    let source = image()
        .expect("checked by autopiloted_hd_race")
        .display()
        .to_string();
    let mut archives = open_hd_archives(&source);
    let strings = english(&mut archives);
    let base = oag_hud::sprite::Sheet::default();
    let screens = oag_game::endrace::load(
        &mut archives,
        &strings,
        oag_ui_screens::picker::FaceScales::default(),
        oag_hd::endrace::AUTHORED_GRID,
        &base,
        &[],
        oag_hd::TITLE,
    )
    .expect("HD's own EndRace Results/Menu read off the real disc");
    // `DATA02`'s copy (the served one) authors `EndRace Rewards`, so the
    // layout reads - drawn only by `--menu-page`, never by the live flow,
    // since the original never enters it (see `EndRaceScreens::rewards`).
    assert!(
        screens.rewards.is_some(),
        "DATA02's own EndRace_Definition.xml authors EndRace Rewards"
    );

    let skin = oag_ui::menu::Skin::new(
        oag_hd::frontend::FRONT_END
            .menu
            .expect("HD authors a MenuSkin"),
        oag_display::space::Space::PSP,
        22.0,
    );
    let layers = oag_ui_screens::endrace::hd::hd_results_draw_list(
        &model,
        &screens.results,
        &skin,
        &oag_ui::menu::Frame::default(),
        &strings,
        None,
        false,
        &|_| None,
    );
    let texts: Vec<String> = layers.body.iter().filter_map(drawn_text).collect();

    let player_place = board
        .rows
        .iter()
        .find(|row| row.player)
        .expect("the player's own row")
        .place;
    assert!(
        texts.contains(&player_place.to_string()),
        "the player's own place ({player_place}) should be drawn: {texts:?}"
    );
    // Every craft's row names its team (`Grid1.r`), as the disc's own string table
    // spells it, and the ones still racing say `ER_RACING`: the whole-field grid,
    // not only the player's line.
    for row in &board.rows {
        let team = oag_title::team::listed_id(
            oag_hd::TITLE.teams,
            &race.core.slot_teams()[usize::from(row.slot)],
        );
        let shown = strings.get_or_id(team);
        assert!(
            texts.iter().any(|text| text == shown),
            "slot {} ({team}) should be named {shown:?}: {texts:?}",
            row.slot
        );
        assert_ne!(shown, team, "{team} resolves through HD's own strings");
    }
    let racing = strings.get_or_id("ER_RACING");
    for row in board.rows.iter().filter(|row| row.finish_tick.is_none()) {
        assert!(
            texts.iter().any(|text| text == racing),
            "place {} was still racing: {texts:?}",
            row.place
        );
    }
}

/// What `EndRace Results` draws for `board`: the text of every cell, off the real definition.
fn results_texts(
    board: &oag_raceplay::scoreboard::Board,
    race: &race::Race,
    screens: &oag_game::endrace::EndRaceScreens,
    strings: &oag_ui::language::StringTable,
) -> Vec<String> {
    let rows = oag_game::results_tables::field_rows(
        Some(board),
        &oag_game::results_tables::team_keys(oag_hd::TITLE, race.core.slot_teams()),
    );
    let model = oag_ui_screens::endrace::FieldResults {
        detonator: None,
        zone_run: None,
        lap_table: None,
        loyalty: None,
        headline: oag_ui_screens::endrace::Headline::Position(
            board.player().map_or(1, |row| row.place),
        ),
        rows,
    };
    let skin = oag_ui::menu::Skin::new(
        oag_hd::frontend::FRONT_END
            .menu
            .expect("HD authors a MenuSkin"),
        oag_display::space::Space::PSP,
        22.0,
    );
    oag_ui_screens::endrace::hd::hd_results_draw_list(
        &model,
        &screens.results,
        &skin,
        &oag_ui::menu::Frame::default(),
        strings,
        None,
        false,
        &|_| None,
    )
    .body
    .iter()
    .filter_map(drawn_text)
    .collect()
}

/// The field keeps finishing behind the Results screen: the autopilot crosses first, the board is
/// taken with the rest `RACING`, and as the field runs on (`Race::tick_finished`, the frame
/// loop's own step) a craft that crosses gets its time on the drawn screen where `ER_RACING`
/// stood. Real circuit, real definition, real strings.
#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn a_craft_that_crosses_behind_the_results_screen_replaces_racing_with_its_time() {
    let Some(mut race) = autopiloted_hd_race() else {
        return;
    };
    race_to_the_flag(&mut race);
    assert!(
        race.core.sim.runs_on_after_the_line(),
        "the autopilot crossed the line"
    );
    let first = race
        .core
        .results()
        .expect("a finished race has results")
        .clone();
    let racing_at_the_flag = first.rows.iter().filter(|row| !row.finished()).count();
    assert!(
        racing_at_the_flag > 0,
        "nobody is left to finish after the player"
    );

    let source = image().expect("checked above").display().to_string();
    let mut archives = open_hd_archives(&source);
    let strings = english(&mut archives);
    let screens = oag_game::endrace::load(
        &mut archives,
        &strings,
        oag_ui_screens::picker::FaceScales::default(),
        oag_hd::endrace::AUTHORED_GRID,
        &oag_hud::sprite::Sheet::default(),
        &[],
        oag_hd::TITLE,
    )
    .expect("HD's own EndRace Results read off the real disc");
    let racing = strings.get_or_id("ER_RACING").to_string();
    let before = results_texts(&first, &race, &screens, &strings);
    assert_eq!(
        before.iter().filter(|text| **text == racing).count(),
        racing_at_the_flag
    );

    let hash_at_the_flag = race.core.sim.state_hash();
    let mut shown = first.clone();
    let revision = race.core.results_revision();
    for _ in 0..CAP {
        race.tick_finished();
        if race.core.results_revision() != revision
            && race.core.results().is_some_and(|board| {
                board.rows.iter().filter(|row| !row.finished()).count() < racing_at_the_flag
            })
        {
            shown = race.core.results().expect("a board").clone();
            break;
        }
    }
    let now_racing = shown.rows.iter().filter(|row| !row.finished()).count();
    assert!(
        now_racing < racing_at_the_flag,
        "no craft finished behind the screen"
    );
    assert_ne!(
        race.core.sim.state_hash(),
        hash_at_the_flag,
        "the field ran on"
    );

    let after = results_texts(&shown, &race, &screens, &strings);
    assert_eq!(
        after.iter().filter(|text| **text == racing).count(),
        now_racing
    );
    let newly: Vec<_> = shown
        .rows
        .iter()
        .filter(|row| {
            row.finished()
                && first
                    .rows
                    .iter()
                    .any(|old| old.slot == row.slot && !old.finished())
        })
        .collect();
    assert!(!newly.is_empty());
    for row in newly {
        let time = oag_ui_screens::endrace::draw::format_ticks(row.finish_tick.expect("finished"));
        assert!(
            after.contains(&time) && !before.contains(&time),
            "slot {} should read {time} on the refreshed screen: {after:?}",
            row.slot
        );
    }
    let player = |board: &oag_raceplay::scoreboard::Board| board.player().cloned();
    assert_eq!(
        player(&shown),
        player(&first),
        "the person's own row never moves"
    );
}

/// Regression for `oag_tables::fexml`'s malformed-tag recovery
/// (`docs/formats/fexml.md`, `docs/formats/hd-endrace-screens.md`).
/// `DATA02`'s own `EndRace_Definition.xml` authors
/// `<Values Src="..." ... RotY="-0.5"</Values>` three times inside `EndRace
/// Results`' loyalty-block trophy widgets - a start tag missing its own `>`.
/// Before the fix, `fexml::parse`'s `tag_end` ran on into that literal
/// `</Values>` text and swallowed everything the screen authors afterwards
/// (`NavigationController` included) as a descendant of the wrongly-open
/// `Values` node, so `EndRace Results` never collected `ControlTextConfirm`
/// and drew no Confirm prompt at all - unlike `EndRace Menu`/`EndRace
/// Rewards`, which do not carry the malformed shape. This proves the real
/// disc file now reads through to its own `NavigationController` and draws
/// `CONFIRM`.
#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn hd_endrace_results_draws_its_confirm_prompt_despite_the_malformed_tag() {
    let Some(image) = image() else {
        return;
    };
    let mut archives = open_hd_archives(&image.display().to_string());
    let strings = english(&mut archives);
    let screens = oag_game::endrace::load(
        &mut archives,
        &strings,
        oag_ui_screens::picker::FaceScales::default(),
        oag_hd::endrace::AUTHORED_GRID,
        &oag_hud::sprite::Sheet::default(),
        &[],
        oag_hd::TITLE,
    )
    .expect("HD's own EndRace screens read off the real disc");

    let skin = oag_ui::menu::Skin::new(
        oag_hd::frontend::FRONT_END
            .menu
            .expect("HD authors a MenuSkin"),
        oag_display::space::Space::PSP,
        22.0,
    );
    let model = oag_ui_screens::endrace::FieldResults {
        detonator: None,
        zone_run: None,
        lap_table: None,
        loyalty: None,
        headline: oag_ui_screens::endrace::Headline::Position(1),
        rows: vec![oag_ui_screens::endrace::FieldRow {
            zone: None,
            score: None,
            place: 1,
            time_ticks: Some(1000),
            player: true,
            seat: None,
            name: None,
            team: None,
        }],
    };
    let layers = oag_ui_screens::endrace::hd::hd_results_draw_list(
        &model,
        &screens.results,
        &skin,
        &oag_ui::menu::Frame::default(),
        &strings,
        None,
        false,
        &|_| None,
    );
    let texts: Vec<String> = layers.body.iter().filter_map(drawn_text).collect();
    assert!(
        texts.iter().any(|t| t.eq_ignore_ascii_case("Confirm")),
        "EndRace Results should draw its own Confirm prompt once the \
         malformed-tag recovery reaches NavigationController: {texts:?}"
    );
}

/// Plain HD's screens author `RetrievingRecords`, the line shown while the online leaderboards
/// answer, over the first row of the grid. Nothing here asks them, so no page draws it.
#[test]
#[ignore = "needs the PSN install in data/extracted/ps3/hd-psn-eu"]
fn plain_hds_end_pages_never_say_records_are_on_their_way() {
    let Some(source) = oag_testdata::exact("data/extracted/ps3/hd-psn-eu") else {
        return;
    };
    let mut archives = open_hd_archives(&source.display().to_string());
    let strings = english(&mut archives);
    let waiting = strings.get("FE_RETREC").expect("HD's own text").to_owned();
    let screens = oag_game::endrace::load(
        &mut archives,
        &strings,
        oag_ui_screens::picker::FaceScales::default(),
        oag_hd::endrace::AUTHORED_GRID,
        &oag_hud::sprite::Sheet::default(),
        &[],
        oag_hd::TITLE,
    )
    .expect("plain HD's own EndRace screens");
    let authored = |layout: &oag_ui_screens::endrace::Layout| {
        layout
            .screen
            .texts
            .iter()
            .any(|text| text.string.as_deref() == Some(waiting.as_str()))
    };
    assert!(authored(&screens.results), "the page under test authors it");
    let others = [Some(&screens.menu), screens.rewards.as_ref()];
    assert!(!others.into_iter().flatten().any(authored));
    let skin = oag_ui::menu::Skin::new(
        oag_hd::frontend::FRONT_END
            .menu
            .expect("HD authors a MenuSkin"),
        oag_display::space::Space::PSP,
        22.0,
    );
    let model = oag_ui_screens::endrace::FieldResults {
        detonator: None,
        zone_run: None,
        lap_table: None,
        loyalty: None,
        headline: oag_ui_screens::endrace::Headline::Position(1),
        rows: Vec::new(),
    };
    let texts: Vec<String> = oag_ui_screens::endrace::hd::hd_results_draw_list(
        &model,
        &screens.results,
        &skin,
        &oag_ui::menu::Frame::default(),
        &strings,
        None,
        false,
        &|_| None,
    )
    .body
    .iter()
    .filter_map(drawn_text)
    .collect();
    assert!(!texts.contains(&waiting), "{texts:?}");
}

/// HD's own English table, off the same disc - so the test sees the
/// strings a live session would, not bare idstrings.
fn english(archives: &mut oag_assets::Archives) -> oag_ui::language::StringTable {
    let blob = archives
        .read_name(r"Data\Plugins\Languages\English\entries.xml")
        .expect("HD's own English entries.xml reads");
    oag_ui::language::StringTable::from_xml(
        &oag_tables::fexml::text(&blob).expect("entries.xml is text"),
    )
}

/// **A Detonator run destroyed in stage 5** reaches `EndRace Results` as the original's six rows
/// and score line: `4 / 14` laps completed (not the HUD stage, which reads 5), the mines cleared
/// as a percentage of the disc's `1860`, the bombs as a count over `14`, the three chain counts
/// and the score, under `DETONATOR SESSION COMPLETE!` - a headline and labels that HD's served
/// table lacks and `DATA06`'s carries. A real race, the real scoreboard, the real definition.
#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn a_detonator_run_destroyed_in_stage_five_draws_four_of_fourteen_and_its_session_rows() {
    const LONE: usize = 0;
    let Some(image) = image() else {
        return;
    };
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::Detonator,
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading an HD Detonator race");
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    race.core.sim.set_autopilot(true);
    // Flown alive and through a swept field up to stage 5 (four laps completed), then onto the
    // mines until the craft is destroyed.
    for _ in 0..CAP * 3 {
        race.tick(&PlayerInputs::none());
        if race.core.sim.detonator_stage() == Some(5) || race.core.sim.finished() {
            break;
        }
        let ship = &mut race.core.sim.world.ships[LONE];
        ship.physics.shield = ship.handling.dimensions.shield;
        race.core.sim.world.detonator.live_mines = 0;
    }
    assert_eq!(race.core.sim.detonator_stage(), Some(5), "reached stage 5");
    let mut blast = None;
    for _ in 0..800 {
        if race.core.sim.finished() {
            break;
        }
        if blast.is_none()
            && let Some(at) = race.core.sim.detonator_mine_position(0)
        {
            let body = &mut race.core.sim.world.ships[LONE].physics.body;
            body.position = at;
            body.linear_velocity = oag_core::math::Vec3::ZERO;
        }
        race.tick(&PlayerInputs::none());
        let state = race.core.sim.world.ships[LONE].physics.craft_state;
        if blast.is_none() && state != oag_physics::CraftState::Racing {
            blast = Some((race.core.sim.world.tick, race.core.sim.detonator_score()));
            assert!(!race.hud_shown(), "the blast takes the HUD down");
        }
        if blast.is_some_and(|(at, _)| race.core.sim.world.tick == at + 60) {
            assert!(
                race.view_state().orbiting(),
                "the camera orbits the wreck (mode 2)"
            );
        }
    }
    assert!(race.core.sim.finished(), "the wreck ended the race");
    // The finish handler's 1.0 s then 4.5 s before `EndRace Results` (`detonator-endrace.md`).
    let (blast_tick, blast_score) = blast.expect("the craft blew up");
    let waited = race.core.sim.world.tick - blast_tick;
    assert!(
        (328..=332).contains(&waited),
        "results {waited} ticks after the blast"
    );
    assert_eq!(race.core.sim.detonator_score(), blast_score);

    let board = race.core.results().expect("a finished race has results");
    let results = oag_game::results_tables::detonator_results(&race.core.sim, Some(board))
        .expect("a Detonator race has its rows");
    assert_eq!(results.stage, 4, "laps completed, not the HUD stage");
    assert_eq!(
        race.core.sim.detonator_stage(),
        Some(5),
        "the HUD still reads stage 5 where the row reads 4"
    );
    assert_eq!(
        Some(results.mines_percent),
        race.core.sim.detonator_percentage()
    );

    let source = image.display().to_string();
    let mut archives = open_hd_archives(&source);
    let mut strings = english(&mut archives);
    assert!(
        strings
            .get(oag_ui_screens::endrace::DetonatorResults::HEADLINE)
            .is_none(),
        "the served table has no Detonator ids"
    );
    strings.fill(oag_ui_screens::shell::pause::hd_data06_strings(
        &mut archives,
        r"Data\Plugins\Languages\English\entries.xml",
        &oag_ui_screens::endrace::DetonatorResults::IDS,
    ));
    let menu = oag_hd::frontend::FRONT_END
        .menu
        .expect("HD authors a MenuSkin");
    // HD loads no `menu` face: the ratio its two end-screen builders pass.
    let faces = oag_ui_screens::picker::FaceScales {
        default: oag_ui_screens::picker::FaceScales::default_ratio(
            33.0,
            None,
            menu.default_face_is_row_face,
        ),
        ..oag_ui_screens::picker::FaceScales::default()
    };
    let screens = oag_game::endrace::load(
        &mut archives,
        &strings,
        faces,
        oag_hd::endrace::AUTHORED_GRID,
        &oag_hud::sprite::Sheet::default(),
        &[],
        oag_hd::TITLE,
    )
    .expect("HD's own EndRace Results read off the real disc");
    let model = oag_ui_screens::endrace::FieldResults {
        detonator: Some(results),
        zone_run: None,
        lap_table: None,
        loyalty: None,
        headline: oag_ui_screens::endrace::Headline::Detonator,
        rows: oag_game::results_tables::field_rows(
            Some(board),
            &oag_game::results_tables::team_keys(oag_hd::TITLE, race.core.slot_teams()),
        ),
    };
    let skin = oag_ui::menu::Skin::new(
        oag_hd::frontend::FRONT_END
            .menu
            .expect("HD authors a MenuSkin"),
        oag_display::space::Space::PSP,
        22.0,
    );
    // A front-end frame with a mark and a clear of its own, which these screens draw neither of.
    let frame = oag_ui::menu::Frame {
        clear: Some(frame_mark()),
        marks: vec![frame_mark()],
        ..oag_ui::menu::Frame::default()
    };
    let layers = oag_ui_screens::endrace::hd::hd_results_draw_list(
        &model,
        &screens.results,
        &skin,
        &frame,
        &strings,
        None,
        true,
        &|_| None,
    );
    check_faces_and_frame(&layers);
    let texts: Vec<String> = layers.body.iter().filter_map(drawn_text).collect();
    for wanted in [
        "DETONATOR SESSION COMPLETE!",
        "STAGE CLEARED",
        "4 / 14",
        "MINES CLEARED",
        "BOMBS CLEARED",
        "NUMBER OF 5 CHAINS",
        "NUMBER OF 10 CHAINS",
        "NUMBER OF 15 CHAINS",
        "TOTAL SCORE",
    ] {
        assert!(texts.iter().any(|t| t == wanted), "{wanted:?} in {texts:?}");
    }
    assert!(
        texts.contains(&format!("{:.1}%", results.mines_percent)),
        "{texts:?}"
    );
    assert!(texts.contains(&results.score.to_string()), "{texts:?}");
    // None of the field grid's cells: no place, no time, no team.
    assert!(
        !texts.iter().any(|t| t == strings.get_or_id("ER_RACING")),
        "{texts:?}"
    );
    // The captions the original draws, and the record notice with a score that beat nothing.
    for wanted in [
        "SCREEN TITLE",
        "PLAYER POSITION",
        "FINAL POSITION",
        "RECORD NOTIFICATION",
        "SCORE RECORD 0",
    ] {
        assert!(texts.iter().any(|t| t == wanted), "{wanted:?} in {texts:?}");
    }
    // The logo only the Fury copy authors, put on the served copy and decoded.
    let logo = screens
        .results
        .screen
        .images
        .iter()
        .find(|image| image.name.as_deref() == Some("RecLogoD"))
        .expect("RecLogoD on the served results screen");
    assert!(screens.sprites.get(&logo.src).is_some(), "{}", logo.src);

    // The run kept as a record: the original's blue notice, once.
    let mut store = oag_game::records::Store::default();
    let key = oag_game::records::Key::new("hd", Some("17_Track"), "detonator", "venom");
    let score = u32::try_from(results.score).expect("a score is not negative");
    let mut beaten = model.clone();
    beaten.detonator = Some(oag_ui_screens::endrace::DetonatorResults {
        record: store.judge_score(&key, score.max(1), true),
        ..results
    });
    let drawn: Vec<String> = oag_ui_screens::endrace::hd::hd_results_draw_list(
        &beaten,
        &screens.results,
        &skin,
        &oag_ui::menu::Frame::default(),
        &strings,
        None,
        false,
        &|src| screens.sprites.get(src),
    )
    .body
    .iter()
    .filter_map(drawn_text)
    .collect();
    let wanted = format!("NEW SCORE RECORD {}", score.max(1));
    assert!(drawn.contains(&wanted), "{wanted:?} in {drawn:?}");
    assert!(
        !store.judge_score(&key, score.max(1), true).new,
        "equal is not a record"
    );

    zone_runs_record_notice_draws(&screens, &model, &skin, &strings);
}

/// Zone's screen draws the same record notice as Detonator's, under its own logo
/// (`docs/ghidra/functions/ps3-hdfury-eu/speed-lap-end.md`, "Zone's record notice").
fn zone_runs_record_notice_draws(
    screens: &oag_game::endrace::EndRaceScreens,
    base: &oag_ui_screens::endrace::FieldResults,
    skin: &oag_ui::menu::Skin,
    strings: &oag_ui::language::StringTable,
) {
    use oag_ui::frontend::Draw;
    let logo = screens
        .results
        .screen
        .images
        .iter()
        .find(|image| image.name.as_deref() == Some("RecLogoZ"))
        .expect("RecLogoZ on the served results screen");
    assert!(screens.sprites.get(&logo.src).is_some(), "{}", logo.src);
    for (new, value, wanted) in [
        (true, 5600, "NEW SCORE RECORD 5600"),
        (false, 9000, "SCORE RECORD 9000"),
    ] {
        let mut model = base.clone();
        model.detonator = None;
        model.zone_run = Some(oag_ui_screens::endrace::ZoneRun {
            tallies: oag_ui_screens::endrace::ZoneResults {
                zones_cleared: 3,
                perfect_zones: Some(1),
                laps_cleared: Some(1),
                perfect_laps: Some(0),
                top_speed_kmh: Some(300),
                score: 5600,
            },
            speed_pads: 2,
            total_ticks: 1800,
            distance: Some(1500.0),
            record: oag_ui_screens::endrace::ScoreRecord { new, value },
        });
        let drawn = oag_ui_screens::endrace::hd::hd_results_draw_list(
            &model,
            &screens.results,
            skin,
            &oag_ui::menu::Frame::default(),
            strings,
            None,
            false,
            &|src| screens.sprites.get(src),
        )
        .body;
        let texts: Vec<String> = drawn.iter().filter_map(drawn_text).collect();
        assert!(texts.iter().any(|t| t == wanted), "{wanted:?} in {texts:?}");
        let logos = drawn
            .iter()
            .filter(|draw| {
                matches!(draw, Draw::Sprite { rect, .. } if rect[0] == logo.x && rect[1] == logo.y)
            })
            .count();
        assert_eq!(logos, 1, "one Zone logo over the box");
    }
}

/// The string of a text in either face.
fn drawn_text(draw: &oag_ui::frontend::Draw) -> Option<String> {
    match draw {
        oag_ui::frontend::Draw::Text { text, .. }
        | oag_ui::frontend::Draw::FacedText { text, .. } => Some(text.clone()),
        _ => None,
    }
}

/// A text in either face, with where it is drawn.
fn placed(draw: &oag_ui::frontend::Draw) -> Option<(&str, f32, f32)> {
    match draw {
        oag_ui::frontend::Draw::Text { text, x, y, .. }
        | oag_ui::frontend::Draw::FacedText { text, x, y, .. } => Some((text, *x, *y)),
        _ => None,
    }
}

/// A fill no end screen authors, standing for the front end's rules and title arrow.
fn frame_mark() -> oag_ui::frontend::Draw {
    oag_ui::frontend::Draw::Fill {
        rect: [3.0, 5.0, 7.0, 11.0],
        color: [1.0, 0.0, 1.0, 1.0],
    }
}

/// The rows at their authored `0.8` in the primary face, the headline in the `Title` face, the
/// cross in the button face, and none of the front end's frame
/// (`docs/ui/endrace-screens.md`, "HD's text, glyph and frame against the original").
fn check_faces_and_frame(layers: &oag_ui::menu::Layers) {
    use oag_ui::frontend::Draw;
    let row = layers.body.iter().find_map(|draw| match draw {
        Draw::Text { text, scale, .. } if text == "STAGE CLEARED" => Some(*scale),
        _ => None,
    });
    assert!(
        row.is_some_and(|scale| (scale - 0.8).abs() < 1e-5),
        "{row:?}"
    );
    let role = |wanted: &str| {
        layers.body.iter().find_map(|draw| match draw {
            Draw::FacedText { role, text, .. } if text == wanted => Some(*role),
            _ => None,
        })
    };
    assert_eq!(role("DETONATOR SESSION COMPLETE!"), Some("Title"));
    assert!(
        layers.body.iter().any(|draw| matches!(
            draw,
            Draw::FacedText { role, .. } if *role == "Buttons"
        )),
        "the CONFIRM glyph"
    );
    assert!(
        !layers.clone().flatten().contains(&frame_mark()),
        "the front-end frame is drawn"
    );
}

/// `EndRace Rewards` off the real disc's own definition and string table:
/// `BigPos` carries the place it is fed (3, not its authored `"1"`), the
/// medal line resolves through HD's own table, and none of the loyalty
/// row's placeholders (`"test"`/`"points!"`/`"line 2"`) or its tile draw -
/// HD shows its loyalty on `Results` instead. No race needed: the screen's own
/// widgets are what this pins.
#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn hd_endrace_rewards_draws_the_place_and_medal_off_the_real_definition() {
    let Some(image) = image() else {
        return;
    };
    let mut archives = open_hd_archives(&image.display().to_string());
    let strings = english(&mut archives);
    let screens = oag_game::endrace::load(
        &mut archives,
        &strings,
        oag_ui_screens::picker::FaceScales::default(),
        oag_hd::endrace::AUTHORED_GRID,
        &oag_hud::sprite::Sheet::default(),
        &[],
        oag_hd::TITLE,
    )
    .expect("HD's own EndRace screens read off the real disc");
    let rewards = screens
        .rewards
        .as_ref()
        .expect("DATA02 authors EndRace Rewards");

    let skin = oag_ui::menu::Skin::new(
        oag_hd::frontend::FRONT_END
            .menu
            .expect("HD authors a MenuSkin"),
        oag_display::space::Space::PSP,
        22.0,
    );
    let draw = |model: &oag_ui_screens::endrace::HdRewards| {
        oag_ui_screens::endrace::hd::hd_rewards_draw_list(
            model,
            rewards,
            &skin,
            &oag_ui::menu::Frame::default(),
            &strings,
            None,
            false,
            &|_| None,
        )
    };
    let texts = |layers: &oag_ui::menu::Layers| -> Vec<String> {
        layers.body.iter().filter_map(drawn_text).collect()
    };
    let fill_at = |layers: &oag_ui::menu::Layers, x: f32, y: f32| {
        layers.body.iter().any(|draw| {
            matches!(draw, oag_ui::frontend::Draw::Fill { rect, .. }
                if (rect[0] - x).abs() < 0.5 && (rect[1] - y).abs() < 0.5)
        })
    };

    let layers = draw(&oag_ui_screens::endrace::HdRewards {
        tier: None,
        place: Some(3),
        medal: Some(oag_tables::race_campaign::Medal::Bronze),
        campaign: true,
    });
    let drawn = texts(&layers);
    assert!(drawn.contains(&"REWARDS".to_string()), "{drawn:?}");
    assert!(drawn.contains(&"3".to_string()), "{drawn:?}");
    assert!(!drawn.contains(&"1".to_string()), "{drawn:?}");
    assert!(
        drawn.contains(&"BRONZE MEDAL AWARDED".to_string()),
        "{drawn:?}"
    );
    for leak in ["test", "points!", "line 2", "TOTAL LOYALTY:"] {
        assert!(
            !drawn.contains(&leak.to_string()),
            "{leak:?} leaked: {drawn:?}"
        );
    }
    assert!(!fill_at(&layers, 600.0, 360.0), "MedalImg never draws");
    assert!(!fill_at(&layers, 600.0, 530.0), "LoyaltyImg never draws");

    // Not a campaign race and no place: only the authored labels.
    let bare = texts(&draw(&oag_ui_screens::endrace::HdRewards {
        tier: None,
        place: None,
        medal: None,
        campaign: false,
    }));
    assert!(
        !bare
            .iter()
            .any(|text| text.contains("MEDAL") || text == "1"),
        "{bare:?}"
    );
}

/// `EndRace Podium` off the real disc: the loader finds it in `DATA05` (the
/// copy `holder_of` does not serve, `DATA02`'s, has none) and brings its
/// `dot.gtf` plinth texture, without disturbing the other three screens. The
/// draw then puts first place in the middle column at the slot setter's own
/// positions (`0x00220108`), second to its left and third to its right, each
/// plinth ending on the same `y = 565` with the winner's tallest, and never
/// draws the authored placeholders (`BADGE NAME TEST`, `NAME OF PLAYER X`).
#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn hd_endrace_podium_draws_three_places_off_the_copy_that_authors_it() {
    use oag_ui::frontend::Draw;
    use oag_ui_screens::endrace::hd::{HdPodium, PodiumSlot};
    let Some(image) = image() else {
        return;
    };
    let mut archives = open_hd_archives(&image.display().to_string());
    let strings = english(&mut archives);
    let screens = oag_game::endrace::load(
        &mut archives,
        &strings,
        oag_ui_screens::picker::FaceScales::default(),
        oag_hd::endrace::AUTHORED_GRID,
        &oag_hud::sprite::Sheet::default(),
        &[],
        oag_hd::TITLE,
    )
    .expect("HD's own EndRace screens read off the real disc");
    let podium = screens
        .podium
        .as_ref()
        .expect("DATA05 authors EndRace Podium, so the loader must find it");
    assert!(
        screens.rewards.is_some(),
        "the served copy still carries Rewards"
    );
    let slot = |name: &str, player| {
        Some(PodiumSlot {
            name: name.to_string(),
            player,
        })
    };
    let skin = oag_ui::menu::Skin::new(
        oag_hd::frontend::FRONT_END
            .menu
            .expect("HD authors a MenuSkin"),
        oag_display::space::Space::PSP,
        22.0,
    );
    let draw = |model: &HdPodium| {
        oag_ui_screens::endrace::hd::hd_podium_draw_list(
            model,
            podium,
            &skin,
            &oag_ui::menu::Frame::default(),
            &strings,
            None,
            false,
            &|src| screens.sprites.get(src),
        )
    };
    let at = |layers: &oag_ui::menu::Layers, wanted: &str| -> (f32, f32) {
        layers
            .body
            .iter()
            .filter_map(placed)
            .find_map(|(text, x, y)| (text == wanted).then_some((x, y)))
            .unwrap_or_else(|| panic!("{wanted:?} not drawn"))
    };
    let layers = draw(&HdPodium {
        places: [
            slot("ALPHA", true),
            slot("BRAVO", false),
            slot("CHARLIE", false),
        ],
    });
    let (first_x, first_y) = at(&layers, "ALPHA");
    let (second_x, second_y) = at(&layers, "BRAVO");
    let (third_x, third_y) = at(&layers, "CHARLIE");
    assert!((first_x - 790.0).abs() < 0.5, "winner is the middle column");
    assert!((first_y - 292.0).abs() < 0.5, "first place's name y");
    assert!(second_x < first_x && first_x < third_x, "2nd, 1st, 3rd");
    assert!(first_y < second_y && second_y < third_y, "each place lower");
    let (head_x, head_y) = at(&layers, "1ST");
    assert!((head_x - 840.0).abs() < 0.5 && (head_y - 245.0).abs() < 0.5);
    at(&layers, "2ND");
    at(&layers, "3RD");
    let plinths: Vec<[f32; 4]> = layers
        .body
        .iter()
        .filter_map(|d| match d {
            Draw::TiledSprite { rect, .. } | Draw::Sprite { rect, .. } if rect[2] == 352.0 => {
                Some(*rect)
            }
            _ => None,
        })
        .collect();
    assert_eq!(plinths.len(), 3, "one plinth per place: {plinths:?}");
    for rect in &plinths {
        assert!((rect[1] + rect[3] - 565.0).abs() < 0.5, "common baseline");
    }
    let tallest = plinths.iter().map(|r| r[3]).fold(0.0, f32::max);
    assert!((tallest - 240.0).abs() < 0.5, "the winner's plinth is 240");
    for placeholder in ["BADGE NAME TEST", "NAME OF PLAYER X"] {
        assert!(
            !layers
                .body
                .iter()
                .filter_map(placed)
                .any(|(text, ..)| text == placeholder),
            "{placeholder:?} leaked"
        );
    }
    let lone = draw(&HdPodium {
        places: [slot("ALPHA", true), None, None],
    });
    assert!(
        !lone
            .body
            .iter()
            .filter_map(placed)
            .any(|(text, ..)| text == "2ND" || text == "3RD"),
        "an empty place draws no heading"
    );
}

/// A full eight-craft field on the real disc's own `EndRace Results`, laid
/// out as `0x0022c068`'s race branch and `0x0022b688` lay it out
/// (`docs/formats/hd-endrace-screens.md`): row `r` at the grid's `96 + 45 r`,
/// so the eighth row ends above the `487` bottom bar, and the file's own
/// Time-Trial footer block (`GridBottomBlock`, `y="357"` inside the grid)
/// is not drawn at all. The regression this pins: the eighth row sitting on
/// that footer, seen on a live HD campaign walk.
#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn an_eight_craft_hd_results_grid_clears_its_own_bottom_bar() {
    let Some(source) = image() else {
        return;
    };
    let source = source.display().to_string();
    let mut archives = open_hd_archives(&source);
    let strings = oag_ui::language::StringTable::default();
    let screens = oag_game::endrace::load(
        &mut archives,
        &strings,
        oag_ui_screens::picker::FaceScales::default(),
        oag_hd::endrace::AUTHORED_GRID,
        &oag_hud::sprite::Sheet::default(),
        &[],
        oag_hd::TITLE,
    )
    .expect("HD's own EndRace Results read off the real disc");
    let screen = &screens.results.screen;
    let fill = |name: &str| {
        screen
            .fills
            .iter()
            .find(|fill| fill.name.as_deref() == Some(name))
            .unwrap_or_else(|| panic!("{name} is on the real screen"))
            .clone()
    };
    let footer = fill("GridBottomBlock");
    let side = fill("GridSideBarL");
    // The grid's own origin: `GridSideBarL` sits at `y = 44` inside it.
    let origin_y = side.y - 44.0;

    let rows: Vec<oag_ui_screens::endrace::FieldRow> = (1..=8u8)
        .map(|place| oag_ui_screens::endrace::FieldRow {
            zone: None,
            score: None,
            place,
            time_ticks: Some(6000 + u64::from(place) * 60),
            player: place == 5,
            seat: None,
            name: None,
            team: None,
        })
        .collect();
    let model = oag_ui_screens::endrace::FieldResults {
        detonator: None,
        zone_run: None,
        lap_table: None,
        loyalty: None,
        headline: oag_ui_screens::endrace::Headline::Position(5),
        rows,
    };
    let skin = oag_ui::menu::Skin::new(
        oag_hd::frontend::FRONT_END
            .menu
            .expect("HD authors a MenuSkin"),
        oag_display::space::Space::PSP,
        22.0,
    );
    let layers = oag_ui_screens::endrace::hd::hd_results_draw_list(
        &model,
        &screens.results,
        &skin,
        &oag_ui::menu::Frame::default(),
        &strings,
        None,
        false,
        &|_| None,
    );
    let place_y = |place: &str| {
        layers
            .body
            .iter()
            .filter_map(placed)
            .find_map(|(text, _, y)| (text == place).then_some(y))
            .unwrap_or_else(|| panic!("place {place} drew"))
    };
    for place in 1..=8u8 {
        let expected = origin_y + 96.0 + f32::from(place - 1) * 45.0;
        assert!(
            (place_y(&place.to_string()) - expected).abs() < 0.01,
            "row {place} at {} not {expected}",
            place_y(&place.to_string())
        );
    }
    let bottom_bar = layers
        .body
        .iter()
        .filter_map(|draw| match draw {
            oag_ui::frontend::Draw::Fill { rect, .. } => Some(*rect),
            _ => None,
        })
        .find(|rect| (rect[1] - (origin_y + 487.0)).abs() < 0.01)
        .expect("GridBottomBar moves to the race layout's y = 487");
    // The eighth row's own 38-unit highlight band ends above the bar.
    assert!(place_y("8") - 2.0 + 38.0 <= bottom_bar[1], "{bottom_bar:?}");
    assert!(
        !layers.body.iter().any(|draw| matches!(
            draw,
            oag_ui::frontend::Draw::Fill { rect, .. }
                if (rect[1] - footer.y).abs() < 0.01 && (rect[3] - 38.0).abs() < 0.01
        )),
        "GridBottomBlock is hidden on a race"
    );
}

/// The `EndRace` screens follow the saved `FE Style`: HD's teal highlight and dark captions
/// with square block corners, Fury's red and light grey with chamfered ones, and an unset
/// choice the served (Fury) copy (`docs/ui/endrace-screens.md`, "HD's FE style on the end
/// screen"). Both read the colours off the disc's own two copies of the front-end root.
#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn the_endrace_screens_follow_the_saved_front_end_style() {
    let Some(image) = image() else { return };
    let mut archives = open_hd_archives(&image.display().to_string());
    let strings = english(&mut archives);
    let root = archives
        .read_name(oag_hd::frontend::names::FRONTEND_ROOT)
        .expect("the front-end root");
    let served = oag_ui::screen::Screens::from_xml(&oag_tables::fexml::text(&root).expect("text"));
    let blocks = oag_ui::menu::block::BlockArt {
        frame: oag_ui::frontend::Placed {
            x: 0,
            y: 0,
            width: 64,
            height: 64,
            quad_extent: None,
            quad_centre: None,
            blend: None,
            scale: [1.0, 1.0],
        },
        fill_alpha: 110.0 / 255.0,
        solid_alpha: 1.0,
        cursor: None,
        arrow: None,
        marker: None,
        // The served Fury copy's own corners.
        fury: true,
    };
    let frame = oag_ui::menu::Frame {
        blocks: Some(blocks),
        ..oag_ui::menu::Frame::default()
    };

    for (saved, highlight, caption, fury) in [
        (Some("HD"), 0xff8a_c0ca_u32, 0xff64_6464_u32, false),
        (Some("FURY"), 0xffac_0717, 0xff96_9696, true),
        (None, 0xffac_0717, 0xff96_9696, true),
    ] {
        let style = oag_game::front_end_style::ScreenStyle::new(
            &mut archives,
            oag_hd::TITLE,
            saved,
            served
                .globals
                .iter()
                .map(|(name, value)| (name.as_str(), value.as_str())),
        );
        let screens = oag_game::endrace::load(
            &mut archives,
            &strings,
            oag_ui_screens::picker::FaceScales::default(),
            oag_hd::endrace::AUTHORED_GRID,
            &oag_hud::sprite::Sheet::default(),
            &style.global_refs(),
            oag_hd::TITLE,
        )
        .expect("HD's own EndRace screens");
        let record = screens
            .results
            .screen
            .blocks
            .iter()
            .find(|block| block.name.as_deref() == Some("RecBlockBlue"))
            .expect("the record notice's block");
        assert_eq!(record.color, highlight, "{saved:?} highlight");
        let loyalty = screens
            .results
            .labels
            .iter()
            .find(|label| label.text == strings.get_or_id("ER_LOYSTAT"))
            .expect("the loyalty caption");
        assert_eq!(loyalty.color, caption, "{saved:?} caption");
        assert_eq!(
            style.frame(&frame).blocks.expect("kept").fury,
            fury,
            "{saved:?} corners"
        );
    }
}
