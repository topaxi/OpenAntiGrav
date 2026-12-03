//! Pulse's Racebox `RULES` row, through the real session: the pick reaches the race, and only on
//! Pulse.

use super::{drive, drive_in, hd, pulse, text};

/// Pulse's Racebox RULES row reaches the race: an Eliminator launched with FURY races HD's score
/// Eliminator to 200 points, and PULSE races kills to five. Fails on a build that drops the row's
/// pick on the way from the RACE page to the loader.
#[test]
#[ignore = "needs a Pulse disc image in data/images/"]
fn the_rules_row_sets_the_eliminator_rule_set_on_pulse() {
    let Some(image) = pulse() else {
        return;
    };
    // FURY's own TARGET row (HD's 200 to 600 by 20) reaches the race too: 400 picked, 400 raced.
    for (rules, pick, want_rules, want_target) in [
        ("fury", "set race.score_target=400; ", Some("fury"), 400),
        ("fury", "", Some("fury"), 200),
        ("native", "", None, 5),
    ] {
        let run = drive(
            &image,
            &format!("pulse-rules-{rules}-{want_target}"),
            &format!(
                "boot; select racebox; press cross; until page=race; \
                 set race.mode=eliminator; set race.eliminator_rules={rules}; {pick}\
                 select launch_race; press cross; \
                 until screen=picker; press cross; \
                 until screen.id=ship-select; press cross; \
                 until stage=race within 3000; ticks 5"
            ),
            None,
        );
        assert!(run.output.status.success(), "{}", run.why_not_success());
        let race = &run.last()["race"];
        assert_eq!(text(run.last(), &["race", "mode"]), Some("eliminator"));
        assert_eq!(text(race, &["rules"]), want_rules, "{rules}: {race}");
        assert_eq!(
            race["target"].as_u64(),
            Some(want_target),
            "{rules}: {race}"
        );
    }
}

/// A profile that picked FURY on Pulse and boots HD races HD's own Eliminator: the pick does not
/// travel with the launch, so a network room made from it names no rule set either.
#[test]
#[ignore = "needs an HD disc image in data/images/"]
fn a_fury_pick_left_in_the_profile_does_not_play_on_hd() {
    let Some(image) = hd() else {
        return;
    };
    let profile = oag_testdata::scratch::dir("drive-hd-stale-fury");
    let config = profile.join("config/oag");
    std::fs::create_dir_all(&config).expect("a profile");
    std::fs::write(
        config.join("settings.toml"),
        "[race]\neliminator_rules = \"fury\"\n",
    )
    .expect("a settings file");
    let run = drive_in(
        profile,
        "state.jsonl",
        &image,
        "boot; select racebox; press cross; until page=race; set race.mode=eliminator; \
         select launch_race; press cross; \
         until screen=picker; press cross; \
         until screen.id=ship-select; press cross; \
         until stage=race within 3000; ticks 5",
        None,
        &[],
        &[],
        &["--no-audio", "--no-effects", "--no-intro"],
        false,
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let race = &run.last()["race"];
    assert_eq!(text(run.last(), &["race", "mode"]), Some("eliminator"));
    assert_eq!(text(race, &["rules"]), None, "{race}");
}

/// A kill target the booted disc's `KILLS` row does not step through, left in the profile, does
/// not launch: the race ends on the list's first entry, as the row shows.
#[test]
#[ignore = "needs a Pulse disc image in data/images/"]
fn a_kill_target_the_row_does_not_offer_does_not_launch() {
    let Some(image) = pulse() else {
        return;
    };
    let profile = oag_testdata::scratch::dir("drive-stale-kills");
    let config = profile.join("config/oag");
    std::fs::create_dir_all(&config).expect("a profile");
    std::fs::write(
        config.join("settings.toml"),
        "[race]\nkill_target = \"7\"\n",
    )
    .expect("a settings file");
    let run = drive_in(
        profile,
        "state.jsonl",
        &image,
        "boot; select racebox; press cross; until page=race; set race.mode=eliminator; \
         select launch_race; press cross; \
         until screen=picker; press cross; \
         until screen.id=ship-select; press cross; \
         until stage=race within 3000; ticks 5",
        None,
        &[],
        &[],
        &["--no-audio", "--no-effects", "--no-intro"],
        false,
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let race = &run.last()["race"];
    assert_eq!(race["target"].as_u64(), Some(5), "{race}");
}

/// HD's page has no WEAPONS row, so an `Off` left in the profile by Pulse disarms nothing.
#[test]
#[ignore = "needs the HD disc image in data/images/"]
fn a_weapons_pick_left_in_the_profile_does_not_disarm_hd() {
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let profile = oag_testdata::scratch::dir("drive-stale-weapons");
    let config = profile.join("config/oag");
    std::fs::create_dir_all(&config).expect("a profile");
    std::fs::write(config.join("settings.toml"), "[race]\nweapons = \"Off\"\n")
        .expect("a settings file");
    let run = drive_in(
        profile,
        "state.jsonl",
        &image,
        "boot; select racebox; press cross; until page=race; ticks 20; \
         set race.mode=single_race; select launch_race; press cross; \
         until screen=picker; press cross; \
         until screen.id=ship-select; press cross; \
         until stage=race within 3000; ticks 5",
        None,
        &[("RUST_LOG", "info,oag_raceplay=debug")],
        &[],
        &["--no-audio", "--no-effects", "--no-intro"],
        false,
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let log = String::from_utf8_lossy(&run.output.stderr);
    assert!(log.contains("drawing the track's weapon pads"), "{log}");
    assert!(!log.contains("weapons off in this mode"), "{log}");
}

/// Omega's own slider opens on 200 (`default="200"`, steps from 50): an untouched TARGET row
/// reads it and the race ends on it.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn an_untouched_omega_target_row_opens_on_its_authored_default() {
    let Some(source) = oag_testdata::exact("data/extracted/ps4") else {
        return;
    };
    let run = drive_in(
        oag_testdata::scratch::dir("drive-omega-target"),
        "state.jsonl",
        &source,
        "boot; select racebox; press cross; until page=race; ticks 20; \
         set race.mode=eliminator; ticks 20; select launch_race",
        None,
        &[],
        &[],
        &["--no-audio", "--no-effects", "--no-intro"],
        false,
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let state = run.last();
    let row = state["screen"]["rows"]
        .as_array()
        .and_then(|rows| {
            rows.iter()
                .find(|row| row["setting"] == "race.score_target")
        })
        .unwrap_or_else(|| panic!("no TARGET row: {state}"));
    assert_eq!(row["value"].as_str(), Some("200"), "{row}");
}
