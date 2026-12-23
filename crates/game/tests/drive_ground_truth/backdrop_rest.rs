//! The menus' looping movie rests while a race is parked under the menus, and goes on from
//! where it was when the menus own the screen again.

use super::drive_with;

/// The playhead or frame number at the end of every line holding `what`, with its line number.
fn numbers(log: &str, what: &str) -> Vec<(usize, u64)> {
    log.lines()
        .enumerate()
        .filter_map(|(at, line)| {
            let (_, rest) = line.split_once(what)?;
            Some((at, rest.trim().parse().ok()?))
        })
        .collect()
}

#[test]
#[ignore = "needs a disc image under data/images"]
fn the_menu_movie_rests_over_a_parked_race_and_goes_on_from_there() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let dir = oag_testdata::scratch::dir("drive-backdrop-rest");
    let mods = dir.join("no-mods");
    // A headless drive draws only for a screenshot, so each one is a frame the menus would
    // take from the movie.
    let shot = |name: &str| format!("screenshot {}", dir.join(name).display());
    let script = format!(
        "boot; ticks 60; {before}; select racebox; press cross; until page=race; \
         select launch_race; press cross; until screen=picker; press cross; \
         until screen.id=ship-select; press cross; until stage=race within 6000; ticks 200; \
         escape; until stage=menu; expect page=pause; ticks 180; {paused}; \
         select pause_quit; press cross; until stage=menu; expect page=main; {after}; \
         ticks 30; {later}",
        before = shot("before.png"),
        paused = shot("paused.png"),
        after = shot("after.png"),
        later = shot("later.png"),
    );
    let run = drive_with(
        &image,
        "backdrop-rest",
        &script,
        None,
        &[
            ("OAG_MODS", mods.to_str().expect("a path")),
            ("RUST_LOG", "info,oag_game::app=trace"),
        ],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let log = run.stderr();
    let line = |what: &str| {
        log.lines()
            .position(|l| l.contains(what))
            .unwrap_or_else(|| panic!("no {what:?} line in\n{log}"))
    };
    let (paused, quit) = (
        line("leaving the race"),
        line("leaving the race for the menus"),
    );

    let takes = numbers(&log, "menu backdrop: took frame ");
    assert!(
        takes.iter().all(|&(at, _)| at < paused || at > quit),
        "a frame was taken over the parked race: {takes:?}"
    );
    let before = takes
        .iter()
        .filter(|&&(at, _)| at < paused)
        .map(|t| t.1)
        .max();
    let after = takes.iter().find(|&&(at, _)| at > quit).map(|t| t.1);
    assert!(
        after > before,
        "the movie started over: {before:?} then {after:?}"
    );

    let kept = numbers(&log, "menu backdrop: kept at position ");
    let went_on = numbers(&log, "menu backdrop: going on from position ");
    let launched = kept.first().expect("the launch keeps the playhead").1;
    assert!(launched > 0, "the movie had played: {kept:?}");
    assert_eq!(
        went_on.iter().map(|g| g.1).collect::<Vec<_>>(),
        vec![launched, launched],
        "into the pause menu and out to the main menu from the same frame: {kept:?} {went_on:?}"
    );
}
