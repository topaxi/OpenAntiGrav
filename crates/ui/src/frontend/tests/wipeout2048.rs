//! Wipeout 2048's boot screens and touch grids, on a fixture shaped like
//! `NEWGUI/Intro_Definition.xml` and `Definition.xml` with no disc at all.
//!
//! The numbers are the real files' (`docs/formats/2048-frontend.md`), cut to
//! two tiles per grid; the disc-backed twin of this file is
//! `crates/game/tests/vita_2048_boot_ground_truth.rs`.

use super::*;

use crate::pointer::Pointer;
use oag_2048::frontend::states as w2048;

pub(super) const XML: &str = r#"
<Screen>
  <Variable global="Blue2048"><Values String="0xff19295d"></Values></Variable>
  <Variable global="Orange2048"><Values String="0xffdd580b"></Values></Variable>
  <Variable global="White2048"><Values String="0xffe1e4eb"></Values></Variable>
  <Variable global="Grey2048"><Values String="0xff717b96"></Values></Variable>
  <Variable global="Pass2048"><Values String="0xff018400"></Values></Variable>
  <Variable global="ElitePass2048"><Values String="0xfffef502"></Values></Variable>
  <Screen name="Boot Connect">
    <Image><Values x="0" y="0" width="960" height="544" Color="0xffffffff"></Values></Image>
  </Screen>
  <Screen name="Boot Studio Logo">
    <Image><Values x="480" y="272" width="960" height="128" Centred="true" src="Data\FE\Images\StudioLogo.gtf"></Values></Image>
    <Redirect name="Redirect" delay="4.0"><Values backward="none" forward="none"></Values><Default goto="Boot Intro Movie"></Default></Redirect>
    <Redirect name="Redirectbutton"><Values backward="none" forward="cross"></Values><Default goto="Boot Intro Movie"></Default></Redirect>
  </Screen>
  <Screen name="Boot Intro Movie">
    <Movie name="LogoMovie"><Values src="data/Videos/intro.mp4" repeat="false"></Values></Movie>
    <Redirect name="AutoRedirect" StartEnabled="false"><Values backward="none" forward="none"></Values><Default goto="Load Save Bootup"></Default></Redirect>
    <Redirect name="cross press"><Values forward="cross" backward="none"></Values><Default goto="Load Save Bootup"></Default></Redirect>
    <Redirect name="square press"><Values forward="square" backward="none"></Values><Default goto="Load Save Bootup"></Default></Redirect>
  </Screen>
  <Screen name="Load Save Bootup" type="HDDBoot">
    <Redirect name="Main Menu Redirect" StartEnabled="false"><Values forward="none" backward="none"></Values><Default goto="TitleScreen"></Default></Redirect>
  </Screen>
  <Screen name="TitleScreen">
    <Text delay="1.0"><Values x="480" y="370" align="centre" vertalign="middle" pulse="true" font="default" scale="1.0" idstring="BOOT_PRESS_ANY" color="FEGlobals->Blue2048"></Values></Text>
    <Redirect><Values forward="start" backward="none"></Values><Default goto="GameModeChoice"></Default></Redirect>
    <Redirect><Values forward="cross" backward="none"></Values><Default goto="GameModeChoice"></Default></Redirect>
  </Screen>
  <Screen name="overshell">
    <Screen name="newFEshell">
      <Screen name="GameModeChoice" type="GameModeChoice_Screen">
        <Image name="optionsTitleImg"><Values x="15" y="15" width="70" height="70" src="Data\FE\NewImages\Icon_Mode_HomeBut.gtf" color="FEGlobals->White2048"></Values></Image>
        <Text><Values idstring="FE_GAME_MODE" font="default" x="105" y="30" color="FEGlobals->Blue2048"></Values></Text>
        <TouchButton name="offline"><Values idstring="FE_SP_CAMPAIGN" x="167" y="190" width="140" height="140" toggle="true" StringWidthLimit="175" Src="Data\FE\NewImages\gamemodechoice\gm_SPCampaign.gtf"></Values></TouchButton>
        <TouchButton name="multiplayer"><Values idstring="FE_MP_CAMPAIGN" x="329" y="190" width="140" height="140" toggle="true" StringWidthLimit="150" Src="Data\FE\NewImages\gamemodechoice\gm_MPCampaign.gtf"></Values></TouchButton>
        <TouchButton name="confirmButton"><Values string="" redirect="newFEshell" x="822" y="432" width="122" height="96" Src="Data\FE\NewImages\Icon_Tick.gtf"></Values></TouchButton>
      </Screen>
      <Screen name="Home" type="Home">
        <TouchButton name="HomeTeamButton"><Values idstring="ER_TEAM" redirect="team" x="86" y="190" width="140" height="140" Src="Data\FE\NewImages\Icon_Team_HomeBut.gtf"></Values></TouchButton>
        <TouchButton name="HomeLowerButton"><Values idstring="FE_PROFILE" redirect="GameModeChoice" x="86" y="360" width="140" height="140" Src="Data\FE\NewImages\Icon_Team_HomeBut.gtf"></Values></TouchButton>
        <TouchButton><Values redirect="newFEshell" x="822" y="432" width="122" height="96" Src="Data\FE\NewImages\Icon_Tick.gtf"></Values></TouchButton>
      </Screen>
    </Screen>
  </Screen>
  <Screen name="teamshell">
    <Screen name="team">
      <TouchButton name="select_button"><Values redirect="PreviousScreen" x="822" y="432" width="122" height="96" Src="Data\FE\NewImages\Icon_Tick.gtf"></Values></TouchButton>
    </Screen>
  </Screen>
</Screen>
"#;

const VITA: (u32, u32) = (960, 544);

/// The chain `oag_2048::frontend::BOOT_PROFILE` resolves to, with the intro
/// movie's plan as given - `0` frames is "no demuxer", the state every run
/// is in until `oag-video` reads MP4.
pub(super) fn boot(intro_frames: usize) -> Frontend {
    boot_on(XML, intro_frames)
}

/// [`boot`] over another copy of the screens, for a test that needs a tile
/// the fixture does not carry.
pub(super) fn boot_on(xml: &str, intro_frames: usize) -> Frontend {
    let mut frontend = Frontend::booting(
        Sequence {
            steps: vec![
                Step {
                    state: w2048::BOOT_CONNECT,
                    movie: MoviePlan::none(VITA),
                },
                Step {
                    state: w2048::BOOT_STUDIO_LOGO,
                    movie: MoviePlan::none(VITA),
                },
                Step {
                    state: w2048::BOOT_INTRO_MOVIE,
                    movie: MoviePlan {
                        frames: intro_frames,
                        frame_rate: FRAME_RATE,
                        aspect: VITA,
                        has_picture: intro_frames > 0,
                    },
                },
                Step {
                    state: w2048::LOAD_SAVE_BOOTUP,
                    movie: MoviePlan::none(VITA),
                },
                Step {
                    state: w2048::TITLE_SCREEN,
                    movie: MoviePlan::none(VITA),
                },
            ],
            backdrop_parent: None,
        },
        Screens::from_xml(xml),
        StringTable::default(),
        Vec::new(),
        Vec::new(),
    );
    frontend.set_space(Space::VITA);
    frontend
}

pub(super) fn tick(frontend: &mut Frontend, input: &mut Input, held: u32) {
    input.begin_frame(held);
    frontend.update(1.0 / 60.0, input, None);
}

pub(super) fn press(frontend: &mut Frontend, input: &mut Input, button: Button) {
    tick(frontend, input, button.bit());
    tick(frontend, input, 0);
}

