//! A converted Pure circuit carries its own shadows, and a Pulse one is left alone.

use std::process::Command;

/// What the converter says of `track` out of `image`.
fn converted(image: &std::path::Path, track: &str, label: &str) -> String {
    let out = oag_testdata::scratch::dir(label);
    let done = Command::new(env!("CARGO_BIN_EXE_n3ds-packer"))
        .arg(format!("{}:PSP_GAME/USRDIR/Data.wad", image.display()))
        .arg(track)
        .arg(out.path().join("circuit.pack"))
        .output()
        .expect("the packer runs");
    assert!(
        done.status.success(),
        "{}",
        String::from_utf8_lossy(&done.stderr)
    );
    String::from_utf8_lossy(&done.stdout).into_owned()
}

/// Red if the packer stops darkening the circuit.
#[test]
#[ignore = "needs a Wipeout Pure disc image in data/images/"]
fn a_pure_circuits_pack_is_darkened() {
    let Some(image) = oag_testdata::image("pure-psp-eu.chd") else {
        return;
    };
    let said = converted(
        &image,
        r"Data\Environments\12_Sol_2\track.vex",
        "pure-shadows",
    );
    assert!(said.contains("circuit shadows:"), "{said}");
    assert!(said.contains("darkened 5490 triangle(s)"), "{said}");
}

#[test]
#[ignore = "needs a Wipeout Pulse disc image in data/images/"]
fn a_pulse_circuits_pack_is_not() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let said = converted(
        &image,
        r"Data\Environments\16_Track\track.vex",
        "pulse-shadows",
    );
    assert!(!said.contains("circuit shadows:"), "{said}");
}
