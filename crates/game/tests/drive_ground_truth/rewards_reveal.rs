//! `EndRace Rewards` shows its loyalty row the way the original does: nothing
//! for 1.5 s after a medal, then each reason, then the points and the total.
//! Leaving while it is still revealing keeps the whole award, once.

const MOD: &str = r#"
toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/mod.tosd", version = "1.0.0" }

[mod]
id = "test.quick"
name = "Quick"
version = "1.0.0"
authors = ["test"]
license = "MIT"
description = "A one-lap time trial, for reaching a race's end screens."
titles = ["wipeout-pulse"]
"#;

const CAMPAIGN: &str = r#"
toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/campaign.tosd", version = "1.0.0" }

[campaign]
id = "quick"
name = "QUICK"

[[grid]]
id = "only"
name = "Only"

[[grid.event]]
slot = [2, 1]
id = "one"
name = "One"
mode = "time_trial"
track = "03_Track"
laps = 1
class = "venom"
unlock = { open = true }
medals = { gold = 1000, silver = 2000, bronze = 3000 }
"#;

#[test]
#[ignore = "needs a disc image"]
fn leaving_the_loyalty_reveal_early_still_pays_the_whole_award_once() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-eu.chd") else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("drive-rewards-reveal");
    let mods = scratch.join("mods/quick");
    std::fs::create_dir_all(mods.join("campaigns")).expect("a mod directory");
    std::fs::write(mods.join("oag-mod.toml"), MOD).expect("oag-mod.toml");
    std::fs::write(mods.join("campaigns/quick.toml"), CAMPAIGN).expect("quick.toml");
    let script = "boot; select campaign; press cross; until page=campaigns; \
        select campaign-custom:test.quick/quick; press cross; until screen=campaign; ticks 60; \
        press cross; until screen.id=ship-select; press cross; until stage=race within 4000; \
        ticks 2300; until endrace=photo within 20000; ticks 100; press cross; ticks 100; \
        press cross; until loyalty_reveal=waiting within 30; ticks 60; \
        expect loyalty_reveal=waiting; until loyalty_reveal=MSC_LOY_LAP30 within 60; \
        press cross; ticks 100";
    let mods = scratch.join("mods");
    let run = super::drive_in(
        scratch,
        "state.jsonl",
        &image,
        script,
        None,
        &[("OAG_MODS", mods.to_str().expect("a path"))],
        &["--autopilot"],
        &["--no-audio", "--no-effects", "--no-intro"],
        false,
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let last = run.states.last().expect("a state");
    assert!(
        last["endrace_option"].is_string(),
        "the confirm left the reveal for the menu: {last}"
    );
    let records = std::fs::read_to_string(run.profile.join("config/oag/records.toml"))
        .expect("the records were saved");
    let paid: Vec<&str> = records
        .split("[[loyalty]]")
        .skip(1)
        .filter_map(|row| row.lines().find(|line| line.starts_with("total = ")))
        .collect();
    assert_eq!(paid, ["total = 30"], "{records}");
}
