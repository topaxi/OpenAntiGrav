//! 2048's pause screen draws the launched event's card where it authors
//! `<Callout CurGameMode="true">`, on the page the countdown left it
//! (`docs/ghidra/functions/vita-2048-eu-v104/campaign-event-card.md`, "The card on the pause
//! screen"). The checks read the screenshot: the card's page dots (orange for the page on
//! screen, blue for the others) and its body widgets stand nowhere on a pause screen without
//! the card.

use super::photo_mode_ground_truth::drive_binary;

const ORANGE: [u8; 3] = [222, 88, 11];
const BLUE: [u8; 3] = [26, 41, 93];

fn y2048() -> Option<std::path::PathBuf> {
    oag_testdata::exact("data/extracted/vita/PCSF00007")
}

/// A screenshot's pixel at a point of the 960 by 544 grid, in the drive's 1440 by 816 window.
fn at(shot: &std::path::Path, x: f64, y: f64) -> [u8; 3] {
    let png = oag_texture::replacer::decode_png(&std::fs::read(shot).expect("the screenshot"))
        .expect("a PNG");
    let (x, y) = ((x * 1.5) as usize, (y * 1.5) as usize);
    let at = (y * png.width as usize + x) * 4;
    [png.rgba[at], png.rgba[at + 1], png.rgba[at + 2]]
}

fn near(got: [u8; 3], want: [u8; 3]) -> bool {
    got.iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 12)
}

/// The dots of a card of `count` pages with page `lit` on screen: centred on x 678, 18 apart,
/// at y 408.
fn assert_dots(shot: &std::path::Path, count: u32, lit: u32) {
    for dot in 0..count {
        let x = 678.0 - f64::from(count - 1) * 9.0 + f64::from(dot) * 18.0;
        let want = if dot == lit { ORANGE } else { BLUE };
        let got = at(shot, x, 408.0);
        assert!(
            near(got, want),
            "{}: dot {dot} of {count} reads {got:?}, not {want:?}",
            shot.display()
        );
    }
}

/// The HD campaign's first cell, Vineta K: the target page with the badge's box, then the
/// leaderboard by a shoulder button and the rules by a tap on the card's right half, three
/// pages in all.
#[test]
#[ignore = "needs the extracted 2048 package in data/extracted/vita/PCSF00007 and a GPU adapter"]
fn an_hd_cell_s_pause_screen_draws_its_card_and_turns_its_pages() {
    let Some(source) = y2048() else {
        return;
    };
    let shots = oag_testdata::scratch::dir("pause-card-hd");
    let run = drive_binary(
        env!("CARGO_BIN_EXE_oag-game"),
        &source,
        "pause-card-hd",
        "until frontend=\"Boot Intro Movie\" within 600; press start; \
         until frontend=TitleScreen within 600; press cross; \
         until frontend=GameModeChoice within 600; ticks 30; touch tap 715 243; \
         until frontend=newFEshell within 600; press cross; until event_card=0 within 600; press cross; until stage=race within 3000; \
         ticks 100; press start; until stage=menu; expect page=pause; ticks 90; draw; \
         screenshot SHOTS/target.png; press r; ticks 5; draw; screenshot SHOTS/board.png; \
         touch tap 1300 420; ticks 5; draw; screenshot SHOTS/rules.png; \
         expect page=pause",
        &shots,
        &[],
    );
    assert!(run.status.success(), "{}", run.stderr);
    let (target, board, rules) = (
        shots.join("target.png"),
        shots.join("board.png"),
        shots.join("rules.png"),
    );
    assert_dots(&target, 3, 0);
    // No square behind the circuit's emblem: the header reads the same either side of the
    // picture's left edge (grid x 428), as the Vita frame does.
    let (outside, inside) = (at(&target, 424.0, 106.0), at(&target, 432.0, 106.0));
    assert!(
        outside.iter().zip(inside).all(|(a, b)| a.abs_diff(b) <= 3),
        "the header steps from {outside:?} to {inside:?} at the emblem"
    );
    assert!(
        near(at(&target, 515.0, 245.0), BLUE),
        "the target page's badge box"
    );
    assert_dots(&board, 3, 1);
    assert!(
        near(at(&board, 475.0, 190.0), ORANGE),
        "the leaderboard's Personal tab"
    );
    assert_dots(&rules, 3, 2);
}

