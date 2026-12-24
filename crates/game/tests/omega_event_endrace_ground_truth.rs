//! A 2048 campaign event finished on Omega ends on Omega's own `EndRace Results`, with its
//! `2048Items` group filled from the race (`docs/ui/endrace-screens.md`, "Omega's 2048 event
//! page"), and goes on to `EndRace Menu` and back to the 2048 map.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game --run-ignored all \
//!     -E 'test(/omega_event_endrace_ground_truth::/)'
//! ```

use std::path::{Path, PathBuf};
use std::process::Command;

use oag_game::endrace::touch::{Standing, finished_event, summary, xp_result};
use oag_raceplay as race;
use oag_ui::frontend::Draw;
use oag_ui_screens::endrace::hd::{Chrome, EventLayouts, EventPage, hd_event_results_draw_list};
use oag_ui_screens::endrace::touch::Summary;

const EVENT: &str = "2048 - Event 1";

fn omega() -> Option<PathBuf> {
    oag_testdata::exact("data/extracted/ps4")
}

/// Omega's end screens as a 2048 event reads them, off the real package.
struct Screens {
    screens: oag_game::endrace::EndRaceScreens,
    strings: oag_ui::language::StringTable,
    frame: oag_ui::menu::Frame,
}

fn screens(source: &Path) -> Screens {
    let shell = oag_game::boot::load_shell(&oag_game::boot::Options {
        language: None,
        source: source.display().to_string(),
        dlc: Vec::new(),
        leg: oag_ui::frontend::Leg::LogoFmv,
        movie: None,
        audio_cache: oag_source::cache::default_audio_cache_dir(),
        extent: oag_game::movie::Extent::Frames(oag_game::INTRO_FRAMES_NEEDED),
        no_video: true,
        find_texture_packs: None,
    })
    .expect("the front end boots")
    .0;
    let mut archives =
        oag_omega::open(source.to_str().expect("utf-8 path")).expect("the package opens");
    let grid = [shell.space.size.0, shell.space.size.1];
    let faces = oag_ui_screens::picker::FaceScales::default();
    let mut screens = oag_game::endrace::load(
        &mut archives,
        &shell.strings,
        faces,
        grid,
        &shell.sprites,
        &[],
        oag_omega::TITLE,
    )
    .expect("Omega's end screens read");
    let groups = oag_omega::frontend::FRONT_END
        .endrace_style
        .and_then(|style| style.events)
        .expect("Omega's screen serves a 2048 event");
    oag_game::endrace::event::apply(
        &mut screens,
        &mut archives,
        &shell.strings,
        faces,
        grid,
        &[],
        groups,
    )
    .expect("the event's faces read");
    Screens {
        screens,
        strings: shell.strings.clone(),
        frame: shell.frame.clone(),
    }
}

