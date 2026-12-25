//! A confirmed Ship Select is on disk when the game quits, with no other setting changed.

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
