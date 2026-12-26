//! `--weather-off`, `--weather-mist` and `--weather-lens-dry` reach the frame a capture draws, and a capture
//! without them is what it was.

use std::path::Path;
use std::process::Command;

fn capture(image: &Path, scratch: &Path, name: &str, extra: &[&str]) -> Vec<u8> {
    let png = scratch.join(format!("{name}.png"));
    let status = Command::new(env!("CARGO_BIN_EXE_oag-game"))
        .arg(image)
        .args([
            "--race",
            "--no-audio",
            "--no-soundtrack",
            "--mode",
            "time_trial",
            "--class",
            "venom",
        ])
        // Fort Gale White: it authors rain, drops on the lens and the mist, and its start is open.
        .args(["--track", r"Data\Environments\14_Track\track_reversed.vex"])
        .args(["--ticks", "120", "--size", "480x272"])
        .args(extra)
        .arg("--screenshot")
        .arg(&png)
        .env("XDG_CONFIG_HOME", scratch.join("config"))
        .env("XDG_DATA_HOME", scratch.join("data"))
        .env("XDG_STATE_HOME", scratch.join("state"))
        .status()
        .expect("running oag-game");
    assert!(status.success());
    // The pixels alone: the PNG's text chunk carries the flags, so its bytes differ by itself.
    let png = std::fs::read(&png).expect("the screenshot");
    oag_texture::replacer::decode_png(&png)
        .expect("a PNG")
        .rgba
}

#[test]
#[ignore = "needs a Pulse disc image in data/images/"]
fn a_weather_flag_changes_the_frame_and_its_absence_does_not() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("weather-pin");
    let shot = |name: &str, extra: &[&str]| capture(&image, &scratch, name, extra);
    let plain = shot("plain", &[]);
    assert!(plain == shot("again", &[]), "a capture is repeatable");
    let off = shot("off", &["--weather-off"]);
    let dry = shot("dry", &["--weather-lens-dry"]);
    let mist = shot(
        "mist",
        &[
            "--weather-mist",
            "0.3,0.25,0,0,0,0,0.3,0.6,0.75,0,0,0,0,0.6,0.3",
        ],
    );
    assert!(off != plain, "--weather-off");
    assert!(dry != plain && dry != off, "--weather-lens-dry");
    assert!(mist != plain, "--weather-mist");
}
