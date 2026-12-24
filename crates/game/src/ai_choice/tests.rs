use super::*;
use oag_ai::Difficulty;
use oag_raceplay::ai_driver::driver_choices;

fn event(level: usize) -> EventAi {
    EventAi {
        skill_scale: 0.5,
        pad_tracking: 0.25,
        weapon_avoidance: 0.75,
        level,
    }
}

#[test]
fn the_default_is_the_original_driver() {
    assert_eq!(AiChoice::default(), AiChoice::Unset);
    assert_eq!(
        decide(
            AiChoice::default(),
            true,
            1,
            Source::Free(Difficulty::Elite)
        ),
        Decision::Original {
            skill: None,
            level: 1,
            event: None
        }
    );
}

#[test]
fn ours_overrides_every_source() {
    for source in [
        Source::Campaign {
            skill: Some(1.0),
            level: 2,
        },
        Source::Event2048(Some(event(1))),
        Source::Free(Difficulty::Ace),
    ] {
        assert_eq!(
            decide(AiChoice::Ours, true, 1, source),
            Decision::Ours(Reason::Flag)
        );
    }
}

#[test]
fn no_opponents_keeps_ours() {
    assert_eq!(
        decide(
            AiChoice::Original,
            false,
            1,
            Source::Free(Difficulty::Elite)
        ),
        Decision::Ours(Reason::NoOpponents)
    );
}

#[test]
fn a_campaign_cell_keeps_its_own_skill_and_rung() {
    assert_eq!(
        decide(
            AiChoice::Original,
            true,
            1,
            Source::Campaign {
                skill: Some(0.4),
                level: 2
            }
        ),
        Decision::Original {
            skill: Some(0.4),
            level: 2,
            event: None
        }
    );
}

#[test]
fn a_2048_event_carries_its_two_skills_and_elimination_keeps_ours() {
    assert_eq!(
        decide(
            AiChoice::Original,
            true,
            1,
            Source::Event2048(Some(event(2)))
        ),
        Decision::Original {
            skill: Some(0.5),
            level: 2,
            event: Some((0.25, 0.75))
        }
    );
    assert_eq!(
        decide(AiChoice::Original, true, 1, Source::Event2048(None)),
        Decision::Ours(Reason::EventWithoutAi)
    );
}

#[test]
fn several_humans_keep_ours() {
    assert_eq!(
        decide(AiChoice::Original, true, 2, Source::Free(Difficulty::Elite)),
        Decision::Ours(Reason::MultipleHumans)
    );
    assert_eq!(
        decide(AiChoice::Original, true, 1, Source::Free(Difficulty::Elite)),
        Decision::Original {
            skill: None,
            level: 1,
            event: None
        }
    );
}

#[test]
fn the_prototypes_row_is_offered_only_where_one_could_fly() {
    let offered = |title, team, mode, ours| prototype_choices(title, team, mode, ours).len();
    let racebox = oag_race::Mode::SingleRace;
    assert_eq!(offered(oag_2048::TITLE, "Feisar2048", racebox, true), 2);
    assert_eq!(offered(oag_omega::TITLE, "feisar2048", racebox, true), 0);
    assert_eq!(offered(oag_2048::TITLE, "Feisar2048", racebox, false), 0);
    assert_eq!(offered(oag_2048::TITLE, "Feisar", racebox, true), 0);
    assert_eq!(offered(oag_omega::TITLE, "Feisar", racebox, true), 0);
    let trial = oag_race::Mode::TimeTrial;
    assert_eq!(offered(oag_2048::TITLE, "Feisar2048", trial, true), 0);
    assert_eq!(offered(oag_pulse::TITLE, "Feisar", racebox, true), 0);
}

/// The original driver until the player picks this project's, and `--ai` wins either way.
#[test]
fn a_racebox_race_flies_the_original_unless_asked() {
    let default = oag_raceplay::settings::Ai::default();
    assert!(!racebox_ours(AiChoice::Unset, &default.driver));
    assert_eq!(default.prototypes, "on");
    assert!(racebox_ours(AiChoice::Unset, "openantigrav"));
    assert!(racebox_ours(AiChoice::Ours, &default.driver));
    assert!(!racebox_ours(AiChoice::Original, "openantigrav"));
}

#[test]
fn the_driver_row_is_offered_only_where_either_driver_could_fly() {
    let offered = |title, mode, class| driver_choices(title, mode, class).len();
    for title in [
        oag_pulse::TITLE,
        oag_pure::TITLE,
        oag_hd::TITLE,
        oag_omega::TITLE,
        oag_2048::TITLE,
    ] {
        assert_eq!(offered(title, oag_race::Mode::SingleRace, "venom"), 2);
        assert_eq!(offered(title, oag_race::Mode::TimeTrial, "venom"), 0);
        assert_eq!(offered(title, oag_race::Mode::SpeedLap, "venom"), 0);
        assert_eq!(offered(title, oag_race::Mode::Zone, "venom"), 0);
    }
    let racebox = oag_race::Mode::SingleRace;
    assert_eq!(offered(oag_pulse::TITLE, racebox, "super phantom"), 0);
}
