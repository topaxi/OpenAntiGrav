//! 2048's OPTIONS drawn as tiles (`docs/ui/pause-menu.md`, "2048"), walked by pad. The tree's
//! current page is the tile the hub stands on, so a tile that shows the list, or no page, fails.

/// The taps are pixels of a drive's 1440 by 816 window, one and a half times the grid.
///
/// The nine tiles from the first, by the moves that reach each, and the page it shows.
/// LANGUAGE is a row of OPTIONS itself.
const TILES: [(&str, &str); 9] = [
    ("", "camera"),
    ("press right; ", "audio"),
    ("press right; ", "controls"),
    ("press down; ", "window"),
    ("press left; ", "resolution"),
    ("press left; ", "controls"),
    ("press down; ", "hud"),
    ("press right; ", "game"),
    ("press right; ", "options"),
];

fn walk() -> String {
    TILES
        .iter()
        .map(|(press, page)| format!("{press}ticks 5; expect page={page}; "))
        .collect()
}

fn run(tag: &str, script: &str) {
    let Some(source) = oag_testdata::exact("data/extracted/vita/PCSF00007") else {
        return;
    };
    // MUSIC stands only with a second source of songs, so the soundtrack survey is left on.
    let run = super::drive_run(&source, tag, script, None, &[], &[], true);
    assert!(run.output.status.success(), "{}", run.stderr());
}

/// In the pause every tile stands, a row's own page stays in the column and back returns to it,
/// and leaving the tiles is the pause page. AUDIO's dots turn its pages by pointer: MUSIC is
/// on the second.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn every_2048_options_tile_stands_in_the_pause() {
    run(
        "vita-hub-pause",
        &format!(
            "boot; ticks 100; press start; until stage=menu; expect page=pause; ticks 5; \
             select pause_options; press cross; ticks 30; {}\
             press left; press left; press up; press up; ticks 5; expect page=camera; \
             press right; ticks 5; touch tap 946 634; ticks 5; touch tap 1026 591; ticks 5; \
             expect page=music; press circle; ticks 5; expect page=audio; \
             mouse 916 634; click; ticks 5; touch tap 142 234; ticks 5; expect page=camera; \
             press right; press right; ticks 5; expect page=controls; press cross; press cross; \
             ticks 5; expect page=buttons; press circle; ticks 5; expect page=controls; \
             press circle; press circle; ticks 30; expect page=pause",
            walk()
        ),
    );
}

/// Home's OPTIONS tile opens the same page over the front end, GAME's second page holds the rows
/// that hang beside OPTIONS, and back is Home.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_2048_front_end_options_is_the_same_page_of_tiles() {
    run(
        "vita-hub-front",
        &format!(
            "until frontend=\"Boot Intro Movie\" within 600; press start; \
             until frontend=TitleScreen within 600; press start; \
             until frontend=GameModeChoice within 600; ticks 60; press triangle; ticks 60; \
             press right right right; ticks 10; press cross; until stage=menu; ticks 90; \
             press right; press right; press cross; press cross; ticks 5; expect page=buttons; \
             press circle; ticks 5; expect page=controls; press circle; press left; press left; {}\
             press left; ticks 5; expect page=game; press cross; press r; ticks 5; \
             expect page=main; press cross; ticks 30; expect page=records; press circle; \
             ticks 30; expect page=main; press circle; press circle; ticks 90; \
             expect frontend=Home",
            walk()
        ),
    );
}
