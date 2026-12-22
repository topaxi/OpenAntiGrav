//! What a completed Detonator lap pays: `GamePlayValues.xml`'s `EnergyRechargePerStage`, and
//! `1000` points for a clean one (`docs/ghidra/functions/ps3-hdfury-eu/detonator-mode.md`,
//! "What a completed lap pays").
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this project does not
//! ship. 2048's and Omega's Detonator tests call [`assert_a_lap_pays`] on their own load.

use oag_gameplay::PlayerInputs;
use oag_raceplay as race;

/// The energy the craft is held at, under capacity, so a recharge is a visible step.
const LOW: f32 = 50.0;

/// Flies two laps on the autopilot with the field swept clear, the first clean and the second
/// spoiled, and reads what each crossing paid. `pays` is whether the title runs the rewards.
pub(crate) fn assert_a_lap_pays(loaded: &race::Loaded, pays: bool) {
    let mut race = race::Race::start(
        loaded.setup.clone(),
        loaded.view.clone(),
        loaded.modules.clone(),
    );
    race.core.sim.set_autopilot(true);
    let mut paid = Vec::new();
    for _ in 0..60 * 60 * 4 {
        let lap = race.core.sim.world.race[0].laps_completed();
        let score = race.core.sim.world.detonator.cannon.score;
        race.core.sim.world.detonator.live_mines = 0;
        race.core.sim.world.ships[0].physics.shield = LOW;
        race.core.sim.world.race[0].lap_dirty = paid.len() == 1;
        race.tick(&PlayerInputs::none());
        if race.core.sim.world.race[0].laps_completed() > lap {
            paid.push((
                race.core.sim.world.ships[0].physics.shield - LOW,
                race.core.sim.world.detonator.cannon.score - score,
            ));
            if paid.len() == 2 {
                break;
            }
        }
    }
    // The disc authors `10`.
    let expected = if pays {
        vec![(10.0, 1000), (10.0, 0)]
    } else {
        vec![(0.0, 0), (0.0, 0)]
    };
    assert_eq!(
        paid, expected,
        "(energy, score) at each of the two crossings"
    );
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn an_hd_detonator_lap_gives_back_energy_and_a_clean_one_scores() {
    let Some(path) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let loaded = race::load(&race::Options {
        no_effects: true,
        source: path.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::Detonator,
        ..race::Options::default()
    })
    .expect("loading an HD Detonator race");
    assert_a_lap_pays(&loaded, true);
}
