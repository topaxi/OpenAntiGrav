//! Every tile of Wipeout 2048's touch front end, confirmed from a fresh entry, and Back from
//! every screen, against the real package: no dead end, no trap.
//! `docs/formats/2048-frontend.md`, "Menu walk".
//!
//! `OAG_SWEEP=1` prints the whole walk.
//!
//! ```sh
//! OAG_SWEEP=1 cargo nextest run -p oag-game --run-ignored all \
//!     -E 'test(/^vita_2048_menu_walk_ground_truth::/)' --no-capture
//! ```

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use oag_2048::frontend::states as w2048;
use oag_game::boot;
use oag_gameplay::input::{Button, Input};
use oag_ui::frontend::{self, Draw};

fn source() -> Option<PathBuf> {
    oag_testdata::exact("data/extracted/vita/PCSF00007")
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

const ORANGE: [f32; 4] = [221.0 / 255.0, 88.0 / 255.0, 11.0 / 255.0, 1.0];

/// The front end as the boot leaves it, a copy of its own for each walk. The package is read and
/// its canvas pictures baked once a process: a walk per tile boots about ninety times.
fn booted(source: &Path) -> frontend::Frontend {
    static BOOTED: OnceLock<frontend::Frontend> = OnceLock::new();
    BOOTED
        .get_or_init(|| {
            boot::load(&options(source))
                .expect("the whole boot")
                .frontend
        })
        .clone()
}

struct Walk {
    frontend: frontend::Frontend,
    input: Input,
    notes: Vec<String>,
}

impl Walk {
    fn new(source: &Path) -> Self {
        Self {
            frontend: booted(source),
            input: Input::new(),
            notes: Vec::new(),
        }
    }

    fn idle(&mut self, ticks: u32) {
        for _ in 0..ticks {
            self.input.begin_frame(0);
            self.frontend.update(1.0 / 60.0, &mut self.input, None);
        }
        self.notes.extend(self.frontend.take_notes());
    }

    fn press(&mut self, button: Button) {
        self.input.begin_frame(button.bit());
        self.frontend.update(1.0 / 60.0, &mut self.input, None);
        self.idle(40);
    }

    fn state(&self) -> String {
        self.frontend
            .machine()
            .current()
            .unwrap_or("none")
            .to_string()
    }

    fn focus(&self) -> Vec<[i32; 4]> {
        self.frontend
            .draw_list()
            .iter()
            .filter_map(|draw| match draw {
                Draw::Fill { rect, color } if *color == ORANGE => {
                    Some(rect.map(|v| v.round() as i32))
                }
                _ => None,
            })
            .collect()
    }

    /// From the boot to `GameModeChoice`.
    fn reach_mode_grid(&mut self) {
        let mut tick = 0u32;
        while !self.frontend.machine().is(w2048::GAME_MODE_CHOICE) {
            self.input.begin_frame(if tick.is_multiple_of(2) {
                Button::Cross.bit()
            } else {
                0
            });
            self.frontend.update(1.0 / 60.0, &mut self.input, None);
            tick += 1;
            assert!(tick < 3600, "never reached the mode grid");
        }
        self.idle(40);
        self.notes.clear();
    }

    /// Back to `GameModeChoice` by whatever the screen offers, bounded.
    fn home_again(&mut self) -> bool {
        for _ in 0..10 {
            if self.frontend.machine().is(w2048::GAME_MODE_CHOICE) {
                return true;
            }
            self.press(Button::Circle);
        }
        self.frontend.machine().is(w2048::GAME_MODE_CHOICE)
    }

    fn route(&mut self, buttons: &[Button]) {
        for &button in buttons {
            self.press(button);
        }
    }
}

use Button::{Circle, Cross, Right, Triangle};

/// A way into a screen from `GameModeChoice`: buttons, then Right until a tile is marked.
struct Route {
    screen: &'static str,
    buttons: Vec<Button>,
    seek: Option<[i32; 4]>,
}

fn routes() -> Vec<Route> {
    let from_home = |tile: usize| {
        let mut route = vec![Cross, Triangle];
        route.extend(vec![Right; tile]);
        route.push(Cross);
        route
    };
    let plain = |screen, buttons| Route {
        screen,
        buttons,
        seek: None,
    };
    let mut stats = from_home(2);
    stats.push(Cross);
    let mut audio = from_home(3);
    audio.extend([Circle, Right, Cross]);
    let mut manual = from_home(4);
    manual.push(Cross);
    vec![
        plain(w2048::GAME_MODE_CHOICE, vec![]),
        plain(w2048::NEW_FE_SHELL, vec![Cross]),
        plain(w2048::HOME, vec![Cross, Triangle]),
        plain(w2048::TEAM, from_home(0)),
        plain(w2048::COMMUNITY_ADHOC_CHECK, from_home(1)),
        plain(w2048::PROFILE, from_home(2)),
        plain(w2048::PROFILE_STATS, stats),
        plain(w2048::OPTIONS_CAMERA, from_home(3)),
        plain(w2048::OPTIONS_AUDIO, audio),
        plain(w2048::EXTRAS, from_home(4)),
        plain(w2048::EXTRAS_MANUAL, manual),
        Route {
            screen: w2048::EXTRAS_CREDITS,
            buttons: from_home(4),
            seek: Some([572, 190, 140, 140]),
        },
    ]
}

/// What a tap that leads nowhere says, from `Frontend::redirect_touch`.
const DEAD: [&str; 4] = [
    "does not load",
    "does not have",
    "nothing is on the back stack",
    "no mode chosen",
];

/// Every position the pad can mark on every screen, confirmed from a fresh entry: it leaves
/// the screen or acts, never says it led nowhere, and Circle gets back to the mode grid.
/// `FE_ADHOC` is the one tile left blue by measurement and refused by note (open).
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn no_tile_the_pad_reaches_is_a_dead_end() {
    let Some(source) = source() else { return };
    let report = std::env::var_os("OAG_SWEEP").is_some();
    let fresh = |route: &Route, rights: usize| {
        let mut walk = Walk::new(&source);
        walk.reach_mode_grid();
        walk.route(&route.buttons);
        if let Some(rect) = route.seek {
            for _ in 0..12 {
                if walk.focus().contains(&rect) {
                    break;
                }
                walk.press(Right);
            }
        }
        for _ in 0..rights {
            walk.press(Right);
        }
        walk.notes.clear();
        walk
    };
    let mut problems = Vec::new();
    for route in routes() {
        let mut walk = fresh(&route, 0);
        let entered = walk.state();
        let first = walk.focus();
        let mut count = 1;
        for _ in 0..16 {
            walk.press(Right);
            if walk.state() != entered || walk.focus() == first {
                break;
            }
            count += 1;
        }
        for index in 0..count {
            let mut walk = fresh(&route, index);
            let at = walk.focus();
            walk.press(Cross);
            let after = walk.state();
            let notes = std::mem::take(&mut walk.notes);
            let landed = after == "Launch 2048" || walk.home_again();
            if report {
                println!(
                    "{} #{index} {at:?}: Cross -> {after} {notes:?} back: {landed}",
                    route.screen
                );
            }
            let dead = notes
                .iter()
                .any(|note| DEAD.iter().any(|dead| note.contains(dead)));
            if dead || !landed {
                problems.push(format!(
                    "{} #{index}: {after} {notes:?} back {landed}",
                    route.screen
                ));
            }
        }
        let mut walk = fresh(&route, 0);
        walk.press(Circle);
        let notes = std::mem::take(&mut walk.notes);
        if report {
            println!("{} Circle -> {} {notes:?}", route.screen, walk.state());
        }
        if route.screen != w2048::GAME_MODE_CHOICE
            && walk.state() == route.screen
            && route.screen != w2048::OPTIONS_CAMERA
        {
            problems.push(format!("{}: Circle stays", route.screen));
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

/// The disc's own ad-hoc tile (none of this build's rows on the grid) opens the disc's own "no ad-hoc session" page (the one `Home`'s
/// community tile reaches), drawing its text, and the page's tick leads back out.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_ad_hoc_tile_opens_the_no_ad_hoc_session_page() {
    let Some(source) = source() else { return };
    let mut opened = Vec::new();
    for rights in 0..4 {
        let mut walk = Walk::new(&source);
        walk.frontend.set_extra_tiles(Vec::new());
        walk.reach_mode_grid();
        for _ in 0..rights {
            walk.press(Right);
        }
        walk.press(Cross);
        if walk.state() == w2048::COMMUNITY_ADHOC_CHECK {
            let list = walk.frontend.draw_list();
            let texts: Vec<_> = list
                .iter()
                .filter_map(|draw| match draw {
                    Draw::Text { text, .. } => Some(text.clone()),
                    _ => None,
                })
                .collect();
            assert!(
                texts
                    .iter()
                    .any(|t| t.contains("Ad-Hoc") || t.contains("Community")),
                "the disc's text draws: {texts:?}"
            );
            walk.press(Cross);
            assert!(walk.home_again(), "the page's tick leads out");
            opened.push(rights);
        }
    }
    assert_eq!(
        opened.len(),
        1,
        "exactly the ad-hoc tile opens it: {opened:?}"
    );
}

/// A pointer-only player reaches the mode grid from the map: a tap in the bottom-right region
/// the shell's `<TouchHomeButton>` reads for `moderedirect="GameModeChoice"`
/// (`docs/formats/2048-frontend.md`, "The map's mode tap"). The home square's tap leads to
/// `Home` instead.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_tap_on_the_maps_mode_region_reaches_the_mode_grid() {
    let Some(source) = source() else { return };
    let mut walk = Walk::new(&source);
    walk.reach_mode_grid();
    walk.press(Cross);
    assert_eq!(walk.state(), w2048::NEW_FE_SHELL, "the map");
    walk.idle(120);
    let tap = |at| oag_ui::pointer::Pointer {
        at: Some(at),
        moved: true,
        clicked: true,
        ..Default::default()
    };
    assert!(walk.frontend.pointer(&tap((900.0, 505.0))));
    walk.idle(40);
    assert_eq!(walk.state(), w2048::GAME_MODE_CHOICE, "the tap");
}

/// The map draws the original's two squares over the mode tap region, each with its disc glyph
/// (`gamemodechoice/mini_spcampaign`, `mini_mpcampaign`) centred: the squares at the frame's
/// measured rectangles in the skin's colours, the glyphs as 32-unit sprites inside them.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_map_draws_its_two_mode_icons_from_the_discs_art() {
    let Some(source) = source() else { return };
    let mut walk = Walk::new(&source);
    walk.reach_mode_grid();
    walk.press(Cross);
    assert_eq!(walk.state(), w2048::NEW_FE_SHELL, "the map");
    walk.idle(120);
    let list = walk.frontend.draw_list();
    for icon in &frontend::MODE_ICONS {
        let [x, y, w, h] = icon.rect;
        assert!(
            list.iter().any(|draw| matches!(draw,
                Draw::Fill { rect, color } if *rect == icon.rect && color[3] == 1.0)),
            "the square at {:?}",
            icon.rect
        );
        let glyph = [x + (w - 32.0) / 2.0, y + (h - 32.0) / 2.0, 32.0, 32.0];
        assert!(
            list.iter()
                .any(|draw| matches!(draw, Draw::Sprite { rect, .. } if *rect == glyph)),
            "the glyph {} inside it: the art decoded and placed",
            icon.glyph
        );
    }
}

/// The map's header draws the disc's `Icon_Home_Canvas` and `Icon_Team_Canvas` glyphs at their own
/// size on their squares and the count in `Popup_New_Canvas`'s circle. Fails if the boot stops
/// loading them or a glyph is stretched to its square.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_map_draws_its_ship_button_from_the_discs_art() {
    let Some(source) = source() else { return };
    let mut walk = Walk::new(&source);
    walk.reach_mode_grid();
    walk.frontend.set_team_unlocks(Vec::new(), vec![(0, 0)], 2);
    walk.press(Cross);
    assert_eq!(walk.state(), w2048::NEW_FE_SHELL, "the map");
    walk.idle(60);
    let list = walk.frontend.draw_list();
    for (art, rect) in [
        ("Icon_Home_Canvas", [6.0, 22.0, 64.0, 32.0]),
        ("Icon_Team_Canvas", [70.0, 22.0, 32.0, 32.0]),
        ("Popup_New_Canvas", [86.0, 44.0, 32.0, 32.0]),
    ] {
        assert!(
            list.iter()
                .any(|draw| matches!(draw, Draw::Sprite { rect: at, .. } if *at == rect)),
            "{art} decoded and placed at {rect:?}"
        );
    }
    assert!(
        list.iter().any(|draw| matches!(draw,
            Draw::Text { text, .. } if text == "YOU HAVE UNLOCKED A NEW SHIP")),
        "the disc's own line"
    );
}

