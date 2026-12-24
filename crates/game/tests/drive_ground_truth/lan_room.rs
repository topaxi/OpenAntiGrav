//! A LAN room with two games over loopback: the pick is made in the room, and a room with a
//! pick one install cannot load does not start (`docs/networking/README.md`, "LAN play").

use std::net::UdpSocket;
use std::path::Path;

use super::{Run, drive_flags};

fn free_port() -> u16 {
    UdpSocket::bind(("127.0.0.1", 0))
        .expect("a free port")
        .local_addr()
        .expect("bound")
        .port()
}

/// One game of the pair, with its own profile and the add-on folder `dlc`.
fn play(image: &Path, tag: &str, script: &str, dlc: &str, ports: (u16, u16)) -> Run {
    let (game, discovery) = (ports.0.to_string(), ports.1.to_string());
    let run = drive_flags(
        image,
        tag,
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

const TO_LAN: &str = "boot; select multiplayer; press cross; select multiplayer_lan; press cross";

/// The host takes an add-on team the joiner's install has no pack for: START is refused until
/// the host changes it, and neither Ship Select offers it once the joiner is in the room.
#[test]
#[ignore = "needs a Pulse disc image in data/images/ and the Pulse add-on packs in data/dlc/"]
fn a_lan_room_starts_only_with_picks_everybody_can_load() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let packs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/dlc");
    if !packs.is_dir() {
        assert!(
            std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
            "data/dlc is missing"
        );
        return;
    }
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
         expect race.team=Feisar"
    );
    let joiner = format!(
        "{TO_LAN}; wait 6000; select lan_join; press cross; until screen=join; \
         select empty; press cross; until screen=prompt; type 127.0.0.1; press start; \
         select seat(0) within 6000; press cross; until rows=ship within 6000; \
         select ship; press right; select ship; press cross; until screen.id=ship-select; \
         expect rows!=Harimau; press circle; until rows=ship within 600; \
         until stage=race within 100000; expect race.team=Qirex"
    );
    let none = none.to_path_buf();
    std::thread::scope(|scope| {
        let none = none.display().to_string();
        let packs = packs.display().to_string();
        let image = &image;
        let other = scope.spawn(move || play(image, "lan-room-joiner", &joiner, &none, ports));
        play(image, "lan-room-host", &host, &packs, ports);
        other.join().expect("the joiner");
    });
}
