//! A confirmed Ship Select is on disk when the game quits, with no other setting changed.

use super::screens::TO_THE_SEATS;

const WALK: &str = "boot; select racebox; press cross; until page=race; select launch_race; \
    press cross; until screen=picker within 600; press cross; until screen.id=ship-select; ";

#[test]
#[ignore = "needs a disc image"]
fn a_confirmed_ship_survives_a_quit() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-eu.chd") else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("drive-ship-pick-saved");
    let first = format!(
        "{WALK} select Qirex; until screen.preview=Qirex within 3600; press right; ticks 30; \
         press cross; until stage=race within 6000"
    );
    let run = super::drive_in(
        scratch,
        "state.jsonl",
        &image,
        &first,
        None,
        &[],
        &[],
        &["--no-audio", "--no-effects", "--no-intro"],
        false,
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let stored = std::fs::read_to_string(run.profile.join("config/oag/settings.toml"))
        .expect("the confirm wrote no settings file");
    assert!(stored.contains("team = \"Qirex\""), "{stored}");
    assert!(stored.contains("skin = \"Alternative\""), "{stored}");

    let again = format!(
        "{WALK} until screen.preview=Qirex within 3600; press cross; until stage=race within 6000"
    );
    let second = super::drive_again(run, &image, &again, &[]);
    assert!(
        second.output.status.success(),
        "{}",
        second.why_not_success()
    );
}

/// The shared split page: the first half's pick is stored and offered again, the second half's
/// stores nothing. Fails if the confirm writes no file, or the next start opens on the first row.
fn a_shared_pages_first_pick_survives_a_quit(image: &str, tag: &str) {
    let Some(image) = oag_testdata::image(image) else {
        return;
    };
    let none = oag_testdata::scratch::dir(&format!("{tag}-mods"));
    let mods = none.to_string_lossy().into_owned();
    let env = [("OAG_MODS", mods.as_str())];
    let args = ["--players", "2", "--preseat"];
    let flags = ["--no-audio", "--no-effects", "--no-intro"];
    let page = format!(
        "{TO_THE_SEATS}; press start; until page=race; ticks 30; select launch_race; \
         press cross; until screen=picker; ticks 30; press cross; until screen.id=ship-select"
    );
    let launch = "press cross; ticks 10; press cross@1; until race.team=Qirex within 4000";
    let run = super::drive_in(
        oag_testdata::scratch::dir(tag),
        "state.jsonl",
        &image,
        &format!(
            "{page}; until screen.preview=Assegai screen.partner_preview=Assegai within 100000; \
             press down; ticks 10; press right; ticks 10; press down@1; ticks 10; press down@1; \
             until screen.preview=Qirex screen.partner_preview=Feisar within 100000; ticks 30; \
             {launch}"
        ),
        None,
        &env,
        &args,
        &flags,
        false,
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let settings = run.profile.join("config/oag/settings.toml");
    let assert_first_pick = |when: &str| {
        let stored = std::fs::read_to_string(&settings)
            .unwrap_or_else(|e| panic!("{when}: no settings file: {e}"));
        assert!(stored.contains("team = \"Qirex\""), "{when}: {stored}");
        assert!(
            stored.contains("skin = \"Alternative\""),
            "{when}: {stored}"
        );
        assert!(!stored.contains("Feisar"), "{when}: {stored}");
    };
    assert_first_pick("after the first run");

    // Confirmed without a move, so a livery the page did not open on would be stored over it.
    let second = super::drive_in(
        run.profile,
        "state-again.jsonl",
        &image,
        &format!(
            "{page}; until screen.preview=Qirex screen.partner_preview=Assegai within 100000; \
             ticks 30; {launch}; expect race.seat_teams=Assegai"
        ),
        None,
        &env,
        &args,
        &flags,
        false,
    );
    assert!(
        second.output.status.success(),
        "{}",
        second.why_not_success()
    );
    assert_first_pick("after the second run");
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn the_psps_shared_page_keeps_the_first_halfs_pick_over_a_quit() {
    a_shared_pages_first_pick_survives_a_quit("pulse-psp-eu.chd", "drive-split-pick-saved-psp");
}

#[test]
#[ignore = "needs data/images/pulse-ps2-eu.chd"]
fn the_ps2s_shared_page_keeps_the_first_halfs_pick_over_a_quit() {
    a_shared_pages_first_pick_survives_a_quit("pulse-ps2-eu.chd", "drive-split-pick-saved-ps2");
}