/// `Home` comes back to the screen it was opened from, the map or the mode grid, by pad and by
/// tap, also after a trip through one of its own screens (`options` hands back by a named
/// redirect through `save_2048_options`, the community page by naming `Home`). The mode grid's
/// house square is this build's (`docs/formats/2048-frontend.md`, "Between the map, Home and the
/// mode grid").
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn home_returns_to_the_screen_it_was_opened_from() {
    let Some(source) = source() else { return };
    let tap = |walk: &mut Walk, at: (f32, f32)| {
        assert!(walk.frontend.pointer(&oag_ui::pointer::Pointer {
            at: Some(at),
            moved: true,
            clicked: true,
            ..Default::default()
        }));
        walk.idle(40);
    };
    for from_map in [false, true] {
        let mut walk = Walk::new(&source);
        walk.reach_mode_grid();
        if from_map {
            walk.press(Cross);
            assert_eq!(walk.state(), w2048::NEW_FE_SHELL);
        }
        let origin = walk.state();
        let house = if from_map {
            (38.0, 38.0)
        } else {
            (922.0, 38.0)
        };
        // By pad: help in, back out.
        walk.press(Triangle);
        assert_eq!(walk.state(), w2048::HOME, "from {origin}");
        walk.press(Circle);
        assert_eq!(walk.state(), origin, "Circle from Home");
        // By tap: the house in, the tick (bottom right) out.
        tap(&mut walk, house);
        assert_eq!(walk.state(), w2048::HOME, "the house on {origin}");
        tap(&mut walk, (883.0, 480.0));
        assert_eq!(walk.state(), origin, "the tick on Home");
        // Through `options` and the community page, each of which returns to `Home` by a named hop.
        walk.press(Triangle);
        walk.route(&[Right, Right, Right, Cross]);
        assert_eq!(walk.state(), w2048::OPTIONS_CAMERA, "from {origin}");
        walk.route(&[Circle, Circle]);
        assert_eq!(walk.state(), w2048::HOME, "the options tick");
        walk.press(Circle);
        assert_eq!(walk.state(), origin, "Home after the options trip");
        walk.press(Triangle);
        walk.route(&[Right, Cross]);
        assert_eq!(walk.state(), w2048::COMMUNITY_ADHOC_CHECK);
        walk.press(Cross);
        assert_eq!(walk.state(), w2048::HOME, "the community tick");
        walk.press(Circle);
        assert_eq!(walk.state(), origin, "Home after the community trip");
    }
}