pub(super) fn reach_the_grid(frontend: &mut Frontend, input: &mut Input) {
    tick(frontend, input, 0);
    assert!(frontend.machine().is(w2048::BOOT_STUDIO_LOGO));
    // The fixture's intro has no picture, so it leaves by itself on the tick
    // after the press, and the save check passes through on the next one.
    press(frontend, input, Button::Cross);
    tick(frontend, input, 0);
    assert!(frontend.machine().is(w2048::TITLE_SCREEN));
    press(frontend, input, Button::Start);
    assert!(frontend.machine().is(w2048::GAME_MODE_CHOICE));
}

#[test]
fn boot_connect_leaves_on_its_first_tick_and_the_card_on_its_authored_delay() {
    let mut frontend = boot(30);
    let mut input = Input::new();
    assert!(frontend.machine().is(w2048::BOOT_CONNECT));
    tick(&mut frontend, &mut input, 0);
    assert!(frontend.machine().is(w2048::BOOT_STUDIO_LOGO));
    // 3.9 s: still the card.
    for _ in 0..234 {
        tick(&mut frontend, &mut input, 0);
    }
    assert!(frontend.machine().is(w2048::BOOT_STUDIO_LOGO));
    for _ in 0..8 {
        tick(&mut frontend, &mut input, 0);
    }
    assert!(frontend.machine().is(w2048::BOOT_INTRO_MOVIE));
    let notes = frontend.take_notes();
    assert!(
        notes.iter().any(|note| note.contains("4.0s delay ran out")),
        "{notes:#?}"
    );
}

#[test]
fn an_unmeasured_intro_is_skipped_and_says_so() {
    let mut frontend = boot(0);
    let mut input = Input::new();
    tick(&mut frontend, &mut input, 0);
    press(&mut frontend, &mut input, Button::Cross);
    assert!(
        frontend.machine().is(w2048::LOAD_SAVE_BOOTUP),
        "no picture, so the intro leaves with no button"
    );
    let notes = frontend.take_notes();
    assert_eq!(
        notes
            .iter()
            .filter(|note| note.contains("no picture"))
            .count(),
        1,
        "said once: {notes:#?}"
    );
}

#[test]
fn a_measured_intro_plays_out_and_fires_its_auto_redirect() {
    let mut frontend = boot(30);
    let mut input = Input::new();
    tick(&mut frontend, &mut input, 0);
    press(&mut frontend, &mut input, Button::Cross);
    assert!(frontend.is_playing_movie());
    for _ in 0..90 {
        tick(&mut frontend, &mut input, 0);
    }
    assert!(frontend.machine().is(w2048::TITLE_SCREEN));
}

#[test]
fn the_title_screen_leaves_on_its_own_redirects_to_the_mode_grid() {
    let mut frontend = boot(0);
    let mut input = Input::new();
    reach_the_grid(&mut frontend, &mut input);
    assert!(!frontend.is_finished(), "the grid is not the end");
}

#[test]
fn the_pad_chooses_and_confirms_a_mode_with_one_press() {
    let mut frontend = boot(0);
    let mut input = Input::new();
    reach_the_grid(&mut frontend, &mut input);
    press(&mut frontend, &mut input, Button::Cross);
    assert_eq!(frontend.chosen_mode(), Some("FE_SP_CAMPAIGN"));
    assert!(frontend.machine().is(w2048::NEW_FE_SHELL));
}

#[test]
fn the_pad_steps_over_a_greyed_network_mode() {
    let mut frontend = boot(0);
    let mut input = Input::new();
    reach_the_grid(&mut frontend, &mut input);
    press(&mut frontend, &mut input, Button::Right);
    press(&mut frontend, &mut input, Button::Cross);
    assert_eq!(
        frontend.chosen_mode(),
        Some("FE_SP_CAMPAIGN"),
        "the multiplayer tile is greyed: Right lands back on the only live tile"
    );
}

#[test]
fn the_team_grid_is_five_columns_by_four_rows_with_the_cursor_on_feisar_speed() {
    let mut frontend = boot(0);
    let mut input = Input::new();
    reach_the_grid(&mut frontend, &mut input);
    press(&mut frontend, &mut input, Button::Cross);
    press(&mut frontend, &mut input, Button::Cross);
    press(&mut frontend, &mut input, Button::Triangle);
    press(&mut frontend, &mut input, Button::Cross);
    assert!(frontend.machine().is(w2048::TEAM));
    let cells = |frontend: &Frontend| -> Vec<[f32; 4]> {
        frontend
            .draw_list()
            .iter()
            .filter_map(|draw| match draw {
                Draw::Fill { rect, color } if rect[2] == 80.0 && rect[3] == 65.0 => {
                    Some([rect[0], rect[1], color[0], color[1]])
                }
                _ => None,
            })
            .collect()
    };
    let drawn = cells(&frontend);
    assert_eq!(drawn.len(), 20, "5 x 4 cells: {drawn:?}");
    let first = drawn
        .iter()
        .find(|cell| cell[0] == 16.0 && cell[1] == 158.0);
    let second = drawn
        .iter()
        .find(|cell| cell[0] == 98.0 && cell[1] == 158.0);
    assert_ne!(first.map(|c| (c[2], c[3])), second.map(|c| (c[2], c[3])));
    // Right moves the ring one column: the cell at (98, 158) takes the
    // colour the first cell had.
    let ring = first.map(|c| (c[2], c[3]));
    press(&mut frontend, &mut input, Button::Right);
    let moved = cells(&frontend);
    let now = moved
        .iter()
        .find(|cell| cell[0] == 98.0 && cell[1] == 158.0)
        .map(|c| (c[2], c[3]));
    assert_eq!(now, ring);
}

/// The Select Team screen, entered the way the grid tests do, with `ratings`
/// injected.
fn team_screen(ratings: Vec<TeamRating>) -> (Frontend, Input) {
    let mut frontend = boot(0);
    frontend.set_team_ratings(ratings);
    let mut input = Input::new();
    reach_the_grid(&mut frontend, &mut input);
    press(&mut frontend, &mut input, Button::Cross);
    press(&mut frontend, &mut input, Button::Cross);
    press(&mut frontend, &mut input, Button::Triangle);
    press(&mut frontend, &mut input, Button::Cross);
    assert!(frontend.machine().is(w2048::TEAM));
    (frontend, input)
}

/// `(orange cells per row, numbers drawn)` of the panel's rows in `list`.
fn panel_rows(list: &[Draw]) -> ([usize; 4], Vec<String>) {
    let mut filled = [0; 4];
    let mut numbers = Vec::new();
    for draw in list {
        match draw {
            Draw::Fill { rect, color }
                if rect[2] == 22.0 && rect[3] == 27.0 && color[0] > 0.8 && color[1] < 0.4 =>
            {
                filled[((rect[1] - 307.0) / 30.0) as usize] += 1;
            }
            Draw::Text { x, text, .. } if *x == 910.0 => numbers.push(text.clone()),
            _ => {}
        }
    }
    (filled, numbers)
}

