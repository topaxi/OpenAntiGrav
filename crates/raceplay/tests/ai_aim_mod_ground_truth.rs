//! A mod's `[ai-aim]` on a real Pulse disc: the race's layers carry it to the tuning every
//! level of our driver degrades from, the field's tuning is that level of it, and a campaign
//! cell's skill scale degrades from it too (`docs/tools/mods.md`, "AI aim").

use oag_raceplay as race;
use oag_source::layers::{EnabledMod, Layering};
use oag_tables::weapons::Weapon;
use oag_tables::weapons::aim::{AimField, AimPatch};

const PULL: f32 = 0.5;

/// A race's layers with one mod on that sets our driver's Rocket `pull`.
fn layering() -> Layering {
    Layering {
        enabled: vec![EnabledMod {
            id: "test.aim".to_string(),
            version: "1.0.0".to_string(),
            titles: vec!["wipeout-pulse".to_string()],
            only_platform: None,
            network: true,
            weapon_stats: Vec::new(),
            ai_aim: vec![AimPatch::new(Weapon::Rocket, AimField::Pull, PULL).unwrap()],
            effects: Vec::new(),
        }],
        ..Layering::none()
    }
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_mods_aim_reaches_the_field_through_the_level() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
        return;
    };
    let level = oag_ai::Difficulty::Skilled;
    let loaded = race::load_sim(&race::Options {
        no_effects: true,
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        seed: Some(1),
        difficulty: level,
        race_layering: Some(layering()),
        ..race::Options::default()
    })
    .expect("loading the race");
    assert!(
        loaded
            .report
            .iter()
            .any(|line| line == "ai aim: test.aim sets rocket.pull = 0.5"),
        "the load did not report the value: {:?}",
        loaded.report
    );
    let defaults = oag_ai::Tuning::default();
    let measured = loaded.setup.ai_measured;
    assert_eq!(
        measured.aim.rocket.pull, PULL,
        "the mod's value missed the base"
    );
    assert_eq!(
        oag_ai::Tuning {
            aim: defaults.aim,
            ..measured
        },
        defaults,
        "the mod moved something besides the aim"
    );
    assert_eq!(measured.aim.cannon, defaults.aim.cannon);
    let mut race = race::Race::start(
        loaded.setup,
        race::ViewSetup::headless(),
        race::extensions::Prepared::default(),
    );
    assert_eq!(race.core.sim.ai_measured(), measured);
    let skill = level.aim_skill(oag_ai::Unguided::Rocket).pull;
    assert_eq!(race.core.sim.ai_tuning().aim.rocket.pull, PULL * skill);
    race.core.sim.apply_campaign_skill(1.5);
    assert_eq!(
        race.core.sim.ai_tuning(),
        oag_ai::Difficulty::tune_at_scale(1.5, &measured),
        "a campaign cell's skill scale degraded from the defaults, not the mod's base"
    );
}