/// The hints on the map, `Home` and the mode grid are glyphs in the disc's label face and click
/// targets that press what they name. Fails if the face loses the drawn stand-in cells or a
/// screen stops naming a button.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_button_hints_are_click_targets_on_the_discs_face() {
    let Some(source) = source() else { return };
    let loaded = boot::load(&options(&source)).expect("the whole boot");
    let (face, role) = loaded.label_face.clone().expect("the label face");
    // The substitutes swap into a stand-in cell, so there is one per stand-in only if the face
    // was given that cell.
    let xbox = oag_ui::prompt::art_index("xbox-a").expect("the art");
    for index in 0..oag_2048::prompts::PROMPTS.glyphs.len() {
        assert!(
            face.cell(oag_ui::prompt::sub_char(index, xbox)).is_some(),
            "stand-in {index} has no glyph in the label face"
        );
    }
    let substitution = oag_ui::prompt::Substitution::reading(oag_2048::prompts::PROMPTS);
    let pressed = |walk: &Walk| {
        let list = walk.frontend.draw_list();
        oag_ui::hints::scan(&list, None, &substitution, &|wanted| {
            (wanted == Some(role)).then(|| oag_ui::hints::Face {
                atlas: &face,
                buttons: false,
                pens: oag_ui::font::Pens::default(),
            })
        })
        .iter()
        .map(|hint| hint.press)
        .collect::<Vec<_>>()
    };
    use oag_ui::hints::Press::Button as Hint;
    let mut walk = Walk::new(&source);
    walk.reach_mode_grid();
    assert_eq!(pressed(&walk), [Hint(Cross), Hint(Triangle)], "GAME MODE");
    walk.press(Cross);
    assert_eq!(walk.state(), w2048::NEW_FE_SHELL);
    assert_eq!(
        pressed(&walk),
        [Hint(Cross), Hint(Circle), Hint(Triangle)],
        "map"
    );
    walk.press(Triangle);
    assert_eq!(walk.state(), w2048::HOME);
    assert_eq!(pressed(&walk), [Hint(Cross), Hint(Circle)], "Home");
}

