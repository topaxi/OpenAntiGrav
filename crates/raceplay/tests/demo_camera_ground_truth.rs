//! An attract demo's camera moves between craft, on a title whose circuits author stations for
//! the spectator director (Pulse PSP) and on one whose do not (HD).
//!
//! **`#[ignore]`d and never run in CI.** It needs the disc images under `data/images/`.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --run-ignored all \
//!     demo_camera_ground_truth
//! ```

use oag_gameplay::PlayerInputs;
use oag_raceplay as race;

/// Seconds a demo may take to have shown three craft: the title's full demo length.
const SECONDS: u64 = 120;

/// Every craft the demo's picture followed, in order of first sight, over `SECONDS` of race time
/// or until `want` are seen. A craft that was not racing when followed is reported at once.
fn followed(
    image: &str,
    title: &oag_title::Title,
    want: usize,
    director: bool,
) -> Option<Vec<usize>> {
    let image = oag_testdata::image(image)?;
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        mode: oag_race::Mode::SingleRace,
        seed: Some(3),
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the race");
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    race.fly_as_demo(&title.demo);
    let mut seen: Vec<usize> = Vec::new();
    while race.core.sim.world.tick < oag_race::COUNTDOWN_TICKS + SECONDS * 60 && seen.len() < want {
        race.tick(&PlayerInputs::none());
        assert_eq!(
            race.spectator_mode().is_some(),
            director,
            "the spectator director's presence"
        );
        let Some(slot) = race.demo_camera_craft() else {
            continue;
        };
        if !seen.contains(&slot) {
            seen.push(slot);
        }
    }
    Some(seen)
}

#[test]
#[ignore = "needs a disc image under data/images/"]
fn pulse_psps_demo_camera_cuts_between_at_least_three_craft() {
    let Some(seen) = followed("data/images/pulse-psp-usa.chd", oag_pulse::TITLE, 3, true) else {
        return;
    };
    assert!(
        seen.len() >= 3,
        "the spectator director followed only {seen:?}"
    );
}

#[test]
#[ignore = "needs a disc image under data/images/"]
fn hds_demo_camera_cycles_the_chase_camera_through_at_least_three_craft() {
    let Some(seen) = followed("data/images/hdfury-ps3-eu-dec.iso", oag_hd::TITLE, 3, false) else {
        return;
    };
    assert!(seen.len() >= 3, "the chase camera followed only {seen:?}");
}
