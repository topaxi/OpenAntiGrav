//! Every screen over the menus is an entry on the activity stack (ADR-0104): opening one pushes
//! it, and BACK, by pad or by the pointer, pops it to the exact page and row it was opened from.
//! One test per screen, each going in and out twice: once by the pad's Back, once by the
//! pointer's (the footer's BACK hint where the screen draws one, else the right button).

use super::{Run, drive_with, text};

/// Runs `script` with no mods but the built-in ones, so no mod's row moves the menus.
fn without_mods(image: &std::path::Path, tag: &str, script: &str) -> Run {
    let none = oag_testdata::scratch::dir(&format!("drive-{tag}-mods"));
    let mods = none.to_string_lossy().into_owned();
    let run = drive_with(image, tag, script, None, &[("OAG_MODS", &mods)]);
    assert!(run.output.status.success(), "{}", run.why_not_success());
    run
}

/// A page and the id of the row focused on it.
type At = (String, String);

fn at(state: &serde_json::Value) -> At {
    (
        text(state, &["page"]).unwrap_or_default().to_string(),
        text(state, &["screen", "focus", "id"])
            .unwrap_or_default()
            .to_string(),
    )
}

/// The screen kind and focused row of the state before each opening of `kind`, and of the
/// state after each leaving of it.
fn transitions(run: &Run, kind: &str) -> (Vec<At>, Vec<At>) {
    let kind_of =
        |s: &serde_json::Value| text(s, &["screen", "kind"]).unwrap_or_default().to_string();
    let focus = |s: &serde_json::Value| {
        text(s, &["screen", "focus", "id"])
            .unwrap_or_default()
            .to_string()
    };
    let (mut opened, mut returned) = (Vec::new(), Vec::new());
    for pair in run.states.windows(2) {
        match (kind_of(&pair[0]) == kind, kind_of(&pair[1]) == kind) {
            (false, true) => opened.push((kind_of(&pair[0]), focus(&pair[0]))),
            (true, false) => returned.push((kind_of(&pair[1]), focus(&pair[1]))),
            _ => {}
        }
    }
    (opened, returned)
}

/// Asserts each BACK off `kind` came back to the page and row it was opened from.
fn assert_in_and_out_of(opened: &[At], returned: &[At], kind: &str) {
    assert_eq!(opened, returned, "BACK off {kind} came back somewhere else");
    assert!(
        returned.iter().all(|(page, _)| page == "page"),
        "BACK off {kind} landed on another screen: {returned:?}"
    );
}

/// Asserts the screen `kind` was opened twice and each BACK off it came back to the page and row
/// it was opened from: the last state before each opening against the first after each leaving.
fn assert_in_and_out(run: &Run, kind: &str) {
    let on = |s: &serde_json::Value| text(s, &["screen", "kind"]) == Some(kind);
    let (mut opened, mut returned) = (Vec::<At>::new(), Vec::<At>::new());
    for pair in run.states.windows(2) {
        match (on(&pair[0]), on(&pair[1])) {
            (false, true) => opened.push(at(&pair[0])),
            (true, false) => returned.push(at(&pair[1])),
            _ => {}
        }
    }
    assert_eq!(opened.len(), 2, "{kind} opened from {opened:?}");
    assert_eq!(opened, returned, "BACK off {kind} came back somewhere else");
}

/// Wipeout Pure's SINGLE PLAYER chain: BACK on its first screen pops it to the main menu with
/// the cursor on the row that opened it, by the triangle (Pure's Back) and by the right button
/// (the chain's footer draws no BACK hint).
/// A step into the chain and back stays inside the chain.
#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn pure_single_player_pops_back_to_the_row_that_opened_it() {
    let Some(image) = oag_testdata::image("pure-psp-eu.chd") else {
        return;
    };
    let run = without_mods(
        &image,
        "screens-pure-chain",
        "boot; until stage=menu within 3000; select campaign; press cross; \
         until screen=pure-chain; expect screen.id=mode; ticks 20; press down; ticks 10; expect focus!=\"SINGLE RACE\"; press cross; \
         until screen.id!=mode; press triangle; until screen.id=mode; \
         press triangle; until screen=page; ticks 10; \
         press cross; until screen=pure-chain; ticks 10; click right; \
         until screen=page; ticks 10",
    );
    assert_in_and_out(&run, "pure-chain");
}