#[test]
fn the_team_panel_fills_one_orange_cell_per_rating_point_and_prints_the_number() {
    let rating = |craft, rows| TeamRating {
        team: "Feisar2048",
        craft,
        rows,
    };
    let (mut frontend, mut input) = team_screen(vec![
        rating(2, [8.0, 7.0, 4.0, 6.0]),
        rating(1, [0.0, 10.0, 11.0, 1.0]),
    ]);
    let (filled, numbers) = panel_rows(&frontend.draw_list());
    assert_eq!(filled, [8, 7, 4, 6], "Feisar Speed's four rows");
    assert_eq!(numbers, ["8", "7", "4", "6"]);
    // Agility is two rows down; a rating of 0 or 11 prints `--` (0x81453e54).
    press(&mut frontend, &mut input, Button::Down);
    press(&mut frontend, &mut input, Button::Down);
    let (filled, numbers) = panel_rows(&frontend.draw_list());
    assert_eq!(filled, [0, 10, 10, 1], "11 fills all ten");
    assert_eq!(numbers, ["--", "10", "--", "1"]);
}

#[test]
fn a_craft_with_no_rating_or_a_prototype_draws_no_rows() {
    let (mut frontend, mut input) = team_screen(Vec::new());
    assert_eq!(panel_rows(&frontend.draw_list()), ([0; 4], Vec::new()));
    // The prototype row shows a description in the original, not bars.
    let rating = |craft| TeamRating {
        team: "Feisar2048",
        craft,
        rows: [5.0; 4],
    };
    frontend.set_team_ratings((0..4).map(rating).collect());
    assert_eq!(
        panel_rows(&frontend.draw_list()).0,
        [5; 4],
        "Feisar Speed has rows"
    );
    for _ in 0..3 {
        press(&mut frontend, &mut input, Button::Down);
    }
    assert_eq!(
        panel_rows(&frontend.draw_list()),
        ([0; 4], Vec::new()),
        "prototype"
    );
}

#[test]
fn the_team_screen_names_the_craft_whose_hull_it_shows() {
    let (mut frontend, mut input) = team_screen(Vec::new());
    assert_eq!(
        frontend.team_hull(),
        Some(("Feisar2048", "3")),
        "Feisar Speed"
    );
    press(&mut frontend, &mut input, Button::Right);
    assert_eq!(frontend.team_hull(), Some(("AG_Systems2048", "3")));
    assert_eq!(
        boot(0).team_hull(),
        None,
        "only the Select Team screen has one"
    );
}

#[test]
fn a_tap_on_a_team_cell_selects_its_team_and_craft() {
    let mut frontend = boot(0);
    let mut input = Input::new();
    reach_the_grid(&mut frontend, &mut input);
    press(&mut frontend, &mut input, Button::Cross);
    press(&mut frontend, &mut input, Button::Cross);
    press(&mut frontend, &mut input, Button::Triangle);
    press(&mut frontend, &mut input, Button::Cross);
    assert!(frontend.machine().is(w2048::TEAM));
    let click = |at| Pointer {
        at: Some(at),
        moved: true,
        clicked: true,
        ..Pointer::default()
    };
    // Column 2 (Qirex), row 3 (prototype): x 16 + 2 * 82, y 158 + 3 * 67.
    assert!(frontend.pointer(&click((190.0, 370.0))));
    assert_eq!(frontend.team_choice(), Some(("Qirex2048", "4")));
    // The badge strip is not a button in the original's update.
    assert!(frontend.pointer(&click((50.0, 120.0))));
    assert_eq!(frontend.team_choice(), Some(("Qirex2048", "4")));
    // The seam between two cells: the later cell wins the overlap.
    assert!(frontend.pointer(&click((98.5, 160.0))));
    assert_eq!(frontend.team_choice(), Some(("AG_Systems2048", "3")));
}

/// The confirm tick on the team screen answers a click as Cross does: it leaves the screen
/// keeping the chosen team, and a click beside it does not.
#[test]
fn a_tap_on_the_team_screens_confirm_tick_leaves_it_with_the_choice_kept() {
    let (mut frontend, mut input) = team_screen(Vec::new());
    let click = |at| Pointer {
        at: Some(at),
        moved: true,
        clicked: true,
        ..Pointer::default()
    };
    assert!(frontend.pointer(&click((190.0, 370.0))));
    assert!(frontend.pointer(&click((700.0, 480.0))));
    tick(&mut frontend, &mut input, 0);
    assert!(
        frontend.machine().is(w2048::TEAM),
        "a click beside the tick stays"
    );
    // The tick's rect is 822,432 122x96.
    assert!(frontend.pointer(&click((880.0, 480.0))));
    tick(&mut frontend, &mut input, 0);
    assert!(
        !frontend.machine().is(w2048::TEAM),
        "the tick leaves the team screen"
    );
    assert_eq!(frontend.team_choice(), Some(("Qirex2048", "4")));
}

#[test]
fn the_shell_reaches_home_and_home_leads_to_team_and_back() {
    let mut frontend = boot(0);
    let mut input = Input::new();
    reach_the_grid(&mut frontend, &mut input);
    press(&mut frontend, &mut input, Button::Cross);
    press(&mut frontend, &mut input, Button::Cross);
    press(&mut frontend, &mut input, Button::Triangle);
    assert!(frontend.machine().is(w2048::HOME));
    press(&mut frontend, &mut input, Button::Cross);
    assert!(frontend.machine().is(w2048::TEAM), "`team` is now loaded");
    let notes = frontend.take_notes();
    assert!(
        notes.iter().any(|note| note.contains("firing team")),
        "{notes:#?}"
    );
    // Circle fires `select_button`'s own `redirect="PreviousScreen"`
    // (`Frontend::update_team`), which pops the back stack `redirect_touch`
    // pushed on the way in, landing back on `Home` rather than on a screen
    // name the tick never states.
    press(&mut frontend, &mut input, Button::Circle);
    assert!(
        frontend.machine().is(w2048::HOME),
        "PreviousScreen should return to Home"
    );
}

#[test]
fn a_click_on_a_tile_is_the_tap_and_a_click_elsewhere_is_nothing() {
    let mut frontend = boot(0);
    let mut input = Input::new();
    reach_the_grid(&mut frontend, &mut input);
    let click = |at| Pointer {
        at: Some(at),
        moved: true,
        clicked: true,
        ..Pointer::default()
    };
    // Inside the second tile, which is greyed: a tap there chooses nothing.
    assert!(frontend.pointer(&click((400.0, 250.0))));
    tick(&mut frontend, &mut input, 0);
    assert_eq!(frontend.chosen_mode(), None);
    // Between tiles: taken by the grid, choosing nothing.
    assert!(frontend.pointer(&click((320.0, 250.0))));
    tick(&mut frontend, &mut input, 0);
    assert_eq!(frontend.chosen_mode(), None);
    // The first tile, once: chosen and confirmed at the same tap (measured
    // on Vita3K, see `touch.rs`).
    assert!(frontend.pointer(&click((200.0, 250.0))));
    tick(&mut frontend, &mut input, 0);
    assert_eq!(frontend.chosen_mode(), Some("FE_SP_CAMPAIGN"));
    assert!(frontend.machine().is(w2048::NEW_FE_SHELL));
}

/// Whether the tile at `(x, y)` is filled in `Orange2048`, the tile's own pressed colour.
pub(super) fn focused(frontend: &Frontend, x: f32, y: f32) -> bool {
    frontend.draw_list().iter().any(|draw| {
        matches!(
            draw,
            Draw::Fill { rect, color }
                if (rect[0] - x).abs() < 0.01
                    && (rect[1] - y).abs() < 0.01
                    && *color == [221.0 / 255.0, 88.0 / 255.0, 11.0 / 255.0, 1.0]
        )
    })
}

