//! The boot notice for an encrypted Pure DLC pack, through the real session (`oag-game
//! --drive`, no window) on the real Pure and Pulse discs (`docs/architecture/menus.md`,
//! "Boot notices").
//!
//! The pack is a zip of this test's own with a `pi.wad` that is not a WAD, which is what the
//! scan calls an encrypted Pure pack, so the test does not depend on what `data/dlc` holds.
//! Each launch names its folder with `--dlc` and turns the notice on with `--boot-notice`, because a
//! scripted run never waits on one otherwise.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game --run-ignored all \
//!     -E 'test(/^boot_notice_ground_truth::/)'
//! ```

use std::io::Write as _;
use std::path::{Path, PathBuf};

use serde_json::Value;

/// The `[notices]` key a pack's dismissal is stored under.
fn key(zip: &str) -> String {
    format!("pure-dlc-encrypted:{zip}")
}

/// A zip with an encrypted-looking `pi.wad`: no WAD header, as Pure's ciphertext has none.
fn encrypted_pack(dir: &Path, name: &str) -> PathBuf {
    let ciphertext: Vec<u8> = (0..4096u32)
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8 | 0x80)
        .collect();
    let mut buffer = std::io::Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut buffer);
        let options: zip::write::SimpleFileOptions = zip::write::FileOptions::default();
        writer
            .start_file("UCES00001DTESTPACK/pi.wad", options)
            .unwrap();
        writer.write_all(&ciphertext).unwrap();
        writer.finish().unwrap();
    }
    let path = dir.join(name);
    std::fs::write(&path, buffer.into_inner()).unwrap();
    path
}

/// A profile directory of this test's own, and the packs it holds.
struct Profile {
    dir: oag_testdata::scratch::TempDir,
}

impl Profile {
    fn fresh(tag: &str) -> Self {
        let dir = oag_testdata::scratch::dir(&format!("boot-notice-{tag}"));
        std::fs::create_dir_all(dir.join("packs")).unwrap();
        Self { dir }
    }

    fn pack(&self, name: &str) -> PathBuf {
        encrypted_pack(&self.dir.join("packs"), name)
    }

    fn settings(&self) -> String {
        std::fs::read_to_string(self.dir.join("config/oag/settings.toml")).unwrap_or_default()
    }

    /// One launch of `image` on `script` with the packs made so far; the states it reported, in
    /// order. With `asked` the run passes `--boot-notice`.
    fn drive(&self, image: &Path, asked: bool, script: &str) -> Vec<Value> {
        let log = self.dir.join("state.jsonl");
        let _ = std::fs::remove_file(&log);
        let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_oag-game"));
        command.arg(image);
        command.arg("--dlc").arg(self.dir.join("packs"));
        if asked {
            command.arg("--boot-notice");
        }
        let output = command
            .args([
                "--no-audio",
                "--no-soundtrack",
                "--no-effects",
                "--drive",
                script,
            ])
            .arg("--state-log")
            .arg(&log)
            .env("XDG_CONFIG_HOME", self.dir.join("config"))
            .env("XDG_DATA_HOME", self.dir.join("data"))
            .env("XDG_STATE_HOME", self.dir.join("state"))
            .env("OAG_TRACKS", self.dir.join("no-tracks"))
            .env("OAG_MODS", self.dir.join("no-mods"))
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
        std::fs::read_to_string(&log)
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).expect("a state line is JSON"))
            .collect()
    }
}

fn stages(states: &[Value]) -> Vec<&str> {
    let mut out: Vec<&str> = Vec::new();
    for state in states {
        let stage = state["stage"].as_str().unwrap_or_default();
        if out.last() != Some(&stage) {
            out.push(stage);
        }
    }
    out
}

fn pure() -> Option<PathBuf> {
    oag_testdata::image("pure-psp-eu.chd")
}

fn pulse() -> Option<PathBuf> {
    oag_testdata::image("pulse-psp-eu.chd")
}

/// Two seconds on the notice: the loading screen's fade and the hand-off to the boot movies
/// would have happened by then, were they not held.
const HELD: &str = "until stage=notice within 600; ticks 120; expect stage=notice; press cross; \
     until stage=frontend within 900";
const ANSWER_OK: &str =
    "until stage=notice within 600; press cross; until stage=frontend within 900";
const ANSWER_REMEMBER: &str =
    "until stage=notice within 600; press right; press cross; until stage=frontend within 900";
const NO_NOTICE: &str = "until stage=frontend within 900";

#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn ok_alone_is_shown_before_the_boot_movies_and_again_on_the_next_start() {
    let Some(image) = pure() else { return };
    let profile = Profile::fresh("ok");
    profile.pack("A Pure Pack.zip");

    let first = profile.drive(&image, true, HELD);
    let order = stages(&first);
    let notice = order.iter().position(|stage| *stage == "notice");
    let movies = order.iter().position(|stage| *stage == "frontend");
    assert!(
        notice.is_some() && notice < movies,
        "the notice comes before the boot movies: {order:?}"
    );
    let shown = first
        .iter()
        .find(|state| state["stage"] == "notice")
        .unwrap();
    assert_eq!(
        shown["notice"],
        "This Pure DLC pack is encrypted. OpenAntiGrav needs a decrypted pack from your own copy."
    );
    assert!(
        !profile.settings().contains("[notices]"),
        "OK keeps nothing"
    );

    let second = profile.drive(&image, true, ANSWER_OK);
    assert!(
        stages(&second).contains(&"notice"),
        "OK alone shows it again: {:?}",
        stages(&second)
    );
}

