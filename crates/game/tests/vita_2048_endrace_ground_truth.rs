//! Wipeout 2048's race-ending pages against its real package: the file reads,
//! every texture it names decodes into the sheet, a real race's result is
//! worded from the disc's own strings, and the pages draw what that result
//! says with none of the XML's development text.
//!
//! **`#[ignore]`d and never run in CI.** Needs
//! `data/extracted/vita/PCSF00007`, the decrypted EU package
//! (`docs/architecture/adr/0006-no-copyrighted-content.md`). Run with
//! `just test-data`. The page layout is `docs/ui/endrace-2048.md`; the law the
//! tones and the medal cells come from is
//! `docs/ghidra/functions/vita-2048-eu-v104/endrace-summary.md`.

use std::path::{Path, PathBuf};

use oag_2048::campaign::{EventKind, EventObjectives, ObjectiveRule, Tier, objective_type};
use oag_game::boot;
use oag_game::endrace::touch::{Facts, Standing, finished_event, load, summary};
use oag_ui::frontend::{self, Draw};
use oag_ui_screens::endrace::touch::{self, Button, Page, Tone};
use oag_ui_screens::picker::FaceScales;

fn source() -> Option<PathBuf> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("data/extracted/vita/PCSF00007");
    if path.join("base/PSP2/data.psarc").exists() {
        return Some(path);
    }
    assert!(
        std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
        "OAG_REQUIRE_GAME_DATA is set but {} is missing",
        path.display()
    );
    println!("skipping: {} not present", path.display());
    None
}

fn options(source: &Path) -> boot::Options {
    boot::Options {
        language: Some("English".to_string()),
        source: source.display().to_string(),
        dlc: Vec::new(),
        leg: frontend::Leg::LogoFmv,
        movie: None,
        audio_cache: oag_source::cache::default_audio_cache_dir(),
        extent: oag_game::movie::Extent::Frames(oag_game::INTRO_FRAMES_NEEDED),
        no_video: true,
        find_texture_packs: None,
    }
}

/// The `EndRace` pages read off the real package, and the shell they sit in.
struct Opened {
    shell: boot::Shell,
    screens: oag_game::endrace::touch::TouchScreens,
}

fn open(source: &Path) -> Opened {
    let (shell, mut archives, title) = boot::load_shell(&options(source)).expect("the shell");
    let front_end = title.front_end.expect("2048 has a front end");
    let globals: Vec<(&str, &str)> = shell
        .screens
        .globals
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();
    let screens = load(
        &mut archives,
        front_end,
        &shell.strings,
        FaceScales::default(),
        [shell.space.size.0, shell.space.size.1],
        &shell.sprites,
        &globals,
    )
    .expect("the EndRace pages read");
    Opened { shell, screens }
}

fn draws(opened: &Opened, facts: &Facts, page: Page) -> (Vec<Draw>, touch::Summary) {
    draws_with(opened, facts, None, page, 0)
}

fn draws_with(
    opened: &Opened,
    facts: &Facts,
    xp: Option<oag_ui_screens::endrace::touch::xp::XpResult>,
    page: Page,
    ticks: u32,
) -> (Vec<Draw>, touch::Summary) {
    let model = summary(facts, &opened.shell.strings, xp);
    let sprites = &opened.screens.sprites;
    let list = touch::draw_list(
        &model,
        page,
        ticks,
        Button::Exit,
        &opened.screens.layouts,
        &opened.shell.strings,
        &|src| sprites.get(src),
        &opened.shell.face_scales,
        &opened.shell.font,
    );
    (list, model)
}

