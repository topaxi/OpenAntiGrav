//! What a loaded race's cockpit camera carries on each title's own disc.
//!
//! **The disc-backed tests are `#[ignore]`d and never run in CI.**
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --run-ignored all \
//!     -E 'test(/^cockpit_camera_ground_truth::/)'
//! ```
//!
//! The laws are `docs/ghidra/functions/psp-pulse-usa/camera.md`, "The tilt is applied twice, and
//! the look-around offset": which titles bob the cockpit's aim and tilt it twice, and which roll
//! it by a compiled-in `0.5` of the lean.

use oag_raceplay as race;

/// The loaded cockpit of a race on `source`: the lean literal or the file's `headtilt`, whether
/// the second tilt lands, and whether the aim bobs.
fn cockpit(source: &str) -> Option<(Option<f32>, bool, bool)> {
    let path = oag_testdata::image(source)?;
    let loaded = race::load(&race::Options {
        source: path.display().to_string(),
        class: "VENOM".to_string(),
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading a race");
    let cockpit = loaded.view.internal;
    Some((
        cockpit.headtilt,
        cockpit.up_through_transpose,
        cockpit.aim_bob,
    ))
}

/// Pulse on the PSP and Pure tilt twice and bob; both author their own `headtilt`.
fn twice_and_bobbing(source: &str) {
    if let Some((headtilt, twice, bob)) = cockpit(source) {
        assert!(headtilt.is_some_and(|tilt| tilt > 0.0), "{headtilt:?}");
        assert!(twice && bob, "twice {twice} bob {bob}");
    }
}

/// HD and its relatives roll by the literal, once, with a steady aim.
fn the_literal_alone(source: &str) {
    if let Some(cockpit) = cockpit(source) {
        assert_eq!(cockpit, (Some(0.5), false, false));
    }
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_pulse_psp_cockpit_tilts_twice_and_bobs() {
    twice_and_bobbing("data/images/pulse-psp-eu.chd");
}

#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn a_pure_cockpit_tilts_twice_and_bobs() {
    twice_and_bobbing("data/images/pure-psp-eu.chd");
}

/// The PS2 inverts its basis properly: one tilt, the bob all the same.
#[test]
#[ignore = "needs data/images/pulse-ps2-eu.chd"]
fn a_pulse_ps2_cockpit_tilts_once_and_bobs() {
    if let Some((headtilt, twice, bob)) = cockpit("data/images/pulse-ps2-eu.chd") {
        assert!(headtilt.is_some(), "{headtilt:?}");
        assert!(!twice && bob, "twice {twice} bob {bob}");
    }
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn an_hd_cockpit_rolls_by_half_the_lean() {
    the_literal_alone("data/images/hdfury-ps3-eu-dec.iso");
}

#[test]
#[ignore = "needs data/images/omega-ps4-eu.pkg"]
fn an_omega_cockpit_rolls_by_half_the_lean() {
    the_literal_alone("data/images/omega-ps4-eu.pkg");
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007/base"]
fn a_2048_cockpit_rolls_by_half_the_lean() {
    the_literal_alone("data/extracted/vita/PCSF00007/base");
}
