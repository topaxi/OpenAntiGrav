//! A race loads and runs from Wipeout: Omega Collection's base package with no
//! patch, and its loader report says what the base lacks
//! (`docs/formats/omega-status.md`, "The base package alone").
//!
//! **`#[ignore]`d and never run in CI**: needs `data/extracted/ps4/omega-eu`.

use oag_raceplay as race;

/// The simulation half only: the picture's half reads the same archives, and the
/// report line is added here.
#[test]
#[ignore = "needs data/extracted/ps4/omega-eu"]
fn a_race_runs_from_the_base_package_alone_and_its_report_says_so() {
    let Some(base) = oag_testdata::exact("data/extracted/ps4/omega-eu") else {
        return;
    };
    let loaded = race::load_sim(&race::Options {
        source: base.display().to_string(),
        ..race::Options::default()
    })
    .unwrap_or_else(|e| panic!("loading the base alone: {e:#}"));
    let said = |needle: &str| loaded.report.iter().any(|line| line.contains(needle));
    assert!(said("uroot/data00.psarc"), "{:#?}", loaded.report);
    let gap = loaded
        .report
        .iter()
        .find(|line| line.starts_with("base package alone"))
        .unwrap_or_else(|| panic!("no line says what is missing: {:#?}", loaded.report));
    assert!(race::loader_log::is_absence(gap), "{gap} is not warned");

    let mut race = race::Race::start(loaded.setup, race::ViewSetup::headless(), loaded.modules);
    race.core.sim.set_autopilot(true);
    let start = race.core.sim.world.ships[0].physics.body.position;
    for _ in 0..900 {
        race.tick_sim_only(&oag_gameplay::PlayerInputs::none());
    }
    let moved = (race.core.sim.world.ships[0].physics.body.position - start).length();
    assert!(moved > 100.0, "the craft moved {moved} units in 15 s");
}
