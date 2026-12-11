//! The window's own HUD draw counts a start down where no gantry does
//! (`docs/rendering/start-gantry.md`, "A start with no gantry"). The capture path has its own
//! test, `start_countdown_ground_truth`.

use super::*;

/// RACEBOX or SINGLE PLAYER into a race, then one frame at each of `reads`, expecting the count
/// it drew.
fn race(image: &str, tag: &str, to_race: &str, reads: &[(u32, &str)]) {
    let Some(image) = oag_testdata::image(image) else {
        return;
    };
    let shot = oag_testdata::scratch::dir(&format!("drive-{tag}-shot"));
    let mut script = format!("{to_race} until stage=race within 4000; ");
    let mut at = 0;
    for (tick, count) in reads {
        let png = shot.path().join(format!("{tick}.png"));
        script.push_str(&format!(
            "ticks {}; screenshot {}; expect count={count}; ",
            tick - at,
            png.display()
        ));
        at = *tick;
    }
    let none = oag_testdata::scratch::dir(&format!("drive-{tag}-mods"));
    let mods = none.to_string_lossy().into_owned();
    let run = drive_with(&image, tag, &script, None, &[("OAG_MODS", &mods)]);
    assert!(run.output.status.success(), "{}", run.why_not_success());
}

#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn a_pure_race_from_the_menus_counts_down_in_text() {
    race(
        "pure-psp-eu.chd",
        "count-pure",
        "boot; until stage=menu within 3000; select campaign; press cross; \
         until screen=pure-chain; ticks 20; press cross; ticks 20; press cross; ticks 20; \
         press cross; ticks 20; press cross; ticks 20; press cross; ticks 20; press cross;",
        &[
            (115, "3"),
            (175, "2"),
            (235, "1"),
            (310, "GO"),
            (420, "none"),
        ],
    );
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_pulse_race_on_a_gantry_circuit_draws_no_hud_count() {
    race(
        "pulse-psp-eu.chd",
        "count-gantry",
        "boot; select racebox; press cross; until page=race; set race.mode=time_trial; \
         select launch_race; press cross; until screen=picker; press cross; \
         until screen.id=ship-select; press cross;",
        &[(150, "none")],
    );
}

#[test]
#[ignore = "needs the Pulse and Pure images in data/images/"]
fn a_mod_campaign_on_a_pure_circuit_counts_down_in_pulses_art() {
    let Some(image) = pulse() else {
        return;
    };
    if oag_testdata::image("pure-psp-eu.chd").is_none() {
        return;
    }
    let fixture = oag_testdata::scratch::dir("drive-count-campaign-fixture");
    let mods = cross_disc_campaign::mods(&fixture);
    let shot = fixture.join("start.png");
    let script = format!(
        "boot; select campaign; press cross; until page=campaigns; \
         select campaign-custom:test.cross/psp; press cross; until screen=campaign; ticks 60; \
         press cross; until screen.id=ship-select within 600; ticks 60; press cross; \
         until stage=race within 6000; ticks 150; screenshot {}; expect count=art",
        shot.display()
    );
    let mods = mods.to_string_lossy().into_owned();
    let run = drive_with(
        &image,
        "count-campaign",
        &script,
        None,
        &[("OAG_MODS", &mods)],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
}