/// The map's badge strip: the profile's craft emblems and rank shield from the disc's art, a tap
/// that opens `Profile`, and back to the map. The rank reaches the front end through the fold of
/// the profile into the map (`boot::reveals2048::refresh`).
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_maps_badge_strip_shows_the_profile_and_a_tap_opens_it() {
    let Some(source) = source() else { return };
    let mut walk = Walk::new(&source);
    let reads = boot::reveals2048::MapReads::of_source(&source.display().to_string())
        .expect("the source opens");
    walk.reach_mode_grid();
    walk.press(Cross);
    assert_eq!(walk.state(), w2048::NEW_FE_SHELL, "the map");
    let title =
        oag_source::title::open_source(&source.display().to_string(), Vec::new(), Vec::new())
            .expect("the title")
            .title;
    boot::reveals2048::refresh(
        &mut walk.frontend,
        &reads,
        title,
        &oag_game::records::Store::default(),
        "2048",
    );
    walk.idle(180);
    let list = walk.frontend.draw_list();
    let sprites_at = |rect: [f32; 4]| {
        list.iter()
            .filter(|draw| matches!(draw, Draw::Sprite { rect: at, .. } if *at == rect))
            .count()
    };
    assert_eq!(sprites_at([788.0, 6.0, 64.0, 64.0]), 1, "the team emblem");
    assert_eq!(sprites_at([748.0, 6.0, 64.0, 64.0]), 1, "the class emblem");
    assert!(
        list.iter().any(|draw| matches!(draw,
            Draw::Sprite { rect, .. } if rect[0] > 854.0 && rect[0] + rect[2] < 898.0)),
        "the rank shield inside its square"
    );
    assert!(walk.frontend.pointer(&oag_ui::pointer::Pointer {
        at: Some((870.0, 40.0)),
        moved: true,
        clicked: true,
        ..Default::default()
    }));
    walk.idle(40);
    assert_eq!(walk.state(), w2048::PROFILE);
    walk.press(Circle);
    assert_eq!(walk.state(), w2048::NEW_FE_SHELL);
}