/// The original's grids draw no focus under a finger; the pad's focus is the tile's pressed
/// colour, there from the first frame once the pad is the device in use.
#[test]
fn a_hover_moves_the_cursor_without_choosing_and_the_focus_follows_the_pad() {
    let mut frontend = boot(0);
    let mut input = Input::new();
    reach_the_grid(&mut frontend, &mut input);
    assert!(
        focused(&frontend, 167.0, 190.0),
        "the pad's focus is on entry"
    );
    let hover = Pointer {
        at: Some((400.0, 250.0)),
        moved: true,
        ..Pointer::default()
    };
    assert!(frontend.pointer(&hover));
    assert_eq!(frontend.chosen_mode(), None);
    assert!(!focused(&frontend, 167.0, 190.0), "a hover draws no focus");
    assert!(!focused(&frontend, 329.0, 190.0), "nor under the pointer");
    // The cursor is on the second tile; a pad step back lands on the first.
    press(&mut frontend, &mut input, Button::Left);
    assert!(focused(&frontend, 167.0, 190.0));
}

#[test]
fn the_boot_screens_draw_off_the_pad_and_only_the_movie_screen_plays() {
    let mut frontend = boot(30);
    let mut input = Input::new();
    tick(&mut frontend, &mut input, 0);
    assert!(!frontend.is_playing_movie());
    let card = frontend.draw_list();
    // Black clear, then the white ground, then the centred logo.
    assert!(matches!(card[1], Draw::Fill { color, .. } if color == [1.0, 1.0, 1.0, 1.0]));
    press(&mut frontend, &mut input, Button::Cross);
    assert!(frontend.is_playing_movie());
}

#[test]
fn a_centred_image_draws_from_its_middle() {
    let mut frontend = boot(0);
    frontend.placements = vec![(
        r"Data\FE\Images\StudioLogo.gtf".to_string(),
        Placed {
            x: 0,
            y: 0,
            width: 1024,
            height: 128,
            quad_extent: None,
            quad_centre: None,
            blend: None,
            scale: [1.0, 1.0],
        },
    )];
    let mut input = Input::new();
    tick(&mut frontend, &mut input, 0);
    let list = frontend.draw_list();
    let logo = list
        .iter()
        .find_map(|draw| match draw {
            Draw::Sprite { rect, .. } => Some(*rect),
            _ => None,
        })
        .expect("the card's logo");
    assert_eq!(logo, [0.0, 208.0, 960.0, 128.0]);
}

#[test]
fn a_middle_aligned_text_centres_its_line_once_the_face_is_known() {
    let mut frontend = boot(0);
    let mut input = Input::new();
    reach_the_grid(&mut frontend, &mut input);
    // Back on the title screen's static draw: the pen at the authored `y`
    // until the face height is set, half a line up after.
    let pen = |frontend: &Frontend| {
        frontend
            .draw_screen(w2048::TITLE_SCREEN)
            .iter()
            .find_map(|draw| match draw {
                Draw::Text { y, text, .. } if text == "BOOT_PRESS_ANY" => Some(*y),
                _ => None,
            })
            .expect("the prompt")
    };
    assert_eq!(pen(&frontend), 370.0);
    frontend.set_face_scales(vec![("NEOSANS_BOLD".to_string(), 0.6)], 37.0);
    assert_eq!(pen(&frontend), 370.0 - 18.5);
}

pub(super) fn reach_the_shell(frontend: &mut Frontend, input: &mut Input) {
    reach_the_grid(frontend, input);
    press(frontend, input, Button::Cross);
    assert!(frontend.machine().is(w2048::NEW_FE_SHELL));
}

pub(super) fn three_events() -> Vec<MapEvent> {
    [
        ("2048 - Event 2", 3.0, 5.0, Some("2048 - Event 1")),
        ("2048 - Event 1", 1.0, 5.0, None),
        ("2049 - Event 1", 11.0, 9.0, Some("2048 - Event 1")),
    ]
    .into_iter()
    .map(|(name, x, y, requires)| MapEvent {
        name: name.to_string(),
        // The base map's cell for a step: 55 + 4 x, 25 + 2 y.
        x: 55.0 + 4.0 * x,
        y: 25.0 + 2.0 * y,
        detail: "circuit / mode".to_string(),
        requires: requires.map(str::to_string),
        kind: EventIcon::Race,
        forced_craft: None,
        refused_craft: Vec::new(),
        card: crate::frontend::EventCard::default(),
        role: oag_title::MapRole::default(),
        rank_gated: false,
        rank_required: None,
    })
    .collect()
}

pub(super) fn pass_event_one(frontend: &mut Frontend) {
    frontend
        .refresh_campaign_progress(|name| (name == "2048 - Event 1").then_some(EarnedTier::Pass));
}

/// Two chained events - `"2048 - Event 2"` gated on `"2048 - Event 1"` -
/// for the locked/open/passed/elite tests below. Kept apart from
/// [`three_events`] so every test written against that fixture keeps
/// exercising an all-open map, the same shape it always has.
fn a_gated_event() -> Vec<MapEvent> {
    vec![
        MapEvent {
            name: "2048 - Event 1".to_string(),
            x: 59.0,
            y: 35.0,
            detail: "circuit / mode".to_string(),
            requires: None,
            kind: EventIcon::Race,
            forced_craft: None,
            refused_craft: Vec::new(),
            card: crate::frontend::EventCard::default(),
            role: oag_title::MapRole::default(),
            rank_gated: false,
            rank_required: None,
        },
        MapEvent {
            name: "2048 - Event 2".to_string(),
            x: 67.0,
            y: 35.0,
            detail: "circuit / mode".to_string(),
            requires: Some("2048 - Event 1".to_string()),
            kind: EventIcon::Race,
            forced_craft: None,
            refused_craft: Vec::new(),
            card: crate::frontend::EventCard::default(),
            role: oag_title::MapRole::default(),
            rank_gated: false,
            rank_required: None,
        },
    ]
}

#[test]
fn the_extra_tiles_come_after_the_authored_ones_and_launch_this_builds_pages() {
    let mut frontend = boot(0);
    frontend.set_extra_tiles(vec![
        ExtraTile {
            label: "RACEBOX".to_string(),
            launch: Launch::Page("race".to_string()),
        },
        ExtraTile {
            label: "REMIX".to_string(),
            launch: Launch::Page("oag.remix/remix".to_string()),
        },
    ]);
    let mut input = Input::new();
    reach_the_grid(&mut frontend, &mut input);
    // The two authored buttons (the tick is hidden), then the two extras:
    // the second greyed and stepped over: right twice lands on REMIX.
    for _ in 0..2 {
        press(&mut frontend, &mut input, Button::Right);
    }
    let list = frontend.draw_list();
    assert!(list.iter().any(|draw| matches!(
        draw,
        Draw::Text { text, .. } if text == "REMIX"
    )));
    press(&mut frontend, &mut input, Button::Cross);
    assert!(frontend.is_finished());
    assert_eq!(
        frontend.launch(),
        Some(&Launch::Page("oag.remix/remix".to_string()))
    );
}