fn texts(list: &[Draw]) -> Vec<&str> {
    list.iter()
        .filter_map(|draw| match draw {
            Draw::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

fn position(target: i64) -> ObjectiveRule {
    ObjectiveRule {
        objective_type: Some(objective_type::POSITION),
        target: Some(target),
    }
}

fn objectives(pass: i64, elite: i64) -> EventObjectives {
    EventObjectives {
        kind: EventKind::Race,
        pass: position(pass),
        elite: position(elite),
    }
}

/// The package ships the file, the title's data points at it, and every texture
/// the pages and their tiles name decodes into the sheet - the medal sheet and
/// the three objective icons among them.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn the_pages_read_and_every_texture_they_name_is_in_the_sheet() {
    let Some(source) = source() else { return };
    let opened = open(&source);
    let layouts = &opened.screens.layouts;
    assert!(layouts.objectives.is_some(), "ObjectiveSummary is authored");
    for layout in [&layouts.shell, &layouts.summary] {
        for image in &layout.screen.images {
            assert!(
                opened.screens.sprites.get(&image.src).is_some(),
                "{} is named by a page but is not in the sheet",
                image.src
            );
        }
    }
    for button in &layouts.shell.screen.touch_buttons {
        if let Some(src) = &button.src {
            // The Near logo is the online tile this build never draws; every
            // other tile icon must decode.
            if button.name.as_deref() != Some("NearTouchButton") {
                assert!(opened.screens.sprites.get(src).is_some(), "{src}");
            }
        }
    }
    let medals = opened
        .screens
        .sprites
        .get(r"Data\FE\NewImages\Post_Race_Medals.gtf")
        .expect("the medal sheet decodes");
    assert!(
        medals.width >= 384 && medals.height >= 128,
        "{}x{}: the pass (128) and elite (256) cells are 128 wide each",
        medals.width,
        medals.height
    );
}

/// The package holds two copies of the file (the base's 22,076 bytes and the
/// v1.04 patch's 22,098); the patch's is served first, as the executable's own
/// mount order and Vita3K's shadowing have it. They differ by one attribute on
/// a screen this build never draws, so which is read changes no widget - this
/// pins which it is. **Dropping the patch mount fails this**: the list is the
/// base's alone.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn the_patch_copy_of_the_file_is_the_one_served() {
    let Some(source) = source() else { return };
    let (_shell, mut archives, title) = boot::load_shell(&options(&source)).expect("the shell");
    let entry = title
        .front_end
        .and_then(|front_end| front_end.endrace_entry)
        .expect("2048 names its EndRace definition");
    let sizes: Vec<usize> = archives
        .read_every_name(entry)
        .into_iter()
        .map(|(_, blob)| blob.len())
        .collect();
    assert_eq!(sizes, [22_098, 22_076], "the patch copy, then the base");
    assert_eq!(archives.read_name(entry).expect("served").len(), 22_098);
}

/// A real race, flown to its end, says what it came to in the disc's own words.
/// **Dropping the wiring fails this**: with no `endrace_style` or no loader the
/// pages are empty, and with no `Facts::from_race` there is no verdict.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn a_real_event_says_what_it_came_to() {
    let Some(source) = source() else { return };
    let opened = open(&source);
    let race_options = oag_raceplay::Options {
        source: source.display().to_string(),
        ..oag_raceplay::Options::default()
    };
    // "FinishRaceAnyPosition" for the pass bar, a win for the elite one: the
    // autopilot finishes, so the event is at least passed.
    let facts = finished_event(&race_options, "2048 - Event 1", 30_000, 0, None)
        .expect("the event races")
        .facts;
    let tier = facts.tier.expect("finishing passes `2048 - Event 1`");
    let (list, model) = draws(&opened, &facts, Page::Summary);
    assert_eq!(
        model.tone,
        if tier == Tier::Elite {
            Tone::Elite
        } else {
            Tone::Pass
        }
    );
    let shown = texts(&list);
    assert!(shown.contains(&"CONGRATULATIONS!"), "{shown:?}");
    assert!(shown.contains(&"RACE SUMMARY"), "{shown:?}");
    let Standing::Place(place) = facts.standing else {
        panic!("a single race comes to a place, not {:?}", facts.standing);
    };
    assert!(
        shown.iter().any(|t| t.starts_with(&place.to_string())),
        "the place {place} is not on the page: {shown:?}"
    );
    for leaked in [
        "TOTAL_4325_XP_TEST",
        "PASS_TEST",
        "LAALA",
        "THE OBJECTIVE",
        "99",
    ] {
        assert!(!shown.contains(&leaked), "{leaked} drew");
    }
}

