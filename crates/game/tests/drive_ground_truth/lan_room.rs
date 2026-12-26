//! A LAN room with two games over loopback: the pick is made in the room, and a room with a
//! pick one install cannot load does not start (`docs/networking/README.md`, "LAN play").

use std::net::UdpSocket;
use std::path::Path;
use std::process::{Child, Stdio};
use std::time::{Duration, Instant};

use super::{PIN, Run, drive_in, game_binary};

fn free_port() -> u16 {
    UdpSocket::bind(("127.0.0.1", 0))
        .expect("a free port")
        .local_addr()
        .expect("bound")
        .port()
}

/// One game of the pair, with its own profile, the add-on folder `dlc` and `team` as the ship
/// last flown.
fn play(
    image: &Path,
    tag: &str,
    script: &str,
    dlc: &str,
    team: Option<&str>,
    ports: (u16, u16),
) -> Run {
    let (game, discovery) = (ports.0.to_string(), ports.1.to_string());
    let profile = oag_testdata::scratch::dir(&format!("drive-{tag}"));
    if let Some(team) = team {
        let config = profile.join("config/oag");
        std::fs::create_dir_all(&config).expect("a folder");
        std::fs::write(
            config.join("settings.toml"),
            format!("[race]\nteam = \"{team}\"\n"),
        )
        .expect("written");
    }
    let run = drive_in(
        profile,
        "state.jsonl",
        image,
        script,
        None,
        &[("OAG_DLC", dlc), ("OAG_TEST_DISCOVERY_PORT", &discovery)],
        // A hosted race draws its own seed, which the harness's pin would refuse.
        &["--seed", "1", "--net-port", &game],
        &["--no-audio", "--no-effects", "--no-intro"],
        false,
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    run
}

/// The add-on packs' folder, `None` where a disc-less run may skip.
fn packs() -> Option<String> {
    let packs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/dlc");
    if !packs.is_dir() {
        assert!(
            std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
            "data/dlc is missing"
        );
        return None;
    }
    Some(packs.display().to_string())
}

const TO_LAN: &str = "boot; select multiplayer; press cross; select multiplayer_lan; press cross";
/// The host's last step: its game closing ends the race for a joiner that is still loading.
const STAY: &str = "wait 6000";

/// The host takes an add-on team the joiner's install has no pack for: START is refused until
/// the host changes it, and neither Ship Select offers it once the joiner is in the room.
#[test]
#[ignore = "needs a Pulse disc image in data/images/ and the Pulse add-on packs in data/dlc/"]
fn a_lan_room_starts_only_with_picks_everybody_can_load() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let Some(packs) = packs() else {
        return;
    };
    let none = oag_testdata::scratch::dir("lan-room-no-packs");
    let ports = (free_port(), free_port());
    let host = format!(
        "{TO_LAN}; select lan_host; press cross; until page=race; set race.mode=single_race; \
         select launch_race; press cross; until screen=picker; press cross; \
         until rows=ship within 6000; select ship; press cross; until screen.id=ship-select; \
         select Harimau; press cross; until rows=ship within 600; \
         until rows=seat(1) within 20000; wait 3000; select start; press cross; wait 3000; \
         expect stage=menu; select ship; press cross; until screen.id=ship-select; \
         expect rows!=Harimau; select Feisar; press cross; until rows=ship within 600; \
         wait 2000; select start; press cross; until stage=race within 20000; \
         expect race.team=Feisar; {STAY}"
    );
    let joiner = format!(
        "{TO_LAN}; wait 6000; select lan_join; press cross; until screen=join; \
         select empty; press cross; until screen=prompt; type 127.0.0.1; press start; \
         select seat(0) within 6000; press cross; until rows=ship within 6000; \
         select ship; press right; select ship; press cross; until screen.id=ship-select; \
         expect rows!=Harimau; press circle; until rows=ship within 600; \
         until stage=menu rows!=ship within 100000; \
         until stage=race within 100000; expect race.team=Qirex"
    );
    let none = none.to_path_buf();
    std::thread::scope(|scope| {
        let none = none.display().to_string();
        let image = &image;
        let other =
            scope.spawn(move || play(image, "lan-room-joiner", &joiner, &none, None, ports));
        play(image, "lan-room-host", &host, &packs, None, ports);
        other.join().expect("the joiner");
    });
}

