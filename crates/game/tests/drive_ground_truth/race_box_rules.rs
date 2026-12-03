//! Pulse's Racebox `RULES` row, through the real session: the pick reaches the race.

use super::{drive, pulse, text};

/// Pulse's Racebox RULES row reaches the race: an Eliminator launched with FURY races HD's score
/// Eliminator to 200 points, and PULSE races kills to five. Fails on a build that drops the row's
/// pick on the way from the RACE page to the loader.
#[test]
#[ignore = "needs a Pulse disc image in data/images/"]
fn the_rules_row_sets_the_eliminator_rule_set_on_pulse() {
    let Some(image) = pulse() else {
        return;
    };
    // FURY's own TARGET row (HD's 200 to 600 by 20) reaches the race too: 400 picked, 400 raced.
    for (rules, pick, want_rules, want_target) in [
        ("fury", "set race.score_target=400; ", Some("fury"), 400),
        ("fury", "", Some("fury"), 200),
        ("native", "", None, 5),
    ] {
        let run = drive(
            &image,
            &format!("pulse-rules-{rules}-{want_target}"),
            &format!(
                "boot; select racebox; press cross; until page=race; \
                 set race.mode=eliminator; set race.eliminator_rules={rules}; {pick}\
                 select launch_race; press cross; \
                 until screen=picker; press cross; \
                 until screen.id=ship-select; press cross; \
                 until stage=race within 3000; ticks 5"
            ),
            None,
        );
        assert!(run.output.status.success(), "{}", run.why_not_success());
        let race = &run.last()["race"];
        assert_eq!(text(run.last(), &["race", "mode"]), Some("eliminator"));
        assert_eq!(text(race, &["rules"]), want_rules, "{rules}: {race}");
        assert_eq!(
            race["target"].as_u64(),
            Some(want_target),
            "{rules}: {race}"
        );
    }
}