/// A missed bar paints the failure colour and words the failure; the objective
/// page ticks its row as failed. Fed the real race's own result against a bar
/// it did not clear.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn a_missed_objective_fails_in_the_disc_s_words() {
    let Some(source) = source() else { return };
    let opened = open(&source);
    let facts = Facts {
        detonator: None,
        mode: oag_race::Mode::SingleRace,
        standing: Standing::Place(5),
        objectives: Some(objectives(3, 1)),
        tier: None,
    };
    let (list, model) = draws(&opened, &facts, Page::Summary);
    assert_eq!(model.tone, Tone::Fail);
    let shown = texts(&list);
    assert!(shown.contains(&"FAIL"), "{shown:?}");
    assert!(
        list.iter().any(|d| matches!(d, Draw::Fill { color, .. }
            if *color == oag_ui::screen::argb_to_rgba(0xffcd_0102))),
        "no failure-coloured bar"
    );
    let (page, model) = draws(&opened, &facts, Page::Objectives);
    assert_eq!(model.rows.len(), 1);
    assert_eq!(model.rows[0].state, Tone::Fail);
    assert!(texts(&page).contains(&model.rows[0].text.as_str()));
}

/// The elite bar met lists the elite objective, ticked as elite; the pass bar
/// met lists the pass objective, ticked as a pass.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn the_objective_page_lists_the_chain_that_was_earned() {
    let Some(source) = source() else { return };
    let opened = open(&source);
    let facts = |tier| Facts {
        detonator: None,
        mode: oag_race::Mode::SingleRace,
        standing: Standing::Place(1),
        objectives: Some(objectives(3, 1)),
        tier,
    };
    let (_, elite) = draws(&opened, &facts(Some(Tier::Elite)), Page::Objectives);
    let (_, pass) = draws(&opened, &facts(Some(Tier::Pass)), Page::Objectives);
    assert_eq!(elite.rows[0].state, Tone::Elite);
    assert_eq!(pass.rows[0].state, Tone::Pass);
    assert_ne!(elite.rows[0].text, pass.rows[0].text, "two different bars");
}

