//! A packed hull carries its extra pass.

use std::process::Command;

use oag_console_pack as pack;

/// Red if `--shine` leaves a Pulse hull with no environment-mapped draw, which the port then
/// draws nothing for.
#[test]
#[ignore = "needs a Wipeout Pulse disc image in data/images/"]
fn a_pulse_hull_packs_its_extra_pass_as_environment_draws() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let dir = oag_testdata::scratch::dir("pulse-shine");
    let out = dir.path().join("ship.pack");
    let done = Command::new(env!("CARGO_BIN_EXE_n3ds-packer"))
        .arg(format!("{}:PSP_GAME/USRDIR/Data.wad", image.display()))
        .arg(r"Data\Ships\Assegai\Ship.vex")
        .arg(&out)
        .args(["--hull", "--shine"])
        .status()
        .expect("packer runs");
    assert!(done.success(), "{done}");

    let bytes = std::fs::read(&out).expect("the pack");
    let built = pack::read(&bytes).expect("the pack reads");
    let glossy = built
        .draws
        .iter()
        .filter(|d| built.materials[usize::from(d.material)].surface == pack::Surface::Environment)
        .count();
    assert!(glossy > 0, "no environment draw in the hull");
}