#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn dont_show_again_is_kept_per_pack_and_a_new_pack_is_shown() {
    let Some(image) = pure() else { return };
    let profile = Profile::fresh("remember");
    profile.pack("A Pure Pack.zip");

    profile.drive(&image, true, ANSWER_REMEMBER);
    assert!(
        profile.settings().contains(&key("A Pure Pack.zip")),
        "the answer is in settings.toml:\n{}",
        profile.settings()
    );

    let again = profile.drive(&image, true, NO_NOTICE);
    assert!(
        !stages(&again).contains(&"notice"),
        "the answered pack is not shown again: {:?}",
        stages(&again)
    );

    profile.pack("Another Pure Pack.zip");
    let new = profile.drive(&image, true, ANSWER_OK);
    assert!(
        stages(&new).contains(&"notice"),
        "a pack not answered for is shown: {:?}",
        stages(&new)
    );
}

#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn back_is_ok_alone() {
    let Some(image) = pure() else { return };
    let profile = Profile::fresh("back");
    profile.pack("A Pure Pack.zip");
    profile.drive(
        &image,
        true,
        "until stage=notice within 600; press circle; until stage=frontend within 900",
    );
    assert!(!profile.settings().contains("[notices]"));
}

#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn a_scripted_run_is_never_blocked_unless_it_asks() {
    let Some(image) = pure() else { return };
    let profile = Profile::fresh("scripted");
    profile.pack("A Pure Pack.zip");
    let states = profile.drive(&image, false, NO_NOTICE);
    assert!(
        !stages(&states).contains(&"notice"),
        "{:?}",
        stages(&states)
    );
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_pulse_start_says_nothing_about_a_pure_pack() {
    let Some(image) = pulse() else { return };
    let profile = Profile::fresh("pulse");
    profile.pack("A Pure Pack.zip");
    let states = profile.drive(&image, true, NO_NOTICE);
    assert!(
        !stages(&states).contains(&"notice"),
        "{:?}",
        stages(&states)
    );
}

/// The answers' places in the 1440x816 window a drive runs in, read off a screenshot of the
/// notice (`docs/architecture/menus.md`, "Boot notices").
const OK_AT: &str = "mouse 200 718";
const REMEMBER_AT: &str = "mouse 945 718";

#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn a_click_answers_where_it_lands() {
    let Some(image) = pure() else { return };
    let profile = Profile::fresh("pointer");
    profile.pack("A Pure Pack.zip");

    profile.drive(
        &image,
        true,
        &format!("until stage=notice within 600; {OK_AT}; click; until stage=frontend within 900"),
    );
    assert!(
        !profile.settings().contains("[notices]"),
        "OK keeps nothing"
    );

    profile.drive(
        &image,
        true,
        &format!(
            "until stage=notice within 600; {REMEMBER_AT}; click; until stage=frontend within 900"
        ),
    );
    assert!(profile.settings().contains(&key("A Pure Pack.zip")));
}

/// The boot chain's save notice on `image`: shown, shown again after OK, and never again after
/// OK, DON'T SHOW AGAIN (`docs/ui/save-notice.md`, "Boot notice"). `notice` is the chain's
/// screen and `before` the script that reaches it.
fn the_save_notice_is_remembered(tag: &str, image: &Path, notice: &str, before: &str) {
    let profile = Profile::fresh(tag);
    let until = format!("{before} until frontend=\"{notice}\" within 900;");
    let on = |states: &[Value]| states.iter().any(|state| state["frontend"] == notice);

    // OK is what a screen starts on, and is what cross takes.
    let states = profile.drive(image, true, &format!("{until} press cross; ticks 30"));
    assert!(on(&states), "{tag}: the notice is on the first start");
    assert_ne!(
        states.last().unwrap()["frontend"],
        notice,
        "{tag}: cross leaves it"
    );
    assert!(
        !profile.settings().contains("save-notice:"),
        "{tag}: OK is not remembered"
    );

    // The pointer's and the arrows' answer is kept.
    let states = profile.drive(
        image,
        true,
        &format!("{until} press right; press cross; ticks 30"),
    );
    assert!(on(&states), "{tag}: OK leaves it shown next start");
    assert!(
        profile.settings().contains("save-notice:"),
        "{tag}: DON'T SHOW AGAIN is written: {}",
        profile.settings()
    );

    let states = profile.drive(image, true, &format!("{before} ticks 600"));
    assert!(!on(&states), "{tag}: the notice is not shown again");
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn pulses_save_notice_is_remembered() {
    let Some(image) = pulse() else { return };
    the_save_notice_is_remembered(
        "pulse-save",
        &image,
        "RemoveMemoryStickWarning",
        "until frontend=LogoFMV within 600; press start; until frontend=\"Language Selection\" \
         within 600; press cross; until frontend=\"Show Logo\" within 600; press start;",
    );
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_playstation_2s_save_notice_comes_first_and_is_remembered() {
    let Some(image) = oag_testdata::image("pulse-ps2-eu.chd") else {
        return;
    };
    the_save_notice_is_remembered("pulse-ps2-save", &image, "RemoveMemoryStickWarning", "");
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn pures_save_notice_is_remembered() {
    let Some(image) = pure() else { return };
    the_save_notice_is_remembered(
        "pure-save",
        &image,
        "MemoryStickWarning",
        // The picker is only on the first start; later ones open on the cards.
        "ticks 30; press cross;",
    );
}