/// The XP block of a real finished event: the race's own tally banked into a profile that sat
/// 100 points under rank 1, the numbers it shows at the end of the count, the rank it ranks the
/// total at and the bar the parsed thresholds put it at. Fails if the page drops the banked
/// numbers, the rank table or the bar law.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn a_finished_event_shows_what_it_paid_and_the_rank_bar() {
    let Some(source) = source() else { return };
    let opened = open(&source);
    let race_options = oag_raceplay::Options {
        source: source.display().to_string(),
        ..oag_raceplay::Options::default()
    };
    let ranks = {
        let mut archives =
            oag_source::title::open_source(&race_options.source, Vec::new(), Vec::new())
                .expect("opens")
                .archives;
        oag_2048::campaign::xp_tables(&mut archives)
            .expect("both tables")
            .1
    };
    let prior = ranks.thresholds[0] - 100;
    let finished = finished_event(&race_options, "2048 - Event 1", 30_000, prior, None)
        .expect("the event races");
    let (banked, ranks) = finished.xp.expect("the event pays XP");
    assert!(banked.bonus > 0, "an autopilot finish passes the event");
    assert_eq!(banked.total_after, prior + banked.earned);
    let result = oag_game::endrace::touch::xp_result(banked, &ranks, &opened.shell.strings)
        .expect("the strings resolve");
    let strings = &opened.shell.strings;
    let counted = 60 * 60;
    let (list, model) = draws_with(
        &opened,
        &finished.facts,
        Some(result),
        Page::Summary,
        counted,
    );
    let shown = texts(&list);

    let rank = ranks.rank(banked.total_after);
    assert!(rank >= 1, "the race carried the profile past rank 1");
    let race_xp = (banked.earned - banked.bonus).to_string();
    assert!(
        shown.contains(&race_xp.as_str()),
        "RaceXP {race_xp} in {shown:?}"
    );
    assert!(
        shown.contains(&banked.bonus.to_string().as_str()),
        "the bonus in {shown:?}"
    );
    let event_total = strings
        .get("RESULTS_EVENT_TOTAL")
        .expect("authored")
        .replace("%d", &banked.earned.to_string());
    let profile_total = strings
        .get("TOTAL_NUMBER_XP")
        .expect("authored")
        .replace("%d", &banked.total_after.to_string());
    assert!(
        shown.contains(&event_total.as_str()) || shown.contains(&profile_total.as_str()),
        "the total line in {shown:?}"
    );
    assert!(
        shown.contains(&rank.to_string().as_str()),
        "rank {rank} in {shown:?}"
    );

    // The bar: (total - threshold(rank)) / (threshold(rank + 1) - threshold(rank)), in 48ths.
    let low = ranks.threshold_xp(rank, banked.total_after);
    let high = ranks.threshold_xp(rank + 1, banked.total_after);
    let fraction = (banked.total_after - low) as f32 / (high - low) as f32;
    let width = (fraction * 48.0) as u32;
    assert_eq!(model.xp.as_ref().expect("xp").at(counted).fill_px, width);
    assert!(
        list.iter().any(|d| matches!(d, Draw::Fill { rect, .. }
            if rect[2] == width as f32 && rect[3] == 8.0)),
        "no 8 px bar of {width} px in the draw list"
    );

    // The count-up: the first frame reads zero race XP and the pre-race rank.
    let (early, _) = draws_with(
        &opened,
        &finished.facts,
        oag_game::endrace::touch::xp_result(banked, &ranks, &opened.shell.strings),
        Page::Summary,
        0,
    );
    assert!(texts(&early).contains(&"0"), "{:?}", texts(&early));
}

/// The strip under every page is walkable on the disc's own layout: for a pass and a fail, on
/// both pages, each tile the pad can select is filled `Orange2048` while the other stays blue,
/// and a tap in the middle of each tile's rectangle is that tile's hit - no tile is drawn
/// that a pointer cannot press, none is pressable that the pad cannot select.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn the_strip_tiles_are_selectable_by_pad_and_hit_by_pointer_on_every_page() {
    let Some(source) = source() else { return };
    let opened = open(&source);
    let layouts = &opened.screens.layouts;
    let sprites = &opened.screens.sprites;
    let orange = oag_ui::screen::argb_to_rgba(layouts.orange);
    let blue = oag_ui::screen::argb_to_rgba(layouts.blue);
    let race_options = oag_raceplay::Options {
        source: source.display().to_string(),
        ..oag_raceplay::Options::default()
    };
    let passed = finished_event(&race_options, "2048 - Event 1", 30_000, 0, None)
        .expect("the event races")
        .facts;
    let mut missed = passed;
    missed.tier = None;
    for facts in [&passed, &missed] {
        let model = summary(facts, &opened.shell.strings, None);
        for page in [Page::Summary, Page::Objectives] {
            let mut rects = Vec::new();
            for tile in [Button::Restart, Button::Exit] {
                let list = touch::draw_list(
                    &model,
                    page,
                    0,
                    tile,
                    layouts,
                    &opened.shell.strings,
                    &|src| sprites.get(src),
                    &opened.shell.face_scales,
                    &opened.shell.font,
                );
                let fills: Vec<[f32; 4]> = list
                    .iter()
                    .filter_map(|draw| match draw {
                        Draw::Fill { rect, color } if *color == orange => Some(*rect),
                        _ => None,
                    })
                    .filter(|rect| rect[1] > 400.0)
                    .collect();
                assert_eq!(fills.len(), 1, "{tile:?} on {page:?}: one selected tile");
                let rect = fills[0];
                let tap = oag_ui::pointer::Pointer {
                    at: Some((rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5)),
                    clicked: true,
                    ..Default::default()
                };
                assert_eq!(
                    touch::pointer_hit(layouts, &model, &tap),
                    Some(touch::Hit::Tile(tile)),
                    "{tile:?} on {page:?}: a tap on the tile it is drawn at"
                );
                let others = list
                    .iter()
                    .filter(|draw| matches!(draw, Draw::Fill { rect, color } if *color == blue && rect[1] > 400.0))
                    .count();
                assert_eq!(others, 1, "{tile:?} on {page:?}: the other tile stays blue");
                rects.push(rect);
            }
            assert_ne!(rects[0], rects[1], "the two tiles are two places");
        }
    }
}

