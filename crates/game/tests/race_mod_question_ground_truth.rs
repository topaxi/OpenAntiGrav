//! BACK out of the question "get the host's mods?" declines it, by every way BACK arrives
//! (`docs/architecture/adr/0118-a-lan-host-sends-its-race-mods.md`): the joiner is left on the
//! host list, and choosing the host again asks again. A joiner is `oag-game --drive`; the host
//! is the real `oag_net::lan::Hosted` on this machine.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game --run-ignored all \
//!     -E 'test(/^race_mod_question_ground_truth::/)'
//! ```

use std::process::Command;

use oag_game::mods::Mods;
use oag_game::settings;
use oag_net::lan::Hosted;
use oag_net::mod_share::Shelf;
use serde_json::Value;

use crate::race_mod_join_ground_truth::{IMAGE, TITLE, free_udp_port, hosting};

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn back_out_of_the_mods_question_declines_it_and_the_host_can_be_chosen_again() {
    let Some(image) = oag_testdata::image(IMAGE) else {
        return;
    };
    let Some(manifest) = oag_testdata::exact("assets/mods/official/rebalance/oag-mod.toml") else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("lan-question");
    let base = scratch.join("host-mods");
    std::fs::create_dir_all(base.join("rebalance")).unwrap();
    std::fs::copy(manifest, base.join("rebalance/oag-mod.toml")).unwrap();
    let host_mods = Mods::load_from(&[base], &settings::Mods::default()).unwrap();

    let discovery = free_udp_port();
    let mut config = hosting(&host_mods, &image.display().to_string(), discovery);
    config.share = Some(Shelf::new(
        config.params.mods.clone(),
        host_mods.installed_race_mods(TITLE),
    ));
    let (_hosted, _own) = Hosted::spawn(config).expect("hosts the race");

    let ask = "select seat(0); press cross; until screen.id=lanmods within 120";
    let mut script = String::from(
        "boot; select multiplayer; press cross; until page=multiplayer; \
         select multiplayer_lan; press cross; until page=lan; \
         select lan_join; press cross; until screen=join; until rows=seat(0) within 60; ",
    );
    // Keyboard Escape, the system Back, the pad's back button and a right click.
    for back in ["escape", "back", "press circle", "draw; click right"] {
        script.push_str(&format!(
            "{ask}; {back}; ticks 30; expect screen=join; expect rows=seat(0); "
        ));
    }
    script.push_str(ask);

    let log = scratch.join("states.jsonl");
    let output = Command::new(env!("CARGO_BIN_EXE_oag-game"))
        .arg(&image)
        .args([
            "--no-audio",
            "--no-soundtrack",
            "--no-effects",
            "--no-intro",
        ])
        .args(["--drive", &script])
        .arg("--state-log")
        .arg(&log)
        .env("XDG_CONFIG_HOME", scratch.join("config"))
        .env("XDG_DATA_HOME", scratch.join("data"))
        .env("XDG_STATE_HOME", scratch.join("state"))
        .env("OAG_MODS", scratch.join("no-mods"))
        .env("OAG_TRACKS", scratch.join("no-tracks"))
        .env("OAG_TEST_DISCOVERY_PORT", discovery.to_string())
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DISPLAY")
        .output()
        .expect("running oag-game");
    let states = std::fs::read_to_string(&log).unwrap_or_default();
    let last: Option<Value> = states
        .lines()
        .last()
        .and_then(|line| serde_json::from_str(line).ok());
    assert!(
        output.status.success(),
        "{:?}\n{last:#?}\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
}