/// MULTIPLAYER is the third tile of this build's, below RACEBOX and a mod's REMIX: the grid's pad steps
/// reach it after the other two and confirming it asks for the MULTIPLAYER page.
#[test]
fn the_multiplayer_tile_is_the_third_extra_and_launches_its_page() {
    let mut frontend = boot(0);
    frontend.set_extra_tiles(
        [
            ("RACEBOX", "race"),
            ("REMIX", "oag.remix/remix"),
            ("MULTIPLAYER", "multiplayer"),
        ]
        .map(|(label, page)| ExtraTile {
            label: label.to_string(),
            launch: Launch::Page(page.to_string()),
        })
        .to_vec(),
    );
    let mut input = Input::new();
    reach_the_grid(&mut frontend, &mut input);
    for _ in 0..3 {
        press(&mut frontend, &mut input, Button::Right);
    }
    let list = frontend.draw_list();
    let scale_of = |label: &str| {
        list.iter().find_map(|draw| match draw {
            Draw::Text { text, scale, .. } if text == label => Some(*scale),
            _ => None,
        })
    };
    let multiplayer = scale_of("MULTIPLAYER").expect("the tile's label is drawn");
    assert!(
        multiplayer < crate::frontend::touch::LABEL_SCALE,
        "a word wider than the tile is drawn smaller to fit it"
    );
    assert_eq!(
        scale_of("RACEBOX"),
        Some(crate::frontend::touch::LABEL_SCALE),
        "a word that fits keeps the label scale"
    );
    press(&mut frontend, &mut input, Button::Cross);
    assert!(frontend.is_finished());
    assert_eq!(
        frontend.launch(),
        Some(&Launch::Page("multiplayer".to_string()))
    );
}

#[test]
fn a_click_on_the_race_box_tile_asks_for_the_race_box() {
    let mut frontend = boot(0);
    frontend.set_extra_tiles(vec![ExtraTile {
        label: "RACEBOX".to_string(),
        launch: Launch::Page("race".to_string()),
    }]);
    let mut input = Input::new();
    reach_the_grid(&mut frontend, &mut input);
    let [x, y, w, h] = EXTRA_TILES[0];
    let click = Pointer {
        at: Some((x + w * 0.5, y + h * 0.5)),
        moved: true,
        clicked: true,
        ..Pointer::default()
    };
    assert!(frontend.pointer(&click));
    tick(&mut frontend, &mut input, 0);
    assert_eq!(frontend.launch(), Some(&Launch::Page("race".to_string())));
}

#[test]
fn a_campaign_opens_on_its_first_ungated_event_whatever_it_is_called() {
    let mut events = three_events();
    // "Side" is open from the start and listed first but gates nothing.
    for (event, name) in events.iter_mut().zip(["Side", "Start", "Gate C"]) {
        event.name = name.to_string();
        event.requires = (name == "Gate C").then(|| "Start".to_string());
    }
    let mut frontend = boot(0);
    frontend.set_campaign(events);
    let mut input = Input::new();
    reach_the_shell(&mut frontend, &mut input);
    assert_eq!(
        frontend.selected_event().map(|e| e.name.as_str()),
        Some("Start")
    );
}

#[test]
fn the_map_opens_on_the_first_seasons_first_event_and_the_pad_walks_it() {
    let mut frontend = boot(0);
    frontend.set_campaign(three_events());
    pass_event_one(&mut frontend);
    let mut input = Input::new();
    reach_the_shell(&mut frontend, &mut input);
    assert_eq!(
        frontend.selected_event().map(|e| e.name.as_str()),
        Some("2048 - Event 1")
    );
    press(&mut frontend, &mut input, Button::Right);
    assert_eq!(
        frontend.selected_event().map(|e| e.name.as_str()),
        Some("2048 - Event 2")
    );
    // Nothing further right on the same row within reach: the next season
    // is right and down, still the nearest that way.
    press(&mut frontend, &mut input, Button::Right);
    assert_eq!(
        frontend.selected_event().map(|e| e.name.as_str()),
        Some("2049 - Event 1")
    );
    press(&mut frontend, &mut input, Button::Left);
    assert_eq!(
        frontend.selected_event().map(|e| e.name.as_str()),
        Some("2048 - Event 2")
    );
    press(&mut frontend, &mut input, Button::Cross);
    press(&mut frontend, &mut input, Button::Cross);
    assert!(frontend.is_finished());
    assert_eq!(
        frontend.launch(),
        Some(&Launch::Event("2048 - Event 2".to_string()))
    );
}

#[test]
fn a_tile_is_the_baked_prism_in_its_states_colour_and_a_flat_face_without_one() {
    use crate::frontend::canvas_prism;
    let tinted = |frontend: &Frontend, colour: [f32; 3]| {
        let size = canvas_prism::layout().size;
        frontend
            .draw_list()
            .iter()
            .filter(|draw| {
                matches!(draw, Draw::Sprite { uv, color, .. }
                    if (uv[2], uv[3]) == (size.0 as f32 - 2.0, size.1 as f32 - 2.0)
                        && *color == canvas_prism::tint(colour))
            })
            .count()
    };
    let mut frontend = boot(0);
    frontend.set_campaign(three_events());
    pass_event_one(&mut frontend);
    let mut input = Input::new();
    reach_the_shell(&mut frontend, &mut input);
    assert_eq!(
        tinted(&frontend, canvas_prism::colours::PASSED),
        0,
        "no baked prism in the sheet: nothing draws it"
    );
    let size = canvas_prism::layout().size;
    frontend.placements.push((
        canvas_prism::TILE.to_string(),
        Placed {
            x: 0,
            y: 0,
            width: size.0,
            height: size.1,
            quad_extent: None,
            quad_centre: None,
            blend: None,
            scale: [1.0, 1.0],
        },
    ));
    assert_eq!(
        tinted(&frontend, canvas_prism::colours::PASSED),
        1,
        "the passed event is one green prism"
    );
    assert!(
        tinted(&frontend, canvas_prism::colours::OPEN) >= 1,
        "an open event is a grey one"
    );
}

/// A tap on the event card's Launch button - the centre of its hit rect.
pub(super) fn launch_button_tap() -> Pointer {
    Pointer {
        at: Some((880.0, 480.0)),
        moved: true,
        clicked: true,
        ..Pointer::default()
    }
}

#[test]
fn a_click_on_an_unselected_marker_selects_and_a_second_click_launches() {
    let mut frontend = boot(0);
    frontend.set_campaign(three_events());
    pass_event_one(&mut frontend);
    let mut input = Input::new();
    reach_the_shell(&mut frontend, &mut input);
    // The markers of the first two events are in view. The view follows the
    // selection, so read the marker's rect off the draw list.
    let marker_of = |frontend: &Frontend, at: usize| {
        let list = frontend.draw_list();
        list.iter()
            .filter_map(|draw| match draw {
                Draw::Fill { rect, color } if (rect[2] - 119.4).abs() < 0.1 && color[3] == 1.0 => {
                    Some(*rect)
                }
                _ => None,
            })
            .nth(at)
            .expect("a marker")
    };
    let second = marker_of(&frontend, 0);
    let click = |rect: [f32; 4]| Pointer {
        at: Some((rect[0] + 54.0, rect[1] + 54.0)),
        moved: true,
        clicked: true,
        ..Pointer::default()
    };
    assert!(frontend.pointer(&click(second)));
    tick(&mut frontend, &mut input, 0);
    assert!(!frontend.is_finished());
    assert_eq!(
        frontend.selected_event().map(|e| e.name.as_str()),
        Some("2048 - Event 2")
    );
    let again = marker_of(&frontend, 0);
    assert!(frontend.pointer(&click(again)));
    tick(&mut frontend, &mut input, 0);
    assert!(frontend.event_card_open());
    assert!(!frontend.is_finished(), "the second click opens the card");
    assert!(frontend.pointer(&launch_button_tap()));
    tick(&mut frontend, &mut input, 0);
    assert_eq!(
        frontend.launch(),
        Some(&Launch::Event("2048 - Event 2".to_string()))
    );
}

