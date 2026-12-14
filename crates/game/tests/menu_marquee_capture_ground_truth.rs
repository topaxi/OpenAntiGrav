//! `--menu-page` runs the live menu's marquee: a still of a page whose focused row overflows moves
//! with `--menu-picker-seconds`, the seconds the cursor has sat on it, and a page that fits does
//! not.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game --run-ignored all \
//!     -E 'test(/^menu_marquee_capture_ground_truth::/)'
//! ```

use std::path::Path;

/// `page` of the title at `image` as PNG bytes, the cursor having sat for `held` seconds.
fn still(image: &Path, profile: &Path, page: &str, held: &str) -> Vec<u8> {
    let out = profile.join(format!("{page}-{held}.png"));
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_oag-game"))
        .arg(image)
        .args(["--no-audio", "--menu-page", page, "--menu-picker-seconds"])
        .arg(held)
        .args(["--size", "480x272", "--screenshot"])
        .arg(&out)
        .env("XDG_CONFIG_HOME", profile.join("config"))
        .env("XDG_DATA_HOME", profile.join("data"))
        .env("XDG_STATE_HOME", profile.join("state"))
        .env("OAG_MODS", profile.join("no-mods"))
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DISPLAY")
        .output()
        .expect("running oag-game");
    assert!(
        output.status.success(),
        "{:?}\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    std::fs::read(&out).expect("the screenshot was written")
}

/// A saved monitor name longer than any row, so the focused `MONITOR` value on the DISPLAY page
/// overflows its room; Pure's AUDIO page has nothing that overflows.
fn long_named_monitor(profile: &Path) {
    let dir = profile.join("config/oag");
    std::fs::create_dir_all(&dir).expect("creating the settings directory");
    std::fs::write(
        dir.join("settings.toml"),
        "[display]\nmonitor = \"A monitor with a name far longer than any menu row could ever hold\"\n",
    )
    .expect("writing the settings");
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_menu_page_still_scrolls_an_overflowing_row_and_leaves_a_page_that_fits() {
    let Some(image) = oag_testdata::image("pure-psp-eu.chd") else {
        return;
    };
    let profile = oag_testdata::scratch::dir("menu-marquee-capture");
    long_named_monitor(profile.path());
    let moving =
        |page| still(&image, profile.path(), page, "0") != still(&image, profile.path(), page, "2");
    assert!(
        moving("display"),
        "the focused MONITOR value did not scroll"
    );
    assert!(!moving("audio"), "a page that fits moved with the time");
}