/// A reached speed lap's button is grey until the profile holds a run on it and green from then,
/// medal or none (`GameModeSpeedLapRace` `vtable+0x10`): the rows reach the map through the fold
/// of the profile (`boot::reveals2048::refresh`).
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_speed_lap_with_a_recorded_run_turns_green_on_the_map() {
    let Some(source) = source() else { return };
    let mut walk = Walk::new(&source);
    let reads = boot::reveals2048::MapReads::of_source(&source.display().to_string())
        .expect("the source opens");
    walk.reach_mode_grid();
    walk.press(Cross);
    assert_eq!(walk.state(), w2048::NEW_FE_SHELL, "the map");
    let title =
        oag_source::title::open_source(&source.display().to_string(), Vec::new(), Vec::new())
            .expect("the title")
            .title;
    let (speed_laps, others): (Vec<_>, Vec<_>) = walk
        .frontend
        .campaign_events()
        .iter()
        .map(|event| (event.name.clone(), event.role))
        .partition(|(_, role)| *role == oag_title::MapRole::SpeedLap);
    // Every other event passed, so the speed laps they gate are reached.
    walk.frontend.refresh_campaign_progress(|name| {
        others
            .iter()
            .any(|(other, _)| other == name)
            .then_some(oag_ui::frontend::EarnedTier::Pass)
    });
    let green =
        oag_ui::frontend::canvas_prism::tint(oag_ui::frontend::canvas_prism::colours::PASSED);
    // The speed laps sit in a later season than the map opens on: select one, so it is shown.
    assert!(walk.frontend.select_campaign_event(&speed_laps[0].0));
    walk.idle(180);
    let mut greens = |records: &oag_game::records::Store| {
        boot::reveals2048::refresh(&mut walk.frontend, &reads, title, records, "2048");
        walk.idle(2);
        walk.frontend
            .draw_list()
            .iter()
            .filter(|draw| matches!(draw, Draw::Sprite { color, .. } if *color == green))
            .count()
    };
    let mut records = oag_game::records::Store::default();
    let before = greens(&records);
    for (name, _) in &speed_laps {
        records.record_campaign("2048", name, None, None);
    }
    let after = greens(&records);
    assert!(
        after > before,
        "no speed lap turned green: {before} then {after}"
    );
}