#[test]
fn a_gated_event_with_nothing_earned_yet_refuses_a_launch() {
    let mut frontend = boot(0);
    frontend.set_campaign(a_gated_event());
    let mut input = Input::new();
    reach_the_shell(&mut frontend, &mut input);
    // The d-pad never lands on a locked event (`map_focus`), a pointer does.
    press(&mut frontend, &mut input, Button::Right);
    assert_eq!(
        frontend.selected_event().map(|e| e.name.as_str()),
        Some("2048 - Event 1")
    );
    frontend.campaign.selected = 1;
    press(&mut frontend, &mut input, Button::Cross);
    assert!(
        !frontend.is_finished(),
        "a locked event must refuse to launch"
    );
    let notes = frontend.take_notes();
    assert!(
        notes.iter().any(|note| note.contains("is locked")),
        "{notes:#?}"
    );
}

/// One event restricted the way `"2050 - Event 5"` really is (no Agility, no
/// Speed) - `Feisar2048\3` (Feisar's own speed craft) is the one refused id
/// these tests exercise.
pub(super) fn a_restricted_event() -> Vec<MapEvent> {
    vec![MapEvent {
        name: "2048 - Event 1".to_string(),
        x: 59.0,
        y: 35.0,
        detail: "circuit / mode".to_string(),
        requires: None,
        kind: EventIcon::Race,
        forced_craft: None,
        refused_craft: vec!["Feisar2048\\3".to_string()],
        card: crate::frontend::EventCard::default(),
        role: oag_title::MapRole::default(),
        rank_gated: false,
        rank_required: None,
    }]
}

/// One event forcing a specific craft the way `"2048 - Event 4-2"` really
/// does - `refused_craft` is non-empty here too, to prove
/// [`Frontend::launch_selected_event`] never consults it once
/// [`MapEvent::forced_craft`] is `Some`, the precedence `race::load_event`
/// already applies.
pub(super) fn a_forced_event() -> Vec<MapEvent> {
    vec![MapEvent {
        name: "2048 - Event 1".to_string(),
        x: 59.0,
        y: 35.0,
        detail: "circuit / mode".to_string(),
        requires: None,
        kind: EventIcon::Race,
        forced_craft: Some("Qirex2048\\1".to_string()),
        refused_craft: vec!["Feisar2048\\3".to_string()],
        card: crate::frontend::EventCard::default(),
        role: oag_title::MapRole::default(),
        rank_gated: false,
        rank_required: None,
    }]
}

#[test]
fn a_restricted_event_refuses_a_launch_when_the_seeded_craft_is_forbidden() {
    let mut frontend = boot(0);
    frontend.set_campaign(a_restricted_event());
    frontend.seed_craft("Feisar2048\\3".to_string());
    let mut input = Input::new();
    reach_the_shell(&mut frontend, &mut input);
    press(&mut frontend, &mut input, Button::Cross);
    press(&mut frontend, &mut input, Button::Cross);
    assert!(
        !frontend.is_finished(),
        "the seeded craft is this event's own refused one"
    );
    let notes = frontend.take_notes();
    assert!(
        notes.iter().any(|note| note.contains("forbids")),
        "{notes:#?}"
    );
}

#[test]
fn a_restricted_event_launches_when_the_seeded_craft_is_allowed() {
    let mut frontend = boot(0);
    frontend.set_campaign(a_restricted_event());
    frontend.seed_craft("Feisar2048\\1".to_string());
    let mut input = Input::new();
    reach_the_shell(&mut frontend, &mut input);
    press(&mut frontend, &mut input, Button::Cross);
    press(&mut frontend, &mut input, Button::Cross);
    assert!(frontend.is_finished());
    assert_eq!(
        frontend.launch(),
        Some(&Launch::Event("2048 - Event 1".to_string()))
    );
}

#[test]
fn touching_team_overrides_the_seed_in_either_direction() {
    // Seeded with an allowed craft, then the player moves on `Team` to the
    // one this event forbids - `team_choice()` wins.
    let mut frontend = boot(0);
    frontend.set_campaign(a_restricted_event());
    frontend.seed_craft("Feisar2048\\1".to_string());
    frontend.touch.team_choice = Some((2, 2)); // Feisar2048, speed (suffix "3")
    let mut input = Input::new();
    reach_the_shell(&mut frontend, &mut input);
    press(&mut frontend, &mut input, Button::Cross);
    press(&mut frontend, &mut input, Button::Cross);
    assert!(
        !frontend.is_finished(),
        "team_choice() names the forbidden craft, overriding an allowed seed"
    );

    // The other way: seeded with the forbidden craft, then the player moves
    // to an allowed one.
    let mut frontend = boot(0);
    frontend.set_campaign(a_restricted_event());
    frontend.seed_craft("Feisar2048\\3".to_string());
    frontend.touch.team_choice = Some((2, 0)); // Feisar2048, fighter (suffix "1")
    let mut input = Input::new();
    reach_the_shell(&mut frontend, &mut input);
    press(&mut frontend, &mut input, Button::Cross);
    press(&mut frontend, &mut input, Button::Cross);
    assert!(frontend.is_finished());
}

#[test]
fn a_forced_event_launches_regardless_of_refused_craft_or_the_seed() {
    let mut frontend = boot(0);
    frontend.set_campaign(a_forced_event());
    frontend.seed_craft("Feisar2048\\3".to_string());
    let mut input = Input::new();
    reach_the_shell(&mut frontend, &mut input);
    press(&mut frontend, &mut input, Button::Cross);
    press(&mut frontend, &mut input, Button::Cross);
    assert!(frontend.is_finished());
    assert_eq!(
        frontend.launch(),
        Some(&Launch::Event("2048 - Event 1".to_string()))
    );
}

#[test]
fn a_click_on_a_restricted_events_marker_refuses_the_same_way_the_pad_does() {
    let mut frontend = boot(0);
    frontend.set_campaign(a_restricted_event());
    frontend.seed_craft("Feisar2048\\3".to_string());
    let mut input = Input::new();
    reach_the_shell(&mut frontend, &mut input);
    let marker = {
        let list = frontend.draw_list();
        list.iter()
            .filter_map(|draw| match draw {
                Draw::Fill { rect, color } if (rect[2] - 119.4).abs() < 0.1 && color[3] == 1.0 => {
                    Some(*rect)
                }
                _ => None,
            })
            .next()
            .expect("a marker")
    };
    let click = Pointer {
        at: Some((marker[0] + 54.0, marker[1] + 54.0)),
        moved: true,
        clicked: true,
        ..Pointer::default()
    };
    // First click selects (matching `a_click_on_an_unselected_marker...`'s
    // own shape) - the map opens on this event already selected here since
    // it is the only one, so this click already lands on the selected
    // marker and opens the card, whose Launch refuses.
    assert!(frontend.pointer(&click));
    tick(&mut frontend, &mut input, 0);
    assert!(frontend.pointer(&launch_button_tap()));
    tick(&mut frontend, &mut input, 0);
    assert!(
        !frontend.is_finished(),
        "the seeded craft is this event's own refused one"
    );
    let notes = frontend.take_notes();
    assert!(
        notes.iter().any(|note| note.contains("forbids")),
        "{notes:#?}"
    );
}

