//! [`oag_raceplay::sound::load_race_sounds`], what a port without a view loads, gives the banks
//! and circuit emitters the desktop race loads.
//!
//! **`#[ignore]`d and never run in CI**: it needs a disc image.

use oag_raceplay as race;
use oag_raceplay::sound::{SoundRequest, load_race_sounds};

const TRACK: &str = r"Data\Environments\16_Track\track.vex";

#[test]
#[ignore = "needs a disc image"]
fn a_port_loads_the_sounds_the_desktop_race_loads() {
    let Some(path) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let source = path.display().to_string();
    let loaded = race::load(&race::Options {
        source: source.clone(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        track: Some(TRACK.to_string()),
        ..race::Options::default()
    })
    .expect("loading the race");
    let desktop = race::Race::start(loaded.setup, loaded.view, loaded.modules);

    let opened = oag_source::title::open_source(&source, Vec::new(), Vec::new())
        .expect("opening the source");
    let mut archives = opened.archives;
    let blob = archives.read_name(TRACK).expect("the circuit reads");
    let mut report = Vec::new();
    let port = load_race_sounds(
        &mut archives,
        &SoundRequest {
            title: opened.title,
            mode: oag_race::Mode::SingleRace,
            track: TRACK,
            emitters: oag_sound::sfx::TrackEmitters::parse(TRACK, &blob),
            slot_teams: desktop.core.slot_teams(),
            language: None,
        },
        &mut report,
    );

    assert!(!port.banks.is_empty(), "no cue loaded: {report:#?}");
    assert_eq!(port.banks.report, desktop.sounds().report);
    assert_eq!(port.announcer.report, desktop.announcer().report);
    let emitters = desktop.track_emitters();
    assert!(!port.emitters.omni.is_empty());
    assert_eq!(port.emitters.omni.len(), emitters.omni.len());
    assert_eq!(port.emitters.directional.len(), emitters.directional.len());
    assert_eq!(port.emitters.report, emitters.report);
}