/// Red on a `Results` page without its table: the headings are the disc's own
/// strings and each sits over its value.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn a_detonator_results_page_draws_its_four_columns() {
    let Some(source) = source() else { return };
    let opened = open(&source);
    let facts = Facts {
        mode: oag_race::Mode::Detonator,
        standing: Standing::Place(1),
        objectives: None,
        tier: None,
        detonator: Some(oag_ui_screens::endrace::Detonator2048Results {
            stage: 4,
            mines_percent: 12.5,
            bombs: 3,
            score: 41_250,
        }),
    };
    let (list, _) = draws(&opened, &facts, Page::Results);
    let texts = texts(&list);
    for wanted in [
        "RACE RESULTS",
        "STAGE CLEARED",
        "MINES CLEARED",
        "BOMBS CLEARED",
        "SCORE",
        "4",
        "12.5%",
        "3",
        "41250",
    ] {
        assert!(texts.contains(&wanted), "{wanted} missing: {texts:?}");
    }
}

/// A real run that cleared no stage reads `0` under `STAGE CLEARED`, and its Summary places it
/// nowhere. Red with the stage being played, counted from one.
#[test]
#[ignore = "needs a decrypted Vita package set in data/extracted/vita/"]
fn a_2048_detonator_run_that_cleared_no_stage_reads_zero_and_no_place() {
    let Some(source) = source() else { return };
    let opened = open(&source);
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: source.display().to_string(),
        mode: oag_race::Mode::Detonator,
        no_effects: true,
        ..oag_raceplay::Options::default()
    })
    .expect("loading a 2048 Detonator race");
    let mut race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
    for _ in 0..60 {
        race.tick(&oag_gameplay::PlayerInputs::none());
    }
    let facts = Facts::from_race(&race, None);
    let results = facts.detonator.expect("a Detonator run has its columns");
    assert_eq!(results.stage, 0);
    let (_, summary) = draws(&opened, &facts, Page::Summary);
    assert_eq!(summary.result, None);
}

/// A timed Eliminator reaches the same end-of-race path as any event: it ends on its clock, is
/// graded on the score it ended with and banks its XP once.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn a_timed_eliminator_event_is_graded_on_its_score_at_the_clock() {
    let Some(source) = source() else { return };
    let race_options = oag_raceplay::Options {
        source: source.display().to_string(),
        seed: Some(1),
        ..oag_raceplay::Options::default()
    };
    let finished = finished_event(&race_options, "2048 - Event 4-2", 20_000, 0, None)
        .expect("the clock ends it inside 180 s of racing and the countdown");
    let facts = finished.facts;
    let Standing::Score(score) = facts.standing else {
        panic!("an Eliminator comes to a score, not {:?}", facts.standing);
    };
    let objectives = facts.objectives.expect("the event authors bars");
    assert_eq!(
        facts.tier.is_some(),
        i64::from(score) >= objectives.pass.target.expect("a score bar"),
        "graded on {score}"
    );
    let (banked, _) = finished.xp.expect("the event pays XP");
    assert_eq!(banked.total_after, banked.earned);
}