#[test]
fn refresh_campaign_progress_opens_a_gated_event_once_its_own_gate_is_passed() {
    let mut frontend = boot(0);
    frontend.set_campaign(a_gated_event());
    let mut input = Input::new();
    reach_the_shell(&mut frontend, &mut input);
    frontend
        .refresh_campaign_progress(|name| (name == "2048 - Event 1").then_some(EarnedTier::Pass));
    press(&mut frontend, &mut input, Button::Right);
    press(&mut frontend, &mut input, Button::Cross);
    press(&mut frontend, &mut input, Button::Cross);
    assert_eq!(
        frontend.launch(),
        Some(&Launch::Event("2048 - Event 2".to_string())),
        "Event 1 was passed, so Event 2's own gate is now open"
    );
}

#[test]
fn refresh_campaign_progress_colours_a_marker_in_the_canvases_own_state_colour() {
    let mut frontend = boot(0);
    frontend.set_campaign(a_gated_event());
    let mut input = Input::new();
    reach_the_shell(&mut frontend, &mut input);
    frontend
        .refresh_campaign_progress(|name| (name == "2048 - Event 1").then_some(EarnedTier::Elite));
    let elite = crate::frontend::canvas_prism::tint(crate::frontend::canvas_prism::colours::ELITE);
    let list = frontend.draw_list();
    assert!(
        list.iter()
            .any(|draw| matches!(draw, Draw::Fill { color, .. } if *color == elite)),
        "Event 1's own marker should draw in the elite state's colour"
    );
}

/// What the canvas paints for an event that is not reached yet
/// (`TouchCampaign_ApplyEventStates` `0x810ef78c`): state 1, the cells flat in the
/// state's tint, no prism and no glyph; and the ring cells of the walk that reaches
/// it, light stripes on the main chain before it is reached, dark stripes after.
/// Every cell picture sits at its own x in the sheet, so a sprite's `uv` names its
/// fill.
#[test]
fn an_unreached_event_is_a_flat_tint_with_a_light_ring_and_the_reached_one_a_prism_with_a_dark_ring()
 {
    use crate::frontend::{canvas_cells, canvas_prism};
    let mut frontend = boot(0);
    let mut events = a_gated_event();
    for event in &mut events {
        event.role = oag_title::MapRole::Chain;
    }
    frontend.set_campaign(events);
    let mut input = Input::new();
    reach_the_shell(&mut frontend, &mut input);
    let prism = canvas_prism::layout().size;
    let mut put = |name: &str, x: u32, size: (u32, u32)| {
        frontend.placements.push((
            name.to_string(),
            Placed {
                x,
                y: 0,
                width: size.0,
                height: size.1,
                quad_extent: None,
                quad_centre: None,
                blend: None,
                scale: [1.0, 1.0],
            },
        ));
    };
    put(canvas_prism::TILE, 0, prism);
    for fill in 0..=4_u8 {
        for up in [true, false] {
            put(
                canvas_cells::name(fill, up),
                1000 + u32::from(fill) * 200 + if up { 0 } else { 100 },
                canvas_cells::layout(up).size,
            );
        }
    }
    let list = frontend.draw_list();
    // The colours of the sprites of one fill, by the x its pictures start at in
    // the sheet (one texel in from the picture's edge).
    let of_fill = |fill: u32| -> Vec<[f32; 4]> {
        list.iter()
            .filter_map(|draw| match draw {
                Draw::Sprite { uv, color, .. }
                    if [0, 100]
                        .iter()
                        .any(|up_down| uv[0] == (1000 + fill * 200 + up_down) as f32 + 1.0) =>
                {
                    Some(*color)
                }
                _ => None,
            })
            .collect()
    };
    let prisms = list
        .iter()
        .filter(|draw| {
            matches!(draw, Draw::Sprite { uv, .. }
                if (uv[0], uv[2], uv[3]) == (1.0, prism.0 as f32 - 2.0, prism.1 as f32 - 2.0))
        })
        .count();
    assert_eq!(
        prisms, 1,
        "Event 1 is open and raised; Event 2 is not reached"
    );
    let flat = of_fill(0);
    assert_eq!(flat.len(), 6, "Event 2's six cells, flat: {flat:?}");
    assert!(
        flat.iter()
            .all(|colour| *colour == canvas_prism::tint(canvas_prism::colours::UNREACHED)),
        "in the chain's state 1 tint"
    );
    assert!(!of_fill(4).is_empty(), "the reached event's dark stripes");
    assert!(
        !of_fill(3).is_empty(),
        "the unreached event's light stripes"
    );
    assert!(
        of_fill(1).is_empty() && of_fill(2).is_empty(),
        "no branch here"
    );
}

/// A branch's events take the branch tints and dots: `0x810ef536` paints an
/// unreached one flat in `0x817327c8` with light dots (fill 1), and a reached one
/// raised with dark dots (fill 2).
#[test]
fn a_branch_is_flat_in_its_own_tint_with_light_dots_until_reached_then_dark_dots() {
    use crate::frontend::{canvas_cells, canvas_prism};
    let event = |name: &str, x: f32, requires: Option<&str>, role: oag_title::MapRole| MapEvent {
        name: name.to_string(),
        x,
        y: 35.0,
        detail: "circuit / mode".to_string(),
        requires: requires.map(str::to_string),
        kind: EventIcon::Race,
        forced_craft: None,
        refused_craft: Vec::new(),
        card: crate::frontend::EventCard::default(),
        role,
        rank_gated: false,
        rank_required: None,
    };
    let mut frontend = boot(0);
    frontend.set_campaign(vec![
        event("start", 59.0, None, oag_title::MapRole::Chain),
        event("branch", 67.0, Some("start"), oag_title::MapRole::Branch),
    ]);
    let mut input = Input::new();
    reach_the_shell(&mut frontend, &mut input);
    for fill in 0..=4_u8 {
        for up in [true, false] {
            frontend.placements.push((
                canvas_cells::name(fill, up).to_string(),
                Placed {
                    x: 1000 + u32::from(fill) * 200 + if up { 0 } else { 100 },
                    y: 0,
                    width: canvas_cells::layout(up).size.0,
                    height: canvas_cells::layout(up).size.1,
                    quad_extent: None,
                    quad_centre: None,
                    blend: None,
                    scale: [1.0, 1.0],
                },
            ));
        }
    }
    let colours_of = |frontend: &Frontend, fill: u32| -> Vec<[f32; 4]> {
        frontend
            .draw_list()
            .iter()
            .filter_map(|draw| match draw {
                Draw::Sprite { uv, color, .. }
                    if [0, 100]
                        .iter()
                        .any(|up_down| uv[0] == (1000 + fill * 200 + up_down) as f32 + 1.0) =>
                {
                    Some(*color)
                }
                _ => None,
            })
            .collect()
    };
    let flat = colours_of(&frontend, 0);
    assert_eq!(flat.len(), 6, "the unreached branch event, flat: {flat:?}");
    assert!(
        flat.iter()
            .all(|c| *c == canvas_prism::tint(canvas_prism::colours::UNREACHED_BRANCH)),
        "a branch's own state 1 tint, not the chain's"
    );
    assert!(!colours_of(&frontend, 1).is_empty(), "light dots");
    assert!(colours_of(&frontend, 2).is_empty());
    frontend.refresh_campaign_progress(|name| (name == "start").then_some(EarnedTier::Pass));
    assert!(colours_of(&frontend, 0).is_empty(), "no flat cell left");
    assert!(
        !colours_of(&frontend, 2).is_empty(),
        "dark dots once reached"
    );
    assert!(colours_of(&frontend, 1).is_empty());
}