/// A fresh profile launches an HD cell on `Easy`; a tap on the card's difficulty box turns it
/// to `Medium` before the launch, and the profile keeps it (`campaign-event-card.md`,
/// "The rung").
#[test]
#[ignore = "needs the extracted 2048 package in data/extracted/vita/PCSF00007 and a GPU adapter"]
fn an_hd_cell_races_the_difficulty_its_card_shows() {
    let Some(source) = y2048() else {
        return;
    };
    let open = "until frontend=\"Boot Intro Movie\" within 600; press start; \
         until frontend=TitleScreen within 600; press cross; \
                until frontend=GameModeChoice within 600; ticks 30; touch tap 715 243; \
                until frontend=newFEshell within 600; press cross; until event_card=0 within 600";
    for (tag, turns, want) in [
        ("rung-default", "", "Easy"),
        ("rung-turned", "touch tap 856 438; ticks 5; ", "Medium"),
        (
            "rung-pad",
            "press triangle; ticks 5; press triangle; ticks 5; ",
            "Hard",
        ),
    ] {
        let shots = oag_testdata::scratch::dir(tag);
        let run = drive_binary(
            env!("CARGO_BIN_EXE_oag-game"),
            &source,
            tag,
            &format!(
                "{open}; {turns}press cross; until stage=race within 3000; \
                 expect race_difficulty={want}"
            ),
            &shots,
            &[],
        );
        assert!(run.status.success(), "{tag}: {}", run.stderr);
    }
}

/// The GAME MODE page's lattice backdrop reaches the window's edges without a line of the
/// sheet's gutter: its outermost row and column are the white of the one inside.
#[test]
#[ignore = "needs the extracted 2048 package in data/extracted/vita/PCSF00007 and a GPU adapter"]
fn the_lattice_backdrop_has_no_line_along_its_edges() {
    let Some(source) = y2048() else {
        return;
    };
    let shots = oag_testdata::scratch::dir("lattice-edges");
    let run = drive_binary(
        env!("CARGO_BIN_EXE_oag-game"),
        &source,
        "lattice-edges",
        "until frontend=\"Boot Intro Movie\" within 600; press start; \
         until frontend=TitleScreen within 600; press cross; \
         until frontend=GameModeChoice within 600; press cross; \
         until frontend=newFEshell within 600; ticks 200; draw; screenshot SHOTS/modes.png",
        &shots,
        &[],
    );
    assert!(run.status.success(), "{}", run.stderr);
    let shot = shots.join("modes.png");
    // In the drive's window: `at` takes grid coordinates, a window pixel is 1/1.5 of one.
    let pixel = |x: u32, y: u32| at(&shot, f64::from(x) / 1.5 + 0.1, f64::from(y) / 1.5 + 0.1);
    for (edge, inside) in [
        ((100, 0), (100, 1)),
        ((700, 0), (700, 1)),
        ((0, 400), (1, 400)),
    ] {
        let (a, b) = (pixel(edge.0, edge.1), pixel(inside.0, inside.1));
        assert!(
            a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 8),
            "{edge:?} reads {a:?} against {b:?} inside it"
        );
    }
}

/// A 2048 campaign event's card: the objective page first, and the race load's mode page kept
/// as a fourth.
#[test]
#[ignore = "needs the extracted 2048 package in data/extracted/vita/PCSF00007 and a GPU adapter"]
fn a_campaign_event_s_pause_screen_draws_its_card_with_the_mode_page() {
    let Some(source) = y2048() else {
        return;
    };
    let shots = oag_testdata::scratch::dir("pause-card-event");
    let run = drive_binary(
        env!("CARGO_BIN_EXE_oag-game"),
        &source,
        "pause-card-event",
        "boot; ticks 100; press start; until stage=menu; expect page=pause; ticks 90; draw; \
         screenshot SHOTS/first.png; press l; ticks 5; draw; screenshot SHOTS/last.png",
        &shots,
        &[],
    );
    assert!(run.status.success(), "{}", run.stderr);
    assert_dots(&shots.join("first.png"), 4, 0);
    assert_dots(&shots.join("last.png"), 4, 3);
}