/// `Profile`'s statistics panel: the profile's own name, rank, XP and craft at the draw's
/// places (`docs/ghidra/functions/vita-2048-eu-v104/profile-panel.md`), its header and tick
/// from the shell, and the screen walked by pad, mouse and touch.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_profile_screen_shows_the_profiles_own_numbers() {
    let Some(source) = source() else { return };
    let mut walk = Walk::new(&source);
    let reads = boot::reveals2048::MapReads::of_source(&source.display().to_string())
        .expect("the source opens");
    let title =
        oag_source::title::open_source(&source.display().to_string(), Vec::new(), Vec::new())
            .expect("the title")
            .title;
    let mut records = oag_game::records::Store::default();
    records.bank_xp(75_000);
    walk.frontend.set_player_name("nova");
    walk.reach_mode_grid();
    walk.route(&[Cross, Triangle, Right, Right, Cross]);
    assert_eq!(walk.state(), w2048::PROFILE);
    boot::reveals2048::refresh(&mut walk.frontend, &reads, title, &records, "2048");
    walk.idle(120);

    let list = walk.frontend.draw_list();
    let text_at = |at: (f32, f32)| {
        list.iter()
            .filter_map(|draw| match draw {
                Draw::Text { x, y, text, .. } | Draw::FacedText { x, y, text, .. }
                    if (*x, *y) == at =>
                {
                    Some(text.clone())
                }
                _ => None,
            })
            .next()
    };
    // 75000 is past the second threshold (60000) and 25000 short of the third.
    assert_eq!(text_at((218.0, 104.0)).as_deref(), Some("nova"));
    assert_eq!(text_at((218.0, 154.0)).as_deref(), Some("RANK 2"));
    assert_eq!(
        text_at((246.0, 246.0)).as_deref(),
        Some("NEXT RANK = +25000 XP")
    );
    assert_eq!(text_at((246.0, 324.0)).as_deref(), Some("TOTAL XP"));
    assert_eq!(text_at((246.0, 352.0)).as_deref(), Some("75000"));
    assert_eq!(text_at((548.0, 85.0)).as_deref(), Some("FEISAR SPEED"));
    assert_eq!(text_at((105.0, 30.0)).as_deref(), Some("PROFILE"));
    let filled = |rect: [f32; 4]| {
        list.iter()
            .any(|draw| matches!(draw, Draw::Fill { rect: at, .. } if *at == rect))
    };
    for rect in [
        [68.0, 94.0, 130.0, 130.0],
        [202.0, 94.0, 222.0, 46.0],
        [202.0, 144.0, 222.0, 80.0],
        [68.0, 228.0, 356.0, 62.0],
        [68.0, 294.0, 356.0, 130.0],
        [202.0, 198.0, 222.0, 26.0],
        // The XP bar: 15000 of the 40000 between rank 2 and rank 3.
        [202.0, 198.0, 83.25, 26.0],
        [528.0, 82.0, 362.0, 44.0],
        [15.0, 15.0, 70.0, 70.0],
        [822.0, 432.0, 122.0, 96.0],
    ] {
        assert!(filled(rect), "no panel at {rect:?}");
    }
    for emblem in [[464.0, 72.0, 64.0, 64.0], [424.0, 72.0, 64.0, 64.0]] {
        assert!(
            list.iter()
                .any(|draw| matches!(draw, Draw::Sprite { rect, .. } if *rect == emblem)),
            "no emblem at {emblem:?}"
        );
    }
    assert!(walk.frontend.hull_on_profile());
    assert!(walk.frontend.team_hull().is_some(), "the craft's hull");

    // Pad: Circle leaves by the shell's tick.
    walk.press(Circle);
    assert_eq!(walk.state(), w2048::HOME);
    // `Home` marks its first tile again, `Profile` is the third.
    walk.route(&[Right, Right, Cross]);
    assert_eq!(walk.state(), w2048::PROFILE);
    let click = |walk: &mut Walk, at: (f32, f32), moved: bool| {
        walk.frontend.pointer(&oag_ui::pointer::Pointer {
            at: Some(at),
            moved,
            clicked: true,
            ..Default::default()
        });
        walk.idle(40);
    };
    // Mouse: the tick, then back in by the pad. Touch (a click with no motion): the left arrow
    // to the statistics page, its right arrow back, then the tick.
    click(&mut walk, (883.0, 480.0), true);
    assert_eq!(walk.state(), w2048::HOME);
    walk.route(&[Right, Right, Cross]);
    click(&mut walk, (36.0, 257.0), false);
    assert_eq!(walk.state(), w2048::PROFILE_STATS);
    click(&mut walk, (924.0, 257.0), false);
    assert_eq!(walk.state(), w2048::PROFILE);
    click(&mut walk, (883.0, 480.0), false);
    assert_ne!(walk.state(), w2048::PROFILE);
}
