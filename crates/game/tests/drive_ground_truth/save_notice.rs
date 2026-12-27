//! A save that fails is said and asked about in the menus, a retry writes it, and Escape
//! leaves it; a slow one is drawn over the menus and never into a capture
//! (`docs/ui/save-notice.md`). The failures and the slow write are the debug build's
//! `OAG_TEST_SAVE_FAIL` and `OAG_TEST_SAVE_STUCK`.

use std::path::Path;

use super::{drive_args, game_binary, pulse, text};

/// The front end saves the chosen language as our menus open, so that is the write that fails.
const TO_THE_PROMPT: &str = "boot; ticks 5; expect screen.id=savefailed";

/// Drives `script` from the prompt with the first settings write failing, in a profile of its
/// own; returns whether the settings file it left names the language. Loading writes the file
/// without one.
fn with_a_failing_save(image: &Path, tag: &str, script: &str) -> bool {
    let profile = oag_testdata::scratch::dir(tag);
    let run = drive_args(
        image,
        tag,
        &format!("{TO_THE_PROMPT}; {script}"),
        None,
        &[
            ("XDG_CONFIG_HOME", profile.to_str().expect("a UTF-8 path")),
            ("OAG_TEST_SAVE_FAIL", "settings"),
        ],
        &[],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    assert!(
        run.states
            .iter()
            .any(|state| text(state, &["save"]) == Some("SAVE FAILED")),
        "the line says the save failed"
    );
    std::fs::read_to_string(profile.join("oag/settings.toml"))
        .expect("the game wrote its settings")
        .lines()
        .any(|line| line.starts_with("language"))
}

#[test]
#[ignore = "needs a Pulse disc image under data/images/"]
fn a_failed_settings_save_is_asked_about_and_the_retry_writes_it() {
    let Some(image) = pulse() else { return };
    assert!(
        with_a_failing_save(
            &image,
            "save-retry",
            "press cross; ticks 30; expect page=main; expect screen.id!=savefailed",
        ),
        "the retry wrote the settings"
    );
}

#[test]
#[ignore = "needs a Pulse disc image under data/images/"]
fn escape_leaves_a_failed_save_and_it_is_not_asked_again() {
    let Some(image) = pulse() else { return };
    assert!(
        !with_a_failing_save(
            &image,
            "save-escape",
            "escape; ticks 60; expect page=main; expect screen.id!=savefailed",
        ),
        "nothing was written after the failure"
    );
}

/// The frame `script` leaves in a window of 2048's screen shape, so the icon's places read in
/// its own units.
fn frame(image: &Path, tag: &str, script: &str, env: &[(&str, &str)]) -> Vec<u8> {
    let dir = oag_testdata::scratch::dir(tag);
    std::fs::create_dir_all(dir.join("oag")).expect("the profile");
    std::fs::write(
        dir.join("oag/settings.toml"),
        "[display]\nwindow_size = \"960x544\"\n",
    )
    .expect("its settings");
    let path = dir.join("frame.png");
    let mut env = env.to_vec();
    env.push(("XDG_CONFIG_HOME", dir.to_str().expect("a UTF-8 path")));
    let run = drive_args(
        image,
        tag,
        &format!("{script}; screenshot {}", path.display()),
        None,
        &env,
        &[],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    std::fs::read(&path).expect("the screenshot")
}

/// The same frame without and with a save that never ends.
fn without_and_with(image: &Path, tag: &str, script: &str) -> [Vec<u8>; 2] {
    [
        frame(image, &format!("{tag}-without"), script, &[]),
        frame(
            image,
            &format!("{tag}-with"),
            script,
            &[("OAG_TEST_SAVE_STUCK", "records")],
        ),
    ]
}

#[test]
#[ignore = "needs a Pulse disc image under data/images/"]
fn a_slow_save_shows_its_icon_top_right_of_the_menu() {
    let Some(image) = pulse() else { return };
    let [without, with] = without_and_with(&image, "save-menu", "boot; ticks 90");
    let icon = [864, 120, 64, 64];
    assert!(
        crop(&without, icon) != crop(&with, icon),
        "the icon is there"
    );
}

#[test]
#[ignore = "needs a Pulse disc image under data/images/"]
fn pulses_race_icon_stands_where_the_original_draws_it() {
    let Some(image) = pulse() else { return };
    let script = "boot; select racebox; press cross; until page=race; select launch_race; \
                  press cross; until screen=picker within 600; press cross; \
                  until screen.id=ship-select; press cross; until stage=race within 6000; ticks 90";
    let [without, with] = without_and_with(&image, "save-race", script);
    let record = [800, 8, 64, 60];
    let icon = [864, 120, 64, 64];
    assert_eq!(
        crop(&without, record),
        crop(&with, record),
        "the record time is clear"
    );
    assert!(
        crop(&without, icon) != crop(&with, icon),
        "the icon is at its place"
    );
}

/// The pixels of `[x, y, width, height]` of a 960x544 PNG.
fn crop(file: &[u8], [x, y, width, height]: [usize; 4]) -> Vec<u8> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(file))
        .read_info()
        .expect("a PNG");
    let mut pixels = vec![0; reader.output_buffer_size().expect("its size")];
    let info = reader.next_frame(&mut pixels).expect("its pixels");
    assert_eq!((info.width, info.height), (960, 544), "2048's shape");
    let channels = info.line_size / 960;
    (y..y + height)
        .flat_map(|row| {
            let start = row * info.line_size + x * channels;
            pixels[start..start + width * channels].to_vec()
        })
        .collect()
}

/// A race capture, with `env` set.
fn capture(image: &Path, tag: &str, env: &[(&str, &str)]) -> Vec<u8> {
    let dir = oag_testdata::scratch::dir(tag);
    let path = dir.join("race.png");
    let output = game_binary()
        .arg(image)
        .args(["--race", "--ticks", "90", "--no-audio", "--screenshot"])
        .arg(&path)
        .env("XDG_CONFIG_HOME", dir.join("config"))
        .env("XDG_DATA_HOME", dir.join("data"))
        .env("XDG_STATE_HOME", dir.join("state"))
        .envs(env.iter().copied())
        .output()
        .expect("running oag-game");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    std::fs::read(&path).expect("the capture")
}

#[test]
#[ignore = "needs a Pulse disc image under data/images/"]
fn a_capture_never_carries_the_notice() {
    let Some(image) = pulse() else { return };
    let plain = capture(&image, "save-capture-plain", &[]);
    let saving = capture(
        &image,
        "save-capture-saving",
        &[
            ("OAG_TEST_SAVE_STUCK", "records"),
            ("OAG_TEST_SAVE_FAIL", "settings"),
        ],
    );
    assert!(plain == saving, "the captures are the same bytes");
}
