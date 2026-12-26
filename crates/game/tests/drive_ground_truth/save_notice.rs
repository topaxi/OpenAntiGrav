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
            .any(|state| text(state, &["save"]) == Some("SAVE FAILED. TRY AGAIN?")),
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

/// The lower right corner of the main menu's frame, with `env` set.
fn corner_of_the_menu(image: &Path, tag: &str, env: &[(&str, &str)]) -> Vec<u8> {
    let shot = oag_testdata::scratch::dir(tag);
    let path = shot.join("menu.png");
    let run = drive_args(
        image,
        tag,
        &format!("boot; ticks 90; screenshot {}", path.display()),
        None,
        env,
        &[],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let decoder = png::Decoder::new(std::io::BufReader::new(
        std::fs::File::open(&path).expect("the screenshot"),
    ));
    let mut reader = decoder.read_info().expect("a PNG");
    let mut pixels = vec![0; reader.output_buffer_size().expect("its size")];
    let info = reader.next_frame(&mut pixels).expect("its pixels");
    let (width, height) = (info.width as usize, info.height as usize);
    let row = info.line_size;
    let channels = row / width;
    (height - height / 12..height)
        .flat_map(|y| {
            let start = y * row + width * 9 / 10 * channels;
            pixels[start..start + width / 10 * channels].to_vec()
        })
        .collect()
}

#[test]
#[ignore = "needs a Pulse disc image under data/images/"]
fn a_slow_save_is_drawn_over_the_menu() {
    let Some(image) = pulse() else { return };
    let without = corner_of_the_menu(&image, "save-without", &[]);
    let with = corner_of_the_menu(&image, "save-with", &[("OAG_TEST_SAVE_STUCK", "records")]);
    assert!(without != with, "the line is on the frame");
}

/// The frame of the racebox page in a 4:3 window, whose `Back` hint reaches the corner.
fn racebox_at_4_3(image: &Path, tag: &str, env: &[(&str, &str)]) -> Vec<u8> {
    let dir = oag_testdata::scratch::dir(tag);
    std::fs::create_dir_all(dir.join("oag")).expect("the profile");
    std::fs::write(
        dir.join("oag/settings.toml"),
        "[display]\nwindow_size = \"1024x768\"\n",
    )
    .expect("its settings");
    let path = dir.join("page.png");
    let mut env = env.to_vec();
    env.push(("XDG_CONFIG_HOME", dir.to_str().expect("a UTF-8 path")));
    let run = drive_args(
        image,
        tag,
        &format!(
            "boot; select racebox; press cross; until page=race; ticks 90; screenshot {}",
            path.display()
        ),
        None,
        &env,
        &[],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    std::fs::read(&path).expect("the screenshot")
}

#[test]
#[ignore = "needs a Pulse disc image under data/images/"]
fn the_corner_line_stands_above_a_footer_hint_that_reaches_it() {
    let Some(image) = pulse() else { return };
    let without = racebox_at_4_3(&image, "save-lift-without", &[]);
    let with = racebox_at_4_3(
        &image,
        "save-lift-with",
        &[("OAG_TEST_SAVE_STUCK", "records")],
    );
    // Over the lower half of the `Back` hint, then where the lifted line stands.
    let hint = [880, 750, 110, 8];
    let lifted = [880, 660, 110, 20];
    assert_eq!(crop(&without, hint), crop(&with, hint), "the hint is clear");
    assert!(
        crop(&without, lifted) != crop(&with, lifted),
        "the line is above it"
    );
}

/// The pixels of `[x, y, width, height]` of a 1024 wide PNG.
fn crop(file: &[u8], [x, y, width, height]: [usize; 4]) -> Vec<u8> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(file))
        .read_info()
        .expect("a PNG");
    let mut pixels = vec![0; reader.output_buffer_size().expect("its size")];
    let info = reader.next_frame(&mut pixels).expect("its pixels");
    assert_eq!((info.width, info.height), (1024, 768), "a 4:3 frame");
    let channels = info.line_size / 1024;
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