/// The LOCAL MULTIPLAYER boot `--players 2 --preseat` makes: the window layout screen with two
/// people seated, its cursor taken to START, and START opening the seat assignment.
pub(super) const TO_THE_SEATS: &str = "boot; until screen=window-layout within 300; ticks 30; \
     press down; ticks 10; press down; ticks 10; press down; ticks 10; \
     expect focus=start; press cross; until screen=seat-assign within 300; ticks 60";

/// LOCAL MULTIPLAYER's seat assignment: BACK pops it to the window layout screen with the
/// cursor on START, by the circle and by the right button.
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn the_seat_assignment_pops_back_to_the_layout_on_its_start_row() {
    let Some(image) = super::pulse() else {
        return;
    };
    let none = oag_testdata::scratch::dir("drive-screens-seats-mods");
    let mods = none.to_string_lossy().into_owned();
    let run = super::drive_args(
        &image,
        "screens-seats",
        &format!(
            "{TO_THE_SEATS}; press circle; until screen=window-layout; ticks 30; \
             press cross; until screen=seat-assign; ticks 60; click right; \
             until screen=window-layout; ticks 30"
        ),
        None,
        &[("OAG_MODS", &mods)],
        &["--players", "2", "--preseat"],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    assert_in_and_out(&run, "seat-assign");
}

/// LOCAL MULTIPLAYER's window layout: BACK pops it to the join screen it was pushed over, with
/// the cursor where it was, by the circle and by the right button; the join screen's START
/// pushes it again.
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn the_window_layout_pops_back_to_the_join_screen() {
    let Some(image) = super::pulse() else {
        return;
    };
    let none = oag_testdata::scratch::dir("drive-screens-layout-mods");
    let mods = none.to_string_lossy().into_owned();
    let run = super::drive_args(
        &image,
        "screens-layout",
        "boot; until screen=window-layout within 300; ticks 30; press circle; \
         until screen=join; ticks 30; press start; until screen=window-layout; ticks 30; \
         click right; until screen=join; ticks 30",
        None,
        &[("OAG_MODS", &mods)],
        &["--players", "2", "--preseat"],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let (opened, returned) = transitions(&run, "window-layout");
    assert_eq!(opened.len(), 2, "{opened:?}");
    assert_eq!(returned.len(), 2, "{returned:?}");
    assert!(
        returned.iter().all(|(kind, _)| kind == "join"),
        "BACK off the layout landed off the join screen: {returned:?}"
    );
    assert_eq!(returned[0], returned[1], "the join screen's cursor moved");
    assert_eq!(
        returned[1], opened[1],
        "BACK off the layout came back to another row of the join screen"
    );
}

/// LOCAL MULTIPLAYER's join screen: BACK with nobody seated pops it to the MULTIPLAYER page with
/// the cursor on LOCAL MULTIPLAYER, by the circle and by the right button.
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn the_join_screen_pops_back_to_local_multiplayer() {
    let Some(image) = super::pulse() else {
        return;
    };
    let run = without_mods(
        &image,
        "screens-join",
        "boot; until stage=menu within 3000; select multiplayer; press cross; \
         until page=multiplayer; select multiplayer_local; press cross; until screen=join; \
         ticks 30; press circle; until screen=page; expect focus=multiplayer_local; ticks 30; \
         press cross; until screen=join; ticks 30; click right; until screen=page; ticks 30",
    );
    assert_in_and_out(&run, "join");
}

/// The race box's Track Select: BACK pops it to the RACE page with the cursor on START, by
/// the circle and by the footer's BACK hint. Ship Select's BACK comes back to Track Select with
/// the cursor on the track that was confirmed.
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn the_selection_screens_pop_back_to_where_they_were_opened() {
    let Some(image) = super::pulse() else {
        return;
    };
    let run = without_mods(
        &image,
        "screens-picker",
        "boot; until stage=menu within 3000; select racebox; press cross; until page=race; \
         select launch_race; press cross; until screen=picker; ticks 30; press circle; \
         until screen=page; expect focus=START; ticks 30; \
         press cross; until screen=picker; ticks 30; draw; click hint circle; \
         until screen=page; ticks 30; \
         press cross; until screen.id=track-select; ticks 30; press down; ticks 20; \
         press cross; until screen.id=ship-select; ticks 30; press circle; \
         until screen.id=track-select; ticks 10",
    );
    let (opened, returned) = transitions(&run, "picker");
    assert_eq!(opened.len(), 3, "{opened:?}");
    assert_eq!(returned.len(), 2, "{returned:?}");
    assert_in_and_out_of(&opened[..2], &returned, "picker");
    // The track confirmed is the track Track Select reopens on.
    let focus_on = |id: &str| {
        (run.states.iter())
            .filter(|s| text(s, &["screen", "id"]) == Some(id))
            .map(|s| {
                text(s, &["screen", "focus", "id"])
                    .unwrap_or_default()
                    .to_string()
            })
            .collect::<Vec<_>>()
    };
    let tracks = focus_on("track-select");
    let confirmed = tracks[..tracks.len() - 1]
        .last()
        .expect("Track Select reported a focus")
        .clone();
    assert_ne!(
        confirmed, tracks[0],
        "the cursor never left the first track"
    );
    assert_eq!(
        tracks.last(),
        Some(&confirmed),
        "Ship Select's BACK came back to another track"
    );
}

/// The Race Campaign: BACK on `Grid Selection` pops it to the main menu with the cursor on the
/// campaign row, by the circle and by the right button; BACK on `Cell Selection` steps back to
/// `Grid Selection` on the tier it opened.
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn the_race_campaign_pops_back_to_the_campaign_row() {
    let Some(image) = super::pulse() else {
        return;
    };
    let run = without_mods(
        &image,
        "screens-campaign",
        "boot; until stage=menu within 3000; select campaign; press cross; \
         until screen=campaign; ticks 30; expect focus=grid0; \
         press cross; until screen.id=cell; ticks 30; press down; ticks 10; press circle; \
         until screen.id=grid; expect focus=grid0; ticks 10; press circle; until screen=page; ticks 30; \
         press cross; until screen=campaign; ticks 30; click right; until screen=page; ticks 30",
    );
    assert_in_and_out(&run, "campaign");
}

/// LAN's host list, after JOIN GAME's Ship Select: BACK pops it to the LAN page with the cursor
/// on JOIN GAME, by the circle and by the right button.
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn the_lan_host_list_pops_back_to_join_game() {
    let Some(image) = super::pulse() else {
        return;
    };
    let to_the_list = "select lan_join; press cross; until screen=join; ticks 30";
    let run = without_mods(
        &image,
        "screens-lan",
        &format!(
            "boot; until stage=menu within 3000; select multiplayer; press cross; \
             until page=multiplayer; select multiplayer_lan; press cross; until page=lan; \
             {to_the_list}; press circle; until screen=page; expect focus=lan_join; ticks 30; \
             {to_the_list}; click right; until screen=page; ticks 30"
        ),
    );
    let (opened, returned) = transitions(&run, "join");
    assert_eq!(opened.len(), 2, "{opened:?}");
    assert!(
        opened.iter().all(|(kind, _)| kind == "page"),
        "the host list opens off the LAN page: {opened:?}"
    );
    let pages: Vec<At> = (run.states.windows(2))
        .filter(|pair| {
            text(&pair[0], &["screen", "kind"]) == Some("join")
                && text(&pair[1], &["screen", "kind"]) != Some("join")
        })
        .map(|pair| at(&pair[1]))
        .collect();
    assert_eq!(returned.len(), 2, "{returned:?}");
    assert_eq!(
        pages,
        vec![("lan".to_string(), "lan_join".to_string()); 2],
        "BACK off the host list came back somewhere else"
    );
}

/// Pure's title rule runs close under GAME ROOM and JOIN GAME, so their status line and rows sit
/// below it. The tap is inside TYPE AN ADDRESS only when they do: higher up, the same place is BACK.
#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn pures_join_list_clears_the_title_rule() {
    let Some(image) = oag_testdata::image("pure-psp-eu.chd") else {
        return;
    };
    let run = without_mods(
        &image,
        "screens-pure-lan",
        "boot; until stage=menu within 3000; select multiplayer; press cross; \
         until page=multiplayer; select multiplayer_lan; press cross; until page=lan; \
         select lan_join; press cross; until screen=join; ticks 30; draw; touch tap 200 222; \
         until screen.id=lanaddress within 300",
    );
    assert!(
        run.states
            .iter()
            .any(|state| state["screen"]["id"] == "lanaddress"),
        "the tap opened no address keyboard"
    );
}

/// HD's `Campaign Selection`, ahead of `Grid Selection`: BACK on it pops it to the main menu
/// with the cursor on the campaign row, by the circle and by the right button. BACK on `Grid
/// Selection` steps back to it, not out of the campaign.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn hds_campaign_selection_pops_back_to_the_campaign_row() {
    let Some(image) = super::hd() else {
        return;
    };
    let run = without_mods(
        &image,
        "screens-hd-campaign",
        "boot; until stage=menu within 3000; select campaign; press cross; \
         until screen=campaign; ticks 30; expect screen.id=selection; \
         press cross; until screen.id=grid; ticks 20; press circle; \
         until screen.id=selection; ticks 20; press circle; until screen=page; ticks 30; \
         press cross; until screen=campaign; ticks 30; expect screen.id=selection; \
         click right; until screen=page; ticks 30",
    );
    assert_in_and_out(&run, "campaign");
}

