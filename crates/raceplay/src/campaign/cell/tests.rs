use super::*;
use oag_tables::race_campaign::Mode;

fn cell() -> Cell {
    Cell {
        name: "grid0_0_0".into(),
        track: Some("t".into()),
        mode: Mode::Race,
        class: "Venom".into(),
        weapons: true,
        damage: true,
        locked: None,
        status: None,
        ai_count: Some(7),
        skill: None,
        skill_easy: None,
        skill_hard: None,
        laps: Some(5),
        ship: None,
        ship_choice: Some(true),
        gold: 1,
        silver: 2,
        bronze: 3,
        tournament_tracks: Vec::new(),
        difficulty_targets: None,
        nitro_elimination_targets: None,
    }
}

#[test]
fn a_cell_writes_over_what_the_last_race_left() {
    let plan = super::super::launch::plan_cell_for(&cell(), "VENOM", &[], |_, id| {
        Some(format!("{id}.vex"))
    })
    .expect("plans");
    let mut options = Options {
        weapons_override: Some(false),
        eliminator_kill_target: Some(9),
        zone_battle_target: Some(4),
        no_driver_for_class: true,
        ..Options::default()
    };
    apply_cell(&mut options, &cell(), &plan, Some(Difficulty::Hard));
    assert_eq!(options.track.as_deref(), Some("t.vex"));
    assert_eq!(options.mode, oag_race::Mode::SingleRace);
    assert_eq!(options.class, "Venom");
    assert_eq!(options.laps_override, Some(5));
    assert_eq!(options.weapons_override, None);
    assert_eq!(options.eliminator_kill_target, None);
    assert_eq!(options.zone_battle_target, None);
    assert!(!options.no_driver_for_class);
}

#[test]
fn the_rung_is_the_originals_skill_level() {
    assert_eq!(campaign_level(None, Some(Difficulty::Easy)), 0);
    assert_eq!(campaign_level(None, None), 1);
    assert_eq!(campaign_level(None, Some(Difficulty::Hard)), 2);
    assert_eq!(campaign_level(Some(0), Some(Difficulty::Hard)), 0);
    assert_eq!(
        campaign_skill_level(false, None, Some(Difficulty::Hard)),
        None
    );
}
