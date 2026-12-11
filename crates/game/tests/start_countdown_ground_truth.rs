//! A start with no gantry counts down on the HUD, and one with a gantry does not
//! (`docs/rendering/start-gantry.md`, "A start with no gantry").
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this project
//! does not ship; run it with `just test-data`.
//!
//! The cases below capture tick 150 and read the line `race_capture` logs for what
//! it drew, so the gantry is the real scene's answer. [`pictures`] draws the
//! disc's own models and measures them against the original.

use std::path::Path;
use std::process::Command;

const PULSE: &str = "data/images/pulse-psp-eu.chd";
const PURE: &str = "data/images/pure-psp-eu.chd";

/// What the capture of a race on `source` says it drew over the HUD at tick 150.
fn drawn(case: &str, source: &Path, extra: &[&std::ffi::OsStr]) -> String {
    capture(case, source, 150, extra).0
}

/// The log line and the 480x272 RGB pixels of a capture at `ticks`.
fn capture(
    case: &str,
    source: &Path,
    ticks: u64,
    extra: &[&std::ffi::OsStr],
) -> (String, Vec<[u8; 3]>) {
    let scratch = oag_testdata::scratch::dir(case);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = Command::new(env!("CARGO_BIN_EXE_oag-game"))
        .current_dir(root)
        .arg(source)
        .args(["--race", "--no-audio", "--no-soundtrack", "--no-effects"])
        .args(["--size", "480x272", "--ticks", &ticks.to_string()])
        .args(extra)
        .arg("--screenshot")
        .arg(scratch.path().join("start.png"))
        .env("RUST_LOG", "oag_game=debug")
        .env("XDG_CONFIG_HOME", scratch.path().join("config"))
        .env("XDG_STATE_HOME", scratch.path().join("state"))
        .env("XDG_DATA_HOME", scratch.path().join("data"))
        .output()
        .expect("running oag-game");
    let log = String::from_utf8_lossy(&output.stderr).into_owned()
        + &String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{case}: oag-game failed\n{log}");
    let line = log
        .lines()
        .find_map(|line| line.split_once(&format!("start countdown at tick {ticks}: ")))
        .unwrap_or_else(|| panic!("{case}: no countdown line\n{log}"));
    let file = std::fs::File::open(scratch.path().join("start.png")).expect("the PNG");
    let mut reader = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .expect("a PNG");
    let mut bytes = vec![0; reader.output_buffer_size().expect("a buffer size")];
    let info = reader.next_frame(&mut bytes).expect("a frame");
    assert_eq!((info.width, info.height), (480, 272));
    let channels = info.color_type.samples();
    let pixels = bytes[..info.buffer_size()]
        .chunks(channels)
        .map(|p| [p[0], p[1], p[2]])
        .collect();
    (line.1.trim().to_string(), pixels)
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd and a GPU adapter"]
fn a_circuit_with_a_gantry_has_no_hud_countdown() {
    let Some(pulse) = oag_testdata::image(PULSE) else {
        return;
    };
    assert_eq!(
        drawn("start-gantry", &pulse, &[]),
        "digits false, ring false, drawn false, text None, gantry true"
    );
}

#[test]
#[ignore = "needs the Pulse and Pure images in data/images/ and a GPU adapter"]
fn a_pulse_craft_on_a_pure_circuit_gets_pulses_countdown_art() {
    let (Some(pulse), Some(pure)) = (oag_testdata::image(PULSE), oag_testdata::image(PURE)) else {
        return;
    };
    assert_eq!(
        drawn(
            "start-cross",
            &pure,
            &["--craft-source".as_ref(), pulse.as_os_str()]
        ),
        "digits true, ring true, drawn true, text None, gantry false"
    );
}

#[test]
#[ignore = "needs data/images/pure-psp-eu.chd and a GPU adapter"]
fn a_pure_race_shows_ready_over_its_rings() {
    let Some(pure) = oag_testdata::image(PURE) else {
        return;
    };
    assert_eq!(
        drawn("start-pure", &pure, &[]),
        "digits false, ring true, drawn true, text Some(\"Ready...\"), gantry false"
    );
}

/// Pure's rings are `<Mode3D FirstPass>`: under the HUD's own text, so the white
/// of `Ready...` stays white where an arc crosses it (795 pure white pixels in the
/// word's box with the rings over it, 932 under).
#[test]
#[ignore = "needs data/images/pure-psp-eu.chd and a GPU adapter"]
fn pures_rings_go_under_the_word() {
    let Some(pure) = oag_testdata::image(PURE) else {
        return;
    };
    let (_, pixels) = capture(
        "start-order",
        &pure,
        130,
        &["--mode".as_ref(), "time_trial".as_ref()],
    );
    let white = (85..115)
        .flat_map(|y| (150..330).map(move |x| y * 480 + x))
        .filter(|&at| pixels[at].iter().all(|&c| c > 250))
        .count();
    assert!(white > 870, "{white} white pixels in the word");
}

/// Each view of a split has its own rings, as it has its own word.
#[test]
#[ignore = "needs data/images/pure-psp-eu.chd and a GPU adapter"]
fn a_split_start_has_rings_in_both_views() {
    let Some(pure) = oag_testdata::image(PURE) else {
        return;
    };
    let (_, pixels) = capture(
        "start-split",
        &pure,
        150,
        &[
            "--mode".as_ref(),
            "single_race".as_ref(),
            "--players".as_ref(),
            "2".as_ref(),
        ],
    );
    let blue = |rows: std::ops::Range<usize>| {
        pixels[rows.start * 480..rows.end * 480]
            .iter()
            .filter(|[r, g, b]| *r < 60 && *b > 150 && u16::from(*b) > u16::from(*g) + 40)
            .count()
    };
    let (top, bottom) = (blue(0..136), blue(136..272));
    assert!(
        top > 500 && bottom > 500,
        "ring pixels: {top} in the top view, {bottom} in the bottom"
    );
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd, the mod examples and a GPU adapter"]
fn a_custom_track_gets_the_hud_countdown() {
    let Some(pulse) = oag_testdata::image(PULSE) else {
        return;
    };
    assert_eq!(
        drawn(
            "start-custom",
            &pulse,
            &[
                "--track-file".as_ref(),
                "assets/mods/examples/hillside/tracks/hillside.track.toml".as_ref()
            ]
        ),
        "digits true, ring true, drawn true, text None, gantry false"
    );
}

mod pictures;