/// Pulse PS2's shared Ship Select (`Team SelectionSplit`) leaves for Track Select on the
/// confirmed track by the first seat's BACK and by the right button, wherever on the page the
/// right button lands; the second seat's BACK does nothing (`split_ship`). Track Select's BACK
/// then lands on the RACE page, so no Ship Select is left underneath.
#[test]
#[ignore = "needs data/images/pulse-ps2-eu.chd"]
fn the_shared_ship_select_pops_back_to_track_select_by_the_first_seat_alone() {
    let Some(image) = oag_testdata::image("pulse-ps2-eu.chd") else {
        return;
    };
    let none = oag_testdata::scratch::dir("drive-screens-shared-ship-mods");
    let mods = none.to_string_lossy().into_owned();
    let run = super::drive_args(
        &image,
        "screens-shared-ship",
        &format!(
            "{TO_THE_SEATS}; press start; until page=race; ticks 30; select launch_race; \
             press cross; until screen=picker; ticks 30; press down; ticks 20; \
             expect focus=32_Track; press cross; until screen.id=ship-select; ticks 30; \
             press cross@1; ticks 10; press triangle@1; ticks 30; expect screen.id=ship-select; \
             press triangle; until screen.id=track-select; expect focus=32_Track; ticks 10; \
             press cross; until screen.id=ship-select; ticks 30; click right; \
             until screen.id=track-select; expect focus=32_Track; ticks 10; press triangle; \
             until screen=page; expect page=race; ticks 10"
        ),
        None,
        &[("OAG_MODS", &mods)],
        &["--players", "2", "--preseat"],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    // The run's three Backs that act: the first seat's `triangle` leaving, the right click and
    // Track Select's `triangle`. The second seat's does nothing and asks for no sound.
    let log = std::fs::read_to_string(run.profile.join("state/oag/logs/oag-game.log"))
        .expect("the run wrote its log");
    assert_eq!(log.matches("menu sound: MenuDecline").count(), 3, "{log}");
}

/// The shared Ship Select as the PS2 original has it (`docs/ui/selection-screens.md`, "What a
/// seat opens on"): its footer is `Back` alone, both halves open on the first row whatever single
/// player stored, what each half was left on is kept across leaving the page, and the two picks
/// reach the race without becoming the single-player team.
fn the_shared_ship_select_keeps_its_own_rows(image: &str, back: &str) {
    let Some(image) = oag_testdata::image(image) else {
        return;
    };
    let none = oag_testdata::scratch::dir("drive-screens-shared-rows-mods");
    let mods = none.to_string_lossy().into_owned();
    // A single-player pick already stored: the first half opens on it, the second on the first row.
    let profile = oag_testdata::scratch::dir("drive-screens-shared-rows");
    std::fs::create_dir_all(profile.join("config/oag")).expect("the profile");
    std::fs::write(
        profile.join("config/oag/settings.toml"),
        "[race]\nteam = \"Feisar\"\nteam_chosen = true\n",
    )
    .expect("the stored team");
    // `stored_team` is the setting itself: a moved half leaves it, both confirms store the first's.
    let run = super::drive_in(
        profile,
        "state.jsonl",
        &image,
        &format!(
            "{TO_THE_SEATS}; press start; until page=race; ticks 30; \
             select launch_race; press cross; until screen=picker; ticks 30; draw; \
             expect hints=cross; press cross; until screen.id=ship-select; \
             until screen.preview=Feisar screen.partner_preview=Assegai within 100000; \
             ticks 30; draw; expect hints={back}; expect hints!=cross; \
             press up; ticks 10; press down@1; ticks 10; press down@1; \
             until screen.preview=Qirex screen.partner_preview=Feisar within 100000; \
             expect stored_team=Feisar; press {back}; until screen.id=track-select; ticks 10; press cross; \
             until screen.id=ship-select; \
             until screen.preview=Qirex screen.partner_preview=Feisar within 100000; ticks 30; \
             press cross; ticks 10; press cross@1; until race.team=Qirex within 4000; \
             expect race.seat_teams=Feisar; expect stored_team=Qirex"
        ),
        None,
        &[("OAG_MODS", &mods)],
        &["--players", "2", "--preseat"],
        &["--no-audio", "--no-effects", "--no-intro"],
        false,
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
}

#[test]
#[ignore = "needs data/images/pulse-ps2-eu.chd"]
fn the_ps2s_shared_ship_select_keeps_its_own_rows_and_shows_back_alone() {
    the_shared_ship_select_keeps_its_own_rows("pulse-ps2-eu.chd", "triangle");
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn the_psps_borrowed_shared_ship_select_keeps_its_own_rows_and_shows_back_alone() {
    // The PSP's footer draws circle for back.
    the_shared_ship_select_keeps_its_own_rows("pulse-psp-eu.chd", "circle");
}

/// Pixels of `shot` inside `(left, top, right, bottom)`, as fractions of the frame, that
/// `wanted` takes.
fn count(
    shot: &(Vec<u8>, usize, usize, usize),
    at: [f32; 4],
    wanted: fn([u8; 3]) -> bool,
) -> usize {
    let (pixels, width, height, channels) = shot;
    let x = |share: f32| (share * *width as f32) as usize;
    let y = |share: f32| (share * *height as f32) as usize;
    (y(at[1])..y(at[3]))
        .flat_map(|row| (x(at[0])..x(at[2])).map(move |column| (row * width + column) * channels))
        .filter(|&at| wanted([pixels[at], pixels[at + 1], pixels[at + 2]]))
        .count()
}

fn read_shot(path: &std::path::Path) -> (Vec<u8>, usize, usize, usize) {
    let file = std::fs::File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut reader = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .expect("a PNG");
    let mut pixels = vec![0; reader.output_buffer_size().expect("a buffer size")];
    let info = reader.next_frame(&mut pixels).expect("a frame");
    (
        pixels,
        info.width as usize,
        info.height as usize,
        info.color_type.samples(),
    )
}

/// The craft columns of the two halves, and the band between them that holds the first half's
/// counter.
const UPPER: [f32; 4] = [0.08, 0.14, 0.45, 0.43];
const LOWER: [f32; 4] = [0.08, 0.55, 0.45, 0.82];
const COUNTER_BAND: [f32; 4] = [0.08, 0.43, 0.45, 0.52];

/// Assegai's blue, Qirex's purple and AG Systems' red. All three refuse the teal of the animated
/// backdrop, which drifts behind the craft at a phase a run does not fix.
fn blue([r, g, b]: [u8; 3]) -> bool {
    b > 120 && i16::from(b) > i16::from(r) + 50 && i16::from(b) > i16::from(g) + 25
}
fn purple([r, g, b]: [u8; 3]) -> bool {
    r > 60 && b > 60 && i16::from(r) > i16::from(g) + 30 && i16::from(b) > i16::from(g) + 30
}
fn red([r, g, b]: [u8; 3]) -> bool {
    r > 150 && g < 80 && b < 80
}
fn any_hull(pixel: [u8; 3]) -> bool {
    blue(pixel) || purple(pixel) || red(pixel)
}

/// A hull's colour fills a half with thousands of pixels at 1440x816, and stray decals with tens.
/// The craft turns on the screen's turntable (`preview::orbit_for`, 12 s a turn), so a hull's
/// count follows the shot's phase: 1360 to 7700 over a turn at its smallest and largest, the
/// lower half's Assegai-sized craft near 1400 edge-on. `HULL` sits under the smallest, well over
/// the 0 a missing or wrong-team hull leaves.
const HULL: usize = 900;
const STRAY: usize = 300;

/// The shared Ship Select draws each seat's own team's hull in its own half, clear of the first
/// half's counter, and a step changes that seat's hull alone. Both halves open on Assegai; the
/// second seat steps once to Qirex, twice more to AG Systems, then the first once to Qirex.
fn each_half_draws_its_own_hull(image: &str) {
    let Some(image) = oag_testdata::image(image) else {
        return;
    };
    let shots = oag_testdata::scratch::dir("drive-screens-shared-hulls");
    let [open, stepped, first] =
        ["open", "second", "first"].map(|name| shots.join(format!("{name}.png")));
    let none = oag_testdata::scratch::dir("drive-screens-shared-hulls-mods");
    let mods = none.to_string_lossy().into_owned();
    let run = super::drive_args(
        &image,
        "screens-shared-hulls",
        &format!(
            "{TO_THE_SEATS}; press start; until page=race; ticks 30; select launch_race; \
             press cross; until screen=picker; ticks 30; press cross; \
             until screen.id=ship-select; ticks 10; press down@1; \
             until screen.preview=Assegai screen.partner_preview=Qirex within 100000; \
             ticks 30; screenshot {}; press down@1; ticks 10; press down@1; \
             until screen.preview=Assegai screen.partner_preview=AG_Systems within 100000; \
             ticks 30; screenshot {}; press down; \
             until screen.preview=Qirex screen.partner_preview=AG_Systems within 100000; \
             ticks 30; screenshot {}",
            open.display(),
            stepped.display(),
            first.display(),
        ),
        None,
        &[("OAG_MODS", &mods)],
        &["--players", "2", "--preseat"],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());

    type Colour = fn([u8; 3]) -> bool;
    let frames: [(&std::path::Path, Colour, Colour); 3] = [
        (&open, blue, purple),
        (&stepped, blue, red),
        (&first, purple, red),
    ];
    for (path, upper, lower) in frames {
        let shot = read_shot(path);
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        let got = [count(&shot, UPPER, upper), count(&shot, LOWER, lower)];
        assert!(
            got.iter().all(|&n| n > HULL),
            "{name}: each half's hull, got {got:?}"
        );
        let over = count(&shot, COUNTER_BAND, any_hull);
        assert!(
            over < STRAY,
            "{name}: a hull over the counter, {over} pixels of it"
        );
    }
    let (open, stepped, first) = (read_shot(&open), read_shot(&stepped), read_shot(&first));
    assert!(
        count(&open, UPPER, purple) < STRAY,
        "the second seat's team in the first half"
    );
    assert!(
        count(&stepped, LOWER, purple) < STRAY,
        "the second half kept its old team"
    );
    assert!(
        count(&first, UPPER, blue) < STRAY,
        "the first half kept its old team"
    );
}

#[test]
#[ignore = "needs data/images/pulse-ps2-eu.chd"]
fn each_half_of_the_ps2s_shared_ship_select_draws_its_own_hull() {
    each_half_draws_its_own_hull("pulse-ps2-eu.chd");
}

/// The PSP authors neither the page nor the halves' poses; both are borrowed from the PS2's.
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn each_half_of_the_psps_borrowed_shared_ship_select_draws_its_own_hull() {
    each_half_draws_its_own_hull("pulse-psp-eu.chd");
}

/// Pulse's Ship Select: the right stick turns the craft (about Y with a push to the side, about
/// X with a push up), and it eases back to rest on the idle count. Without the title's law the
/// craft's turn never leaves `0.00,0.00`.
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn the_right_stick_turns_pulses_ship_select_craft_and_it_returns_to_rest() {
    let Some(image) = super::pulse() else {
        return;
    };
    let run = without_mods(
        &image,
        "screens-ship-turn",
        "boot; until stage=menu within 3000; select racebox; press cross; until page=race; \
         select launch_race; press cross; until screen.id=track-select; ticks 30; \
         press cross; until screen.id=ship-select; ticks 400; \
         expect screen.craft_turn=0.00,0.00; rstick 1 0 40; ticks 30; \
         rstick 0 1 40; ticks 30; ticks 400",
    );
    let turns: Vec<(f32, f32)> = run
        .states
        .iter()
        .filter_map(|s| text(s, &["screen", "craft_turn"]))
        .filter_map(|t| t.split_once(','))
        .filter_map(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)))
        .collect();
    let most =
        |axis: fn(&(f32, f32)) -> f32| turns.iter().map(|t| axis(t).abs()).fold(0.0, f32::max);
    assert!(
        most(|t| t.1) > 0.5,
        "a push to the side turned nothing: {turns:?}"
    );
    assert!(most(|t| t.0) > 0.5, "a push up turned nothing: {turns:?}");
    let last = turns.last().expect("the screen reported a turn");
    assert!(
        last.0.abs() <= 0.06 && last.1.abs() <= 0.06,
        "the craft did not return to rest: {last:?}"
    );
}

/// A craft the right stick has turned side-on stays inside its frame: the screen's left edge
/// beside it is as bare as it is at rest. Without the refit the long hull, turned across the
/// camera, runs off the edge.
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd and a GPU adapter"]
fn a_side_on_pulse_craft_does_not_run_off_the_screen() {
    let Some(image) = super::pulse() else {
        return;
    };
    let shots = oag_testdata::scratch::dir("ship-turn-frame");
    let shot = |name: &str| shots.join(format!("{name}.png"));
    let script = format!(
        "boot; until stage=menu within 3000; select racebox; press cross; until page=race; \
         select launch_race; press cross; until screen.id=track-select; ticks 30; \
         press cross; until screen.id=ship-select; ticks 400; screenshot {}; \
         rstick 1 0 40; ticks 30; screenshot {}",
        shot("rest").display(),
        shot("side").display(),
    );
    without_mods(&image, "screens-ship-frame", &script);
    let read = |name: &str| {
        oag_texture::replacer::decode_png(&std::fs::read(shot(name)).expect("a screenshot"))
            .expect("a PNG")
    };
    let (rest, side) = (read("rest"), read("side"));
    assert_eq!((rest.width, rest.height), (side.width, side.height));
    let (width, height) = (rest.width as usize, rest.height as usize);
    let mut moved = 0;
    for y in height / 5..height * 4 / 5 {
        for x in 0..width / 16 {
            let at = (y * width + x) * 4;
            if (0..3).any(|c| rest.rgba[at + c].abs_diff(side.rgba[at + c]) > 8) {
                moved += 1;
            }
        }
    }
    assert_eq!(moved, 0, "the turned craft ran off the screen's left edge");
}

/// A craft turned to show its underside is drawn clean and visible on Pulse's Ship Select: the
/// top faces do not show through, so its bright paint is gone from the frame, and the all but
/// black underside is lifted to a grey that reads against the black screen (`docs/rendering/batch-cull.md`, "Hulls"). Assegai's patches were its
/// two-sided drawing of single-sided batches; Qirex's thin wings also tie in the original's
/// 480-step depth, which a turned craft does not use.
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd and a GPU adapter"]
fn a_pulse_craft_turned_underside_shows_no_patches() {
    let Some(image) = super::pulse() else {
        return;
    };
    let shots = oag_testdata::scratch::dir("ship-underside");
    let shot = |name: &str| shots.join(format!("{name}.png"));
    // The preview's name is set once its model is read and its pipelines compiled, which on a
    // cold shader cache is far longer than any tick count.
    let settle = |team: &str| format!("until screen.preview={team} within 200000; ticks 300");
    let turn = "rstick 0 1 70; ticks 30";
    let script = format!(
        "boot; until stage=menu within 3000; select racebox; press cross; until page=race; \
         select launch_race; press cross; until screen.id=track-select; ticks 30; \
         press cross; until screen.id=ship-select; {}; screenshot {}; {turn}; screenshot {}; \
         press down; {}; {turn}; screenshot {}",
        settle("Assegai"),
        shot("rest").display(),
        shot("assegai").display(),
        settle("Qirex"),
        shot("qirex").display(),
    );
    without_mods(&image, "screens-ship-underside", &script);
    // Pixels brighter than `floor` in the craft's half of the screen.
    let lit = |name: &str, floor: u32| {
        let shot =
            oag_texture::replacer::decode_png(&std::fs::read(shot(name)).expect("a screenshot"))
                .expect("a PNG");
        let (width, height) = (shot.width as usize, shot.height as usize);
        let mut bright = 0;
        for y in height / 5..height * 7 / 8 {
            for x in width / 16..width * 7 / 16 {
                let at = (y * width + x) * 4;
                let luma: u32 = (0..3).map(|c| u32::from(shot.rgba[at + c])).sum();
                if luma > 3 * floor {
                    bright += 1;
                }
            }
        }
        (bright, width * height)
    };
    let (rest, area) = lit("rest", 90);
    assert!(rest > area / 60, "the craft at rest is not drawn: {rest}");
    for name in ["assegai", "qirex"] {
        let (seen, area) = lit(name, 24);
        assert!(
            seen > area / 40,
            "{name}: the underside is black on black: {seen} pixels seen"
        );
        let (paint, area) = lit(name, 90);
        assert!(
            paint < area / 150,
            "{name}: the underside shows paint of the top through it: {paint} bright pixels"
        );
    }
}

/// Pulse's Ship Select craft keeps its cockpit glass over the sway and its livery from behind.
/// The glass ties the cockpit in the original's 480 depth steps and dropped out triangle by
/// triangle; the back is all but black in the file, and a flat grey hid the paint
/// (`docs/ui/selection-screens.md`, "The glass keeps its ties" and "The player's turn of the
/// craft on Pulse").
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd and a GPU adapter"]
fn a_pulse_craft_keeps_its_glass_at_rest_and_its_livery_from_behind() {
    let Some(image) = super::pulse() else {
        return;
    };
    let shots = oag_testdata::scratch::dir("ship-glass");
    let shot = |name: &str| shots.join(format!("{name}.png"));
    let rests = ["rest0", "rest1", "rest2", "rest3"];
    let sway: String = rests
        .iter()
        .map(|name| format!("ticks 6; screenshot {}; ", shot(name).display()))
        .collect();
    let script = format!(
        "boot; until stage=menu within 3000; select racebox; press cross; until page=race; \
         select launch_race; press cross; until screen.id=track-select; ticks 30; \
         press cross; until screen.id=ship-select; \
         until screen.preview=Assegai within 200000; ticks 300; \
         {sway}rstick 1 0 135; ticks 3; screenshot {}",
        shot("behind").display(),
    );
    without_mods(&image, "screens-ship-glass", &script);
    // The share of a box, given in fractions of the screen, that `is` holds for.
    let share = |name: &str, [left, top, right, bottom]: [f32; 4], is: fn([i32; 3]) -> bool| {
        let shot =
            oag_texture::replacer::decode_png(&std::fs::read(shot(name)).expect("a screenshot"))
                .expect("a PNG");
        let (width, height) = (shot.width as f32, shot.height as f32);
        let (mut seen, mut all) = (0_u32, 0_u32);
        for y in (top * height) as usize..(bottom * height) as usize {
            for x in (left * width) as usize..(right * width) as usize {
                let at = (y * shot.width as usize + x) * 4;
                seen += u32::from(is([0, 1, 2].map(|c| i32::from(shot.rgba[at + c]))));
                all += 1;
            }
        }
        seen as f32 / all as f32
    };
    let glass = rests.map(|name| {
        share(name, [0.17, 0.25, 0.275, 0.39], |[r, g, b]| {
            g > r + 12 && (g - b).abs() < 26 && g > 35
        })
    });
    // Blue paint as a part of what is drawn of the craft: its size on screen follows the sway.
    let behind = [0.03, 0.2, 0.5, 0.8];
    let craft = share("behind", behind, |[r, g, b]| r > 14 && r + g + b > 90);
    let paint = share("behind", behind, |[r, g, b]| {
        r > 14 && r + g + b > 90 && b > r + 20 && b > 35
    }) / craft;
    eprintln!("glass {glass:?}, paint from behind {paint}");
    assert!(
        glass.iter().all(|&share| share > 0.13),
        "the cockpit glass drops out: {glass:?}"
    );
    assert!(paint > 0.28, "no livery from behind: {paint}");
}

/// 2048's `VIEW CONFIG` opens our bindings page over the parked front end, and Back from it
/// returns to `OptionsControls`, from where the options tick and Back still lead where they did.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_2048_view_config_page_returns_to_the_controls_panel() {
    let Some(source) = oag_testdata::exact("data/extracted/vita/PCSF00007") else {
        return;
    };
    let run = super::drive_run(
        &source,
        "vita-view-config",
        "until frontend=\"Boot Intro Movie\" within 600; press start; \
         until frontend=TitleScreen within 600; press start; \
         until frontend=GameModeChoice within 600; ticks 60; press triangle; ticks 60; press right right right; ticks 10; press cross; ticks 60; \
         press circle; ticks 30; press right; press right; press cross; ticks 60; \
         expect frontend=OptionsControls; press cross; until stage=menu; ticks 60; \
         expect page=controls; press circle; ticks 120; expect frontend=OptionsControls; \
         press circle; ticks 30; press circle; ticks 120; press circle; ticks 60; \
         expect frontend=GameModeChoice",
        None,
        &[],
        &[],
        false,
    );
    assert!(run.output.status.success(), "{}", run.stderr());
}

/// Under `controls.menu_back=triangle` the two face buttons trade jobs on 2048's screens, and the
/// hint drawn with the triangle's glyph is the one that goes back.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_2048_hints_follow_menu_back_triangle() {
    let Some(source) = oag_testdata::exact("data/extracted/vita/PCSF00007") else {
        return;
    };
    let run = super::drive_run(
        &source,
        "vita-menu-back",
        "config controls.menu_back=triangle; until frontend=\"Boot Intro Movie\" within 600; \
         press start; until frontend=TitleScreen within 600; press start; \
         until frontend=GameModeChoice within 600; ticks 60; press cross; \
         ticks 200; press circle; ticks 120; expect frontend=Home; press triangle; ticks 120; \
         expect frontend=newFEshell; draw; click hint triangle; ticks 120; \
         expect frontend=GameModeChoice",
        None,
        &[],
        &[],
        false,
    );
    assert!(run.output.status.success(), "{}", run.stderr());
}