impl Screens {
    /// The texts and the sprites drawn `ticks` after the page came up.
    fn draw(&self, model: &Summary, ticks: u32) -> (Vec<String>, usize) {
        let total = self.screens.event_total.as_ref().expect("the total face");
        let skin = oag_ui::menu::Skin::new(
            oag_omega::frontend::MENU_SKIN,
            oag_display::space::Space::OMEGA,
            32.0,
        );
        let results = oag_ui_screens::endrace::FieldResults {
            detonator: None,
            zone_run: None,
            lap_table: None,
            loyalty: None,
            headline: oag_ui_screens::endrace::Headline::Position(1),
            rows: Vec::new(),
        };
        let drawn = hd_event_results_draw_list(
            &results,
            EventPage {
                summary: model,
                ticks,
            },
            EventLayouts {
                race: &self.screens.results,
                total,
            },
            Chrome {
                skin: &skin,
                frame: &self.frame,
                strings: &self.strings,
                backdrop: None,
                race_behind: false,
            },
            &|src| self.screens.sprites.get(src),
        )
        .flatten();
        let texts = drawn
            .iter()
            .filter_map(|draw| match draw {
                Draw::Text { text, .. } | Draw::FacedText { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect();
        let medal = self
            .screens
            .sprites
            .get(r"Data\FE\NewImages\Post_Race_Medals.gtf")
            .expect("the medal art is in the sheet");
        let brackets = self
            .screens
            .sprites
            .get(oag_ui_screens::campaign::hd::cell_brackets::SRC)
            .expect("the bracket corner is in the sheet");
        // The medal is authored `centred="true"`: its middle is the brackets' middle.
        let corners: Vec<[f32; 4]> = drawn
            .iter()
            .filter_map(|draw| sprite_in(draw, brackets.sheet_rect([0.0, 0.0, 512.0, 512.0])))
            .collect();
        if let Some(rect) = drawn
            .iter()
            .find_map(|draw| sprite_in(draw, medal.sheet_rect([0.0, 0.0, 768.0, 256.0])))
        {
            let left = corners.iter().map(|c| c[0]).fold(f32::MAX, f32::min);
            let right = corners.iter().map(|c| c[0] + c[2]).fold(f32::MIN, f32::max);
            let (centre, middle) = (rect[0] + rect[2] / 2.0, (left + right) / 2.0);
            assert!(
                (centre - middle).abs() < 2.0,
                "medal {centre}, brackets {middle}"
            );
        }
        let medals = drawn
            .iter()
            .filter(|draw| match draw {
                Draw::Sprite { uv, .. } => {
                    let sheet = medal.sheet_rect([0.0, 0.0, 768.0, 256.0]);
                    uv[0] >= sheet[0]
                        && uv[0] < sheet[0] + sheet[2]
                        && uv[1] >= sheet[1]
                        && uv[1] < sheet[1] + sheet[3]
                }
                _ => false,
            })
            .count();
        (texts, medals)
    }
}

/// The destination rectangle of a sprite cut from `sheet`.
fn sprite_in(draw: &Draw, sheet: [f32; 4]) -> Option<[f32; 4]> {
    match draw {
        Draw::Sprite { rect, uv, .. }
            if uv[0] >= sheet[0]
                && uv[0] < sheet[0] + sheet[2]
                && uv[1] >= sheet[1]
                && uv[1] < sheet[1] + sheet[3] =>
        {
            Some(*rect)
        }
        _ => None,
    }
}

fn has(texts: &[String], wanted: &str) -> bool {
    texts.iter().any(|text| text.eq_ignore_ascii_case(wanted))
}

/// No authored placeholder, no HD group and no leaderboard widget.
fn no_stand_in(texts: &[String], strings: &oag_ui::language::StringTable) {
    for stand_in in ["9999999", "PASS_TEST", "RANKING", "X"] {
        assert!(!has(texts, stand_in), "{stand_in:?} drew: {texts:?}");
    }
    for hidden in ["ER_LOYSTAT", "ER_PLAYERPOS"] {
        let shown = strings.get_or_id(hidden);
        assert!(!has(texts, shown), "{shown:?} drew: {texts:?}");
    }
}

#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn omegas_event_results_draw_what_the_race_gave() {
    let Some(source) = omega() else { return };
    let built = screens(&source);
    let strings = &built.strings;
    let options = race::Options {
        source: source.display().to_string(),
        ..race::Options::default()
    };
    let finished = finished_event(&options, EVENT, 30_000, 0, None).expect("the event finishes");
    let (banked, ranks) = finished.xp.expect("an event banks XP");
    let xp = xp_result(banked, &ranks, strings).expect("the XP words resolve on Omega");
    let model = summary(&finished.facts, strings, Some(xp.clone()));
    let Standing::Place(_) = finished.facts.standing else {
        panic!("{EVENT} is a race, not {:?}", finished.facts.standing);
    };

    // Long past the count, in the XP block's half of the alternation.
    let counted = xp.counted_ticks();
    let (race_face, medals) = built.draw(&model, counted + 1);
    for wanted in [
        model.title.clone().expect("a title"),
        model.objective.clone().expect("the event's objective"),
        model.result.clone().expect("a result"),
        strings.get_or_id("FE_EVENT_XP").to_string(),
        strings.get_or_id("PASS_BONUS_XP").to_string(),
        strings.get_or_id("IG_HUD_TOTAL").to_string(),
        strings.get_or_id("IG_HUD_OBJECTIVE").to_string(),
        strings.get_or_id("ER_MEDAL_AWARD").to_string(),
        xp.race_xp.to_string(),
        xp.event_total.to_string(),
    ] {
        assert!(
            has(&race_face, &wanted),
            "{wanted:?} missing from {race_face:?}"
        );
    }
    if xp.bonus_xp > 0 {
        assert!(has(&race_face, &xp.bonus_xp.to_string()), "{race_face:?}");
    }
    let label = model.medal_label.clone();
    match &label {
        Some(label) => {
            assert_eq!(medals, 1, "the verdict's medal draws once");
            for word in label.split(' ') {
                assert!(
                    race_face.iter().any(|text| text.contains(word)),
                    "{word:?} of the medal's caption missing from {race_face:?}"
                );
            }
        }
        None => assert_eq!(medals, 0),
    }
    no_stand_in(&race_face, strings);
    assert!(!has(&race_face, strings.get_or_id("CO_TOTAL_XP")));

    // The profile's turn at the same place: its total and the rank number.
    let (total_face, _) = built.draw(&model, counted + 4 * 60);
    for wanted in [
        strings.get_or_id("CO_TOTAL_XP").to_string(),
        xp.total_after.to_string(),
        ranks.rank(xp.total_after).to_string(),
    ] {
        assert!(
            has(&total_face, &wanted),
            "{wanted:?} missing from {total_face:?}"
        );
    }
    assert!(!has(&total_face, strings.get_or_id("PASS_BONUS_XP")));
    no_stand_in(&total_face, strings);

    // A missed objective: the fail medal, its words, and no bonus box.
    let mut failed = model.clone();
    failed.tone = oag_ui_screens::endrace::touch::Tone::Fail;
    failed.medal_label = Some(strings.get_or_id("FE_FAIL").to_string());
    failed.xp.as_mut().expect("xp").bonus_xp = 0;
    let (texts, medals) = built.draw(&failed, 0);
    assert_eq!(medals, 1);
    assert!(has(&texts, strings.get_or_id("FE_FAIL")), "{texts:?}");
    no_stand_in(&texts, strings);

    // A watched replay banks nothing: no XP numbers, and no authored placeholder in their place.
    let mut watched = model.clone();
    watched.xp = None;
    let (texts, medals) = built.draw(&watched, 0);
    assert_eq!(medals, 1);
    assert!(!has(&texts, &xp.race_xp.to_string()), "{texts:?}");
    assert!(!has(&texts, &xp.event_total.to_string()), "{texts:?}");
    no_stand_in(&texts, strings);

    // A speed lap that did not pass draws no medal and no race XP.
    let mut unjudged = model.clone();
    unjudged.tone = oag_ui_screens::endrace::touch::Tone::Unjudged;
    unjudged.medal_label = None;
    unjudged.speed_shape = true;
    let (texts, medals) = built.draw(&unjudged, counted + 1);
    assert_eq!(medals, 0);
    assert!(!has(&texts, &xp.race_xp.to_string()), "{texts:?}");
    no_stand_in(&texts, strings);
}

/// Omega's own menu to `Event 1`'s race, off its 2048 map.
const TO_EVENT_1: &str = "boot; until stage=menu within 6000
    select campaign; press cross; until screen=campaign within 900
    ticks 30; press cross; until stage=frontend within 600; ticks 60
    press cross; until event_card=0 within 600; press cross
    until stage=race within 12000";

/// The real binary, the autopilot flying: the event ends on the disc screen with the event's
/// page on top, a press goes to `EndRace Menu`, and its return lands on the map again. A click
/// does what the pad's press does.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn omegas_event_ends_on_its_own_results_screen_and_returns_to_the_map() {
    let Some(source) = omega() else { return };
    for (label, leave) in [("pad", "press cross"), ("pointer", "mouse 640 360; click")] {
        let scratch = oag_testdata::scratch::dir(&format!("omega-event-endrace-{label}"));
        let dir = scratch.path();
        // The pad leg also restarts the event off the menu and flies it to its page again.
        let again = if label == "pad" {
            "press up; until endrace_option=ER_RACE_AGAIN within 60; press cross
             until endrace!=other within 600; until endrace=other within 30000
             expect endrace_page=event
             ticks 30; press cross
             until endrace_option=ER_RETURN_MENU within 600"
        } else {
            ""
        };
        let script = format!(
            "{TO_EVENT_1}
             until endrace=other within 30000
             expect endrace_page=event
             ticks 30; {leave}
             until endrace_option=ER_RETURN_MENU within 600
             expect endrace_page!=event
             {again}
             press cross; until stage=frontend within 600
             expect frontend=newFEshell map_event=\"2048 - Event 1\""
        );
        let output = Command::new(env!("CARGO_BIN_EXE_oag-game"))
            .arg(&source)
            .args([
                "--no-audio",
                "--no-soundtrack",
                "--no-effects",
                "--no-intro",
            ])
            .args(["--autopilot", "--drive", &script])
            .env("XDG_CONFIG_HOME", dir.join("config"))
            .env("XDG_DATA_HOME", dir.join("data"))
            .env("XDG_STATE_HOME", dir.join("state"))
            .env("OAG_TRACKS", dir.join("no-tracks"))
            .env("OAG_MODS", dir.join("no-mods"))
            .env("OAG_OVERRIDES", dir.join("no-overrides"))
            .env("OAG_NO_AUDIO", "1")
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("DISPLAY")
            .output()
            .expect("running oag-game");
        assert!(
            output.status.success(),
            "{label}: {:?}\n{}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
