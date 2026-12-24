//! A network race pays team loyalty on a title whose end screens bank nothing (Pure), as the same
//! race offline does: real processes, a real `oag-server lobby` and a real circuit on localhost.
//!
//! The host is a headless bot, which writes no records file; the guest is driven through the menus,
//! as a player is, and is the one whose records are read.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this project does not
//! ship. See `docs/architecture/adr/0006-no-copyrighted-content.md`.

use crate::net_rejoin_ground_truth::{Lab, Proc};

const IMAGE: &str = "pure-psp-eu.chd";
const TRACK: &str = "Data\\Environments\\01_Vineta_K\\track.vex";

/// From the ONLINE page to the grid of the host's room.
const JOIN: &str = "until screen=page page=online within 3000; select online_join; press cross; \
                    until screen=join within 600; press down; select seat(0) within 3000; press cross; \
                    until screen=picker within 600; ticks 60; press cross; until stage=race within 6000";

fn lab(tag: &str) -> Option<(Lab, Proc)> {
    let image = oag_testdata::image(IMAGE)?;
    let mut lab = Lab::new(tag, image, 20_000);
    lab.track = TRACK;
    let host = lab.client_env("host", true, &[], &[]);
    lab.wait("the room to open", 90, |lab| {
        lab.read("host").contains("online: room 1: 1 in it")
    });
    lab.remember_lobby("guest");
    Some((lab, host))
}

/// The guest's `[[loyalty]]` rows as `(team, total)`.
fn loyalty(lab: &Lab) -> Vec<(String, i64)> {
    let file = lab.dir.join("guest/config/oag/records.toml");
    let Ok(text) = std::fs::read_to_string(file) else {
        return Vec::new();
    };
    let records: toml::Table = toml::from_str(&text).expect("the records are TOML");
    records
        .get("loyalty")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .map(|row| {
            (
                row["team"].as_str().expect("team").to_string(),
                row["total"].as_integer().expect("total"),
            )
        })
        .collect()
}

/// The awards `log` names, `loyalty: <team> +<award> (total <n>)`.
fn awards(lab: &Lab, log: &str) -> Vec<i64> {
    lab.read(log)
        .lines()
        .filter_map(|line| line.split("loyalty: ").nth(1))
        .map(|line| {
            let after = line.split('+').nth(1).expect("an award");
            let number = after.split_whitespace().next().expect("an award");
            number.parse().expect("a number")
        })
        .collect()
}

/// Waits for the award to be on the disk: the save syncs its file off the frame, which a busy
/// disk holds up for seconds, and the test kills the game.
fn wait_for_the_save(lab: &Lab) {
    lab.wait("the award to be saved", 60, |lab| !loyalty(lab).is_empty());
}

/// A finished race pays the guest's own team once, and nothing the race moved otherwise.
#[test]
#[ignore = "needs a disc image"]
fn a_finished_network_race_pays_the_teams_loyalty_once() {
    let Some((lab, mut host)) = lab("loyalty") else {
        return;
    };
    let mut guest = lab.relaunch("guest", &format!("{JOIN}; ticks 4000000000"));
    lab.wait("the guest to be paid", 240, |lab| {
        !awards(lab, "guest-again").is_empty()
    });
    wait_for_the_save(&lab);
    // Long enough that a second award, if the finish paid one each frame, would be on the disk.
    std::thread::sleep(std::time::Duration::from_secs(5));
    let paid = awards(&lab, "guest-again");
    guest.kill();
    host.kill();
    assert_eq!(paid.len(), 1, "paid once: {paid:?}");
    assert!(paid[0] > 0, "{paid:?}");
    assert_eq!(loyalty(&lab), [("feisar".to_string(), paid[0])]);
}

/// A race left early pays nothing, as offline.
#[test]
#[ignore = "needs a disc image"]
fn a_network_race_left_early_pays_no_loyalty() {
    let Some((lab, mut host)) = lab("loyalty-left") else {
        return;
    };
    let script =
        format!("{JOIN}; until sim_tick>=600 within 6000; escape; ticks 5; escape; ticks 60; quit");
    let mut guest = lab.relaunch("guest", &script);
    assert!(
        guest.finish(240).is_some_and(|status| status.success()),
        "{}",
        lab.read("guest-again")
    );
    host.kill();
    assert!(awards(&lab, "guest-again").is_empty());
    assert!(loyalty(&lab).is_empty(), "{:?}", loyalty(&lab));
}

/// A guest killed mid-race and back through REJOIN RACE is paid once for that race.
#[test]
#[ignore = "needs a disc image"]
fn a_rejoined_network_race_pays_its_loyalty_once() {
    let Some((lab, mut host)) = lab("loyalty-rejoin") else {
        return;
    };
    let mut first = lab.relaunch("guest", &format!("{JOIN}; ticks 4000000000"));
    lab.wait("the guest to be racing", 180, |lab| {
        lab.record("guest").exists() && lab.read("guest-again").contains("online: the race is on")
    });
    std::thread::sleep(std::time::Duration::from_secs(8));
    first.kill();
    assert!(
        awards(&lab, "guest-again").is_empty(),
        "killed before the finish"
    );
    std::fs::rename(
        lab.dir.join("guest-again.log"),
        lab.dir.join("guest-first.log"),
    )
    .expect("the first run's log");
    let mut again = lab.relaunch(
        "guest",
        "until screen.id=rejoinrace within 3600; press cross; \
         until stage=race within 3600; ticks 4000000000",
    );
    lab.wait("the rejoined guest to be paid", 240, |lab| {
        !awards(lab, "guest-again").is_empty()
    });
    wait_for_the_save(&lab);
    std::thread::sleep(std::time::Duration::from_secs(5));
    let paid = awards(&lab, "guest-again");
    again.kill();
    host.kill();
    assert_eq!(paid.len(), 1, "{paid:?}");
    assert_eq!(loyalty(&lab), [("feisar".to_string(), paid[0])]);
}