/// A joiner whose last ship the host's install lacks is in the room with no pick: START is
/// refused until they make one there.
#[test]
#[ignore = "needs a Pulse disc image in data/images/ and the Pulse add-on packs in data/dlc/"]
fn a_lan_joiner_whose_last_ship_the_host_lacks_is_not_ready_until_they_pick() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let Some(packs) = packs() else {
        return;
    };
    let none = oag_testdata::scratch::dir("lan-room-host-no-packs");
    let ports = (free_port(), free_port());
    let host = format!(
        "{TO_LAN}; select lan_host; press cross; until page=race; set race.mode=single_race; \
         select launch_race; press cross; until screen=picker; press cross; \
         until rows=ship within 6000; until rows=seat(1) within 20000; wait 3000; \
         select start; press cross; wait 3000; expect stage=menu; \
         wait 12000; select start; press cross; until stage=race within 20000; {STAY}"
    );
    let joiner = format!(
        "{TO_LAN}; wait 6000; select lan_join; press cross; \
         until screen=join; select empty; press cross; until screen=prompt; type 127.0.0.1; \
         press start; select seat(0) within 6000; press cross; until rows=ship within 6000; \
         wait 8000; select ship; press right; until stage=race within 100000; \
         expect race.team!=Harimau"
    );
    let none = none.display().to_string();
    std::thread::scope(|scope| {
        let image = &image;
        let other = scope.spawn(move || {
            play(
                image,
                "lan-room-late-joiner",
                &joiner,
                &packs,
                Some("Harimau"),
                ports,
            )
        });
        play(image, "lan-room-late-host", &host, &none, None, ports);
        other.join().expect("the joiner");
    });
}

/// The host leaves its room: the joiner is back on the list, told so.
#[test]
#[ignore = "needs a Pulse disc image in data/images/"]
fn a_lan_joiner_is_told_that_the_host_left_the_room() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let none = oag_testdata::scratch::dir("lan-room-left-no-packs");
    let ports = (free_port(), free_port());
    let host = format!(
        "{TO_LAN}; select lan_host; press cross; until page=race; set race.mode=single_race; \
         select launch_race; press cross; until screen=picker; press cross; \
         until rows=ship within 6000; until rows=seat(1) within 20000; wait 3000; \
         press circle; until screen=page within 600; wait 8000"
    );
    let joiner = format!(
        "{TO_LAN}; wait 6000; select lan_join; press cross; until screen=join; \
         select empty; press cross; until screen=prompt; type 127.0.0.1; press start; \
         select seat(0) within 6000; press cross; until rows=ship within 6000; \
         until footnote=\"THE HOST LEFT THE GAME\" within 20000"
    );
    let none = none.display().to_string();
    std::thread::scope(|scope| {
        let image = &image;
        let other =
            scope.spawn(|| play(image, "lan-room-left-joiner", &joiner, &none, None, ports));
        play(image, "lan-room-left-host", &host, &none, None, ports);
        other.join().expect("the joiner");
    });
}

/// A host's game this test kills, gone with the test however it ends.
struct Killed(Child);

impl Drop for Killed {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A host whose process dies while the joiner is loading: the link only times out.
#[test]
#[ignore = "needs a Pulse disc image in data/images/"]
fn a_lan_joiner_is_told_that_the_host_left_when_it_dies_during_loading() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let (game, discovery) = (free_port().to_string(), free_port().to_string());
    let host_profile = oag_testdata::scratch::dir("lan-room-dies-host");
    let joiner_profile = oag_testdata::scratch::dir("lan-room-dies-joiner");
    let states = joiner_profile.join("state.jsonl");
    let script = format!(
        "{TO_LAN}; select lan_host; press cross; until page=race; set race.mode=single_race; \
         select launch_race; press cross; until screen=picker; press cross; \
         until rows=ship within 6000; until rows=seat(1) within 20000; wait 3000; \
         select start; press cross; ticks 1000000"
    );
    let host = game_binary()
        .arg(&image)
        .args([
            "--no-audio",
            "--no-effects",
            "--no-intro",
            "--no-soundtrack",
        ])
        .args(["--seed", "1", "--net-port", &game, "--drive", &script])
        .env("XDG_CONFIG_HOME", host_profile.join("config"))
        .env("XDG_DATA_HOME", host_profile.join("data"))
        .env("XDG_STATE_HOME", host_profile.join("state"))
        .env("OAG_TEST_DISCOVERY_PORT", &discovery)
        .env(PIN.0, PIN.1)
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DISPLAY")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("running oag-game");
    let joiner = format!(
        "{TO_LAN}; wait 6000; select lan_join; press cross; until screen=join; \
         select empty; press cross; until screen=prompt; type 127.0.0.1; press start; \
         select seat(0) within 6000; press cross; \
         until stage=loading within 100000; \
         until notice=\"THE HOST LEFT THE GAME\" within 100000"
    );
    let run = std::thread::scope(|scope| {
        let watched = &states;
        scope.spawn(move || {
            let mut host = Killed(host);
            let deadline = Instant::now() + Duration::from_secs(180);
            while Instant::now() < deadline {
                // The loading screen after the room's list, not the boot's.
                let log = std::fs::read_to_string(watched).unwrap_or_default();
                if log
                    .split_once(r#""id":"join""#)
                    .is_some_and(|(_, after)| after.contains(r#""stage":"loading""#))
                {
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            let _ = host.0.kill();
        });
        drive_in(
            joiner_profile,
            "state.jsonl",
            &image,
            &joiner,
            None,
            &[("OAG_TEST_DISCOVERY_PORT", &discovery)],
            &["--seed", "1", "--net-port", &game],
            &["--no-audio", "--no-effects", "--no-intro"],
            false,
        )
    });
    assert!(run.output.status.success(), "{}", run.why_not_success());
}
