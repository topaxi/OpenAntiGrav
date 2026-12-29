//! A picked Concept or Zone hull raises its own boost plume, on every craft of the field.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content
//! (`docs/architecture/adr/0006-no-copyrighted-content.md`).
//!
//! `ExhaustFlare_Init` formats the `FE_TeamModel` registry value into `%s\%sboost.vex`
//! (`docs/ghidra/functions/psp-pulse-usa/exhaust.md`, "The plume follows the picked hull").

use oag_livery::entry::own_craft;
use oag_race::Mode;

const TEAMS: [&str; 8] = [
    "AG_Systems",
    "Assegai",
    "EGX",
    "Feisar",
    "Goteki",
    "Piranha",
    "Qirex",
    "Triakis",
];

#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn each_picked_hull_loads_its_own_boost_plume_and_the_others_keep_the_ships() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
        return;
    };
    let mut archives =
        oag_pulse::open(&image.display().to_string()).expect("opening the PSP archives");
    let paths = oag_pulse::race::DEFAULTS.ships();
    for team in TEAMS {
        let mut first = |model, mode| {
            paths
                .boost_entry_names(team, own_craft(paths, mode), model)
                .into_iter()
                .find(|name| archives.read_name(name).is_ok())
                .unwrap_or_else(|| panic!("{team} {model:?}: no plume at all"))
        };
        let in_dir = |file: &str| format!(r"Data\Ships\{team}\{file}.vex");
        for model in [None, Some("ship")] {
            assert_eq!(first(model, Mode::TimeTrial), in_dir("shipboost"));
        }
        assert_eq!(first(Some("extra"), Mode::TimeTrial), in_dir("extraboost"));
        assert_eq!(
            first(Some("zone01"), Mode::TimeTrial),
            in_dir("zone01boost")
        );
        assert_eq!(first(Some("extra"), Mode::Zone), in_dir("Zoneboost"));
    }
}