/// An event that authors the original's "locked" option (a rank-gated side
/// challenge) has no tile, no ring and no cursor until a pass is earned on it.
#[test]
fn a_rank_gated_event_is_hidden_from_the_map_and_the_pad_until_it_is_passed() {
    let mut events = a_gated_event();
    events[1].requires = None;
    events[1].rank_gated = true;
    let mut frontend = boot(0);
    frontend.set_campaign(events);
    let mut input = Input::new();
    reach_the_shell(&mut frontend, &mut input);
    let tiles = |frontend: &Frontend| {
        use crate::frontend::canvas_prism::{colours, tint};
        frontend
            .draw_list()
            .iter()
            .filter(|draw| {
                matches!(draw, Draw::Fill { color, .. }
                    if *color == tint(colours::OPEN) || *color == tint(colours::PASSED))
            })
            .count()
    };
    assert_eq!(
        tiles(&frontend),
        1,
        "Event 1 only; the gated event draws nothing"
    );
    press(&mut frontend, &mut input, Button::Right);
    assert_eq!(
        frontend.selected_event().map(|e| e.name.as_str()),
        Some("2048 - Event 1"),
        "the pad does not land on a hidden event"
    );
    frontend
        .refresh_campaign_progress(|name| (name == "2048 - Event 2").then_some(EarnedTier::Pass));
    assert_eq!(tiles(&frontend), 2, "a pass earned on it shows it");
    press(&mut frontend, &mut input, Button::Right);
    assert_eq!(
        frontend.selected_event().map(|e| e.name.as_str()),
        Some("2048 - Event 2")
    );
}

#[test]
fn campaign_event_state_reads_locked_open_passed_and_elite_without_driving_input() {
    let mut frontend = boot(0);
    frontend.set_campaign(a_gated_event());
    let mut input = Input::new();
    reach_the_shell(&mut frontend, &mut input);
    assert_eq!(
        frontend.campaign_event_state("2048 - Event 1"),
        Some(ProgressState::Open)
    );
    assert_eq!(
        frontend.campaign_event_state("2048 - Event 2"),
        Some(ProgressState::Locked)
    );
    assert_eq!(frontend.campaign_event_state("no such event"), None);
    frontend
        .refresh_campaign_progress(|name| (name == "2048 - Event 1").then_some(EarnedTier::Pass));
    assert_eq!(
        frontend.campaign_event_state("2048 - Event 1"),
        Some(ProgressState::Passed)
    );
    assert_eq!(
        frontend.campaign_event_state("2048 - Event 2"),
        Some(ProgressState::Open),
        "Event 1's own gate is satisfied by a bare pass"
    );
}

#[test]
fn a_map_with_no_events_says_so_and_launches_nothing() {
    let mut frontend = boot(0);
    let mut input = Input::new();
    reach_the_shell(&mut frontend, &mut input);
    press(&mut frontend, &mut input, Button::Cross);
    assert!(!frontend.is_finished());
    assert!(frontend.draw_list().iter().any(|draw| matches!(
        draw,
        Draw::Text { text, .. } if text.contains("no campaign events")
    )));
}

#[test]
fn a_drag_or_a_wheel_pans_the_campaign_map_and_selects_nothing() {
    let mut frontend = boot(0);
    frontend.set_campaign(three_events());
    let mut input = Input::new();
    reach_the_shell(&mut frontend, &mut input);
    let first_marker = |frontend: &Frontend| {
        frontend
            .draw_list()
            .iter()
            .find_map(|draw| match draw {
                Draw::Fill { rect, color } if (rect[2] - 119.4).abs() < 0.1 && color[3] == 1.0 => {
                    Some(*rect)
                }
                _ => None,
            })
            .expect("a marker in view")
    };
    let selected = frontend.selected_event().map(|e| e.name.clone());
    let before = first_marker(&frontend);
    // The scroll follows the finger: up and left reveals what is below and
    // to the right. The picture moves with the canvas camera's shear: 2.7 %
    // further across than the finger, and 4.7 % of the way down, across.
    let drag = |dx: f32, dy: f32| Pointer {
        drag: (dx, dy),
        ..Pointer::default()
    };
    assert!(frontend.pointer(&drag(-20.0, -30.0)));
    let after = first_marker(&frontend);
    let moved = (after[0] - before[0], after[1] - before[1]);
    assert!((moved.0 + 19.118).abs() < 0.01, "{moved:?}");
    assert!((moved.1 + 30.0).abs() < 0.01, "{moved:?}");
    // A wheel detent is one tile row down the canvas.
    let wheel = Pointer {
        scroll: 1,
        ..Pointer::default()
    };
    assert!(frontend.pointer(&wheel));
    let row = first_marker(&frontend)[1] - after[1];
    assert!((row + 95.45).abs() < 0.05, "{row}");
    // Dragged back far past the top-left limit it gives only against the
    // rubber band - never more than half a view - and let go, it springs
    // back onto the limit.
    let view = frontend.space().size;
    let corner = (frontend.campaign.limits(0).0, frontend.campaign.limits(1).0);
    assert!(frontend.pointer(&drag(1e6, 1e6)));
    let banded = frontend.campaign.scroll();
    assert!(
        banded.0 < corner.0 && banded.0 > corner.0 - view.0 * 0.5,
        "{banded:?}"
    );
    assert!(
        banded.1 < corner.1 && banded.1 > corner.1 - view.1 * 0.5,
        "{banded:?}"
    );
    assert_eq!(frontend.selected_event().map(|e| e.name.clone()), selected);
    assert!(frontend.pointer(&Pointer {
        released: true,
        ..Pointer::default()
    }));
    for _ in 0..120 {
        frontend.update(1.0 / 60.0, &mut input, None);
    }
    let rest = frontend.campaign.scroll();
    assert!(
        (rest.0 - corner.0).abs() < 0.01 && (rest.1 - corner.1).abs() < 0.01,
        "rests on the limit: {rest:?} against {corner:?}"
    );
}

#[test]
fn a_flick_coasts_the_campaign_map_on_after_the_finger_lifts() {
    let mut frontend = boot(0);
    frontend.set_campaign(three_events());
    let mut input = Input::new();
    reach_the_shell(&mut frontend, &mut input);
    let first_x = |frontend: &Frontend| {
        frontend
            .draw_list()
            .iter()
            .find_map(|draw| match draw {
                Draw::Fill { rect, color } if (rect[2] - 119.4).abs() < 0.1 && color[3] == 1.0 => {
                    Some(rect[0])
                }
                _ => None,
            })
            .expect("a marker in view")
    };
    let start = first_x(&frontend);
    let mut drag = Pointer {
        pressed: true,
        drag: (-8.0, 0.0),
        ..Pointer::default()
    };
    for _ in 0..5 {
        assert!(frontend.pointer(&drag));
        frontend.update(1.0 / 60.0, &mut input, None);
        drag.pressed = false;
    }
    let lifted = first_x(&frontend);
    // 40 px of finger is 40 px of scroll, which the canvas camera's shear
    // turns into 41.07 px of picture.
    assert!(
        (lifted - (start - 41.074)).abs() < 0.01,
        "followed the finger: {lifted} from {start}"
    );
    assert!(frontend.pointer(&Pointer {
        released: true,
        ..Pointer::default()
    }));
    for _ in 0..240 {
        frontend.update(1.0 / 60.0, &mut input, None);
    }
    let coasted = lifted - first_x(&frontend);
    // 8 px a tick is 480 px a second, which coasts 480 / FRICTION.
    let expected = 480.0 / crate::kinetic::FRICTION;
    assert!((coasted - expected).abs() < 40.0, "coasted {coasted}");
}
