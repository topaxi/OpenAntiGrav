//! Pulse's and Pure's stereo eye law is HD 02.51's carried over by the chase camera's distance,
//! so the screen's depth falls at the same place relative to the craft
//! (`docs/rendering/stereo.md`, "Pulse and Pure").
//!
//! **`#[ignore]`d and never run in CI.** It needs the discs in `data/images/`.

use oag_display::display::Fov;
use oag_raceplay::{self as race, stereo};
use oag_title::{Looks, StereoLaw};

/// Where the two eyes agree (`m00 * A / B` ahead of the camera) as a share of the distance to
/// the craft the chase camera follows, past the countdown.
fn convergence_over_craft(image: &str, law: StereoLaw) -> Option<(f32, f32)> {
    let path = oag_testdata::image(image)?;
    let loaded = race::load(&race::Options {
        source: path.display().to_string(),
        class: "VENOM".to_string(),
        no_effects: true,
        ..race::Options::default()
    })
    .unwrap_or_else(|e| panic!("loading {image}: {e:#}"));
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    for _ in 0..oag_race::COUNTDOWN_TICKS + 30 {
        race.tick(&oag_gameplay::PlayerInputs::none());
    }
    let view = race.view_state();
    let craft = view
        .view(&race.core)
        .transform_point3(race.core.sim.world.ships[0].physics.body.position);
    let m00 = view
        .projection(&race.core, 16.0 / 9.0, 5000.0, Fov::AUTHORED)
        .x_axis
        .x;
    let pair = stereo::pair(law.race, stereo::Strength::default());
    eprintln!("{image}: craft {} m00 {m00}", -craft.z);
    Some((m00 * pair.a / pair.b / -craft.z, 2.0 * pair.b * 640.0))
}

fn law(looks: &Looks) -> StereoLaw {
    looks.stereo.expect("an eye law")
}

#[test]
#[ignore = "needs disc images in data/images/"]
fn each_title_without_3d_converges_where_hds_does_and_no_wider() {
    let Some((hd, hd_far)) = convergence_over_craft(
        "data/images/hdfury-ps3-eu-dec.iso",
        law(oag_hd::effects::LOOKS),
    ) else {
        return;
    };
    for (image, looks) in [
        ("data/images/pulse-psp-eu.chd", oag_pulse::effects::LOOKS),
        ("data/images/pulse-ps2-eu.chd", oag_pulse::effects::LOOKS),
        ("data/images/pure-psp-eu.chd", oag_pure::effects::LOOKS),
        ("data/extracted/vita/PCSF00007", oag_2048::TITLE.looks),
        ("data/images/omega-ps4-eu.pkg", oag_omega::TITLE.looks),
    ] {
        let Some((share, far)) = convergence_over_craft(image, law(looks)) else {
            continue;
        };
        assert!(
            (share / hd - 1.0).abs() < 0.02,
            "{image}: converges at {share} of the craft's distance, HD at {hd}"
        );
        assert!(far <= hd_far + 0.01, "{image}: far disparity {far} of 1280");
    }
}
