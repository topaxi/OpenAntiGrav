//! 2048's Zone speed-class step: the line and the one-shot
//! `GameModeZoneRace_Update` posts
//! (`docs/ghidra/functions/vita-2048-eu-v104/gearbox.md`, "The Zone pair").
//!
//! **`#[ignore]`d and never run in CI**: it needs the extracted Vita package.
//! Setting 2048's `zone_class_announcer` back to `None` turns it red.

use oag_core::Rng;
use oag_gameplay::PlayerInputs;
use oag_raceplay as race;

const SOURCE: &str = "data/extracted/vita/PCSF00007";

/// The stage of the zone-2 step, `Z_C_Class`.
const C_CLASS_STAGE: u32 = 2;

#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn a_2048_zone_class_step_posts_the_line_and_the_one_shot() {
    let Some(source) = oag_testdata::exact(SOURCE) else {
        return;
    };
    let loaded = race::load(&race::Options {
        source: source.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::Zone,
        seed: Some(1),
        ..race::Options::default()
    })
    .expect("loading the zone race");

    let announcer = loaded.view.class_announcer.clone();
    let report = loaded.report.clone();
    let mut zone = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    // Zone 2 is 20 s after GO.
    let limit = oag_race::COUNTDOWN_TICKS + 60 * 25;
    let posted = (0..limit)
        .find_map(|_| {
            zone.tick(&PlayerInputs::none());
            let posted = zone.core.sim.drain_class_announcements();
            (!posted.is_empty()).then_some(posted)
        })
        .expect("no class step was posted by zone 2");
    assert_eq!(posted, [C_CLASS_STAGE], "the tick's posted steps");
    assert_eq!(zone.core.sim.world.race[0].zone, 2);

    let mut rng = Rng::new(3);
    for stage in 2..=16 {
        let line = announcer
            .line_voices(stage, &mut rng)
            .unwrap_or_else(|| panic!("no line for stage {stage}: {report:#?}"));
        assert!(!line.is_empty(), "stage {stage}");
    }
    // The same two voices the countdown's post of this cue keys
    // (`vita_2048_countdown_ground_truth`).
    let tone = announcer
        .tone_voices(&mut rng)
        .unwrap_or_else(|| panic!("no Ship_Gear_up_PirProto: {report:#?}"));
    let voices: Vec<(i32, f64)> = tone.iter().map(|v| (v.angle, v.delay)).collect();
    assert_eq!(voices, [(90, 0.0), (270, 0.0)]);
    let played = |name: &str| report.iter().any(|l| l.contains(name));
    assert!(played("Z_C_Class (stage 2)"), "{report:#?}");
    assert!(played("Z_MX (stage 16)"), "{report:#?}");
}
