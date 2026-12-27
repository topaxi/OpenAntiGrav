//! Resolves a race's Eliminator rule once at load: the title's awards with the opponents' scale
//! for the race's difficulty, and the target a Racebox race starts on. The race carries the
//! result as a plain value and reads no title.
//! `docs/ghidra/functions/ps3-hdfury-eu/eliminator-score.md`.

use oag_tables::race_campaign::Difficulty;
use oag_title::eliminator::{EliminatorRule, FlipRule, RuleSet, ScorePaceTerms, ScoreTarget};

/// A race's Eliminator rule, resolved.
pub(crate) struct Resolved {
    /// The awards, `None` for a race won on kills.
    pub(crate) law: Option<oag_race::ScoreLaw>,
    /// The target, `None` for the mode's default.
    pub(crate) target: Option<u32>,
    /// The flip, `None` outside an Eliminator and on a title without one.
    pub(crate) flip: Option<oag_physics::flip::FlipLaw>,
    /// The size of the `+N` a person's awards raise, `None` outside a score Eliminator and on
    /// a title that raises none.
    pub(crate) popups: Option<oag_title::eliminator::PopupStyle>,
    /// How a score race's opponents spend weapons.
    pub(crate) pace: ScorePaceTerms,
    /// Whether a craft facing back down the track loses its engine; `false` where the rule set
    /// has no such kill. The craft's own laws may still turn it off.
    pub(crate) wrong_way_kill: bool,
}

/// What the race's rule set resolves to: the title's own, or the one it plays as FURY.
struct Chosen {
    rule: EliminatorRule,
    flip: Option<FlipRule>,
    pace: ScorePaceTerms,
    wrong_way_kill: bool,
}

/// The rule set `options` names on `title`. FURY on a title with no FURY rules is the title's own,
/// said in the report.
fn chosen(options: &crate::Options, title: &oag_title::Title, report: &mut Vec<String>) -> Chosen {
    let native = Chosen {
        rule: title.eliminator.value,
        flip: title.eliminator_flip.value,
        pace: title.score_pace.value,
        wrong_way_kill: true,
    };
    if options.eliminator_rules != RuleSet::Fury || options.mode != oag_race::Mode::Eliminator {
        return native;
    }
    let Some(fury) = title.eliminator_fury else {
        report.push(format!(
            "{} offers no FURY Eliminator; racing its own rules",
            title.name
        ));
        return native;
    };
    report.push("Eliminator: FURY rules".to_string());
    Chosen {
        rule: fury.value.rule,
        flip: fury.value.flip,
        pace: fury.value.score_pace,
        wrong_way_kill: fury.value.wrong_way_kill,
    }
}

/// The race's rule and target, once, at load.
#[cfg_attr(any(target_os = "psp", target_os = "horizon"), optimize(size))]
#[inline(never)]
pub(crate) fn of(
    options: &crate::Options,
    title: &oag_title::Title,
    stats: &Option<oag_tables::weapons::ai::WeaponAiStats>,
    archives: &mut oag_assets::Archives,
    report: &mut Vec<String>,
) -> Resolved {
    let chosen = chosen(options, title, report);
    let rule = chosen.rule;
    Resolved {
        // The original's awards all sit behind `mode == 8`.
        law: resolve(rule, stats.as_ref(), options.difficulty)
            .filter(|_| options.mode == oag_race::Mode::Eliminator),
        target: target(options, rule, archives, report),
        popups: match rule {
            EliminatorRule::Score(rule) => rule.popups,
            EliminatorRule::Kills => None,
        }
        .filter(|_| options.mode == oag_race::Mode::Eliminator),
        // The original's block sits behind the same mode test.
        flip: chosen
            .flip
            .filter(|_| options.mode == oag_race::Mode::Eliminator)
            .map(|rule| oag_physics::flip::FlipLaw {
                seconds: rule.seconds,
            }),
        pace: chosen.pace,
        wrong_way_kill: chosen.wrong_way_kill,
    }
}

/// The awards `rule` gives at `difficulty`. A table with no `<EliminatorAIStats>` row leaves an
/// opponent's scale at `1.0`.
fn resolve(
    rule: EliminatorRule,
    stats: Option<&oag_tables::weapons::ai::WeaponAiStats>,
    difficulty: oag_ai::Difficulty,
) -> Option<oag_race::ScoreLaw> {
    let EliminatorRule::Score(rule) = rule else {
        return None;
    };
    let tier = match crate::finished_thrust::rung(difficulty) {
        Difficulty::Easy => 0,
        Difficulty::Medium => 1,
        Difficulty::Hard => 2,
    };
    Some(oag_race::ScoreLaw {
        damage: rule.damage,
        kill: rule.kill,
        lap: rule.lap,
        death: rule.death,
        opponent_scale: stats
            .and_then(oag_tables::weapons::ai::WeaponAiStats::eliminator)
            .map_or(1.0, |row| row.score_scale[tier]),
    })
}

/// The target a race starts on: a kill rule's pick, or for a score rule the event's or the
/// player's own, else the rule's: the Racebox minimum off the disc, or the executable's default.
///
/// With no authored minimum a score race has no target at all and says so in the report; a kill
/// count's fallback would end it on the first five points.
fn target(
    options: &crate::Options,
    rule: EliminatorRule,
    archives: &mut oag_assets::Archives,
    report: &mut Vec<String>,
) -> Option<u32> {
    let EliminatorRule::Score(rule) = rule else {
        return options.eliminator_kill_target;
    };
    if options.mode != oag_race::Mode::Eliminator {
        return None;
    }
    let (offered, minimum) = match rule.target {
        ScoreTarget::Fixed(target) => (Vec::new(), Some(target)),
        ScoreTarget::Range { min, .. } => (rule.target.steps(), Some(min)),
        ScoreTarget::Slider(path) => {
            let slider = archives
                .read_name(path)
                .ok()
                .and_then(|blob| oag_tables::fexml::text(&blob).ok())
                .and_then(|xml| oag_tables::race_setup::slider(&xml, "Eliminations"));
            (
                slider.as_ref().map(|s| s.values()).unwrap_or_default(),
                slider.map(|s| s.opens_on()),
            )
        }
    };
    if let Some(picked) = picked_target(options, &offered) {
        return Some(picked);
    }
    if let (None, ScoreTarget::Slider(path)) = (minimum, rule.target) {
        report.push(format!(
            "{path}: no Eliminations slider - this Eliminator has no target"
        ));
    }
    Some(minimum.unwrap_or(u32::MAX))
}

/// The target the race was handed, if it counts. A network race's is another machine's word, so
/// only a step the rules offer does: anything else races their minimum, on both ends alike.
fn picked_target(options: &crate::Options, offered: &[u32]) -> Option<u32> {
    options
        .eliminator_score_target
        .filter(|picked| !options.network || offered.contains(picked))
}

#[cfg(test)]
mod tests {
    use super::*;
    use oag_title::eliminator::ScoreRule;

    const RULE: ScoreRule = ScoreRule {
        damage: 0.1,
        kill: 20.0,
        lap: 5.0,
        death: 5.0,
        target: ScoreTarget::Slider(""),
        popups: None,
    };

    #[test]
    fn a_kill_rule_resolves_to_no_law() {
        let law = resolve(EliminatorRule::Kills, None, oag_ai::Difficulty::Novice);
        assert_eq!(law, None);
    }

    #[test]
    fn a_table_with_no_row_leaves_the_opponents_flat() {
        let law = resolve(EliminatorRule::Score(RULE), None, oag_ai::Difficulty::Elite);
        assert_eq!(law.map(|law| law.opponent_scale), Some(1.0));
    }

    fn options(rules: RuleSet, mode: oag_race::Mode) -> crate::Options {
        crate::Options {
            eliminator_rules: rules,
            mode,
            ..crate::Options::default()
        }
    }

    #[test]
    fn fury_on_pulse_is_hds_awards_flip_and_no_wrong_way_kill() {
        let mut report = Vec::new();
        let own = chosen(
            &options(RuleSet::Native, oag_race::Mode::Eliminator),
            oag_pulse::TITLE,
            &mut report,
        );
        assert_eq!(own.rule, EliminatorRule::Kills);
        assert_eq!(own.flip, None);
        assert!(own.wrong_way_kill);

        let fury = chosen(
            &options(RuleSet::Fury, oag_race::Mode::Eliminator),
            oag_pulse::TITLE,
            &mut report,
        );
        let EliminatorRule::Score(rule) = fury.rule else {
            panic!("FURY is won on points");
        };
        assert_eq!(
            (rule.damage, rule.kill, rule.lap, rule.death),
            (0.1, 20.0, 5.0, 5.0)
        );
        assert_eq!(rule.target.steps().first(), Some(&200));
        assert_eq!(fury.flip, Some(FlipRule::FURY));
        assert!(!fury.wrong_way_kill);
        assert_eq!(report, ["Eliminator: FURY rules"]);
    }

    #[test]
    fn a_network_race_takes_only_a_target_the_rules_offer() {
        let offered = [200, 400, 600];
        let taken = |network: bool, target: u32| {
            let options = crate::Options {
                eliminator_score_target: Some(target),
                network,
                ..crate::Options::default()
            };
            picked_target(&options, &offered)
        };
        assert_eq!(taken(true, 400), Some(400));
        assert_eq!(taken(true, 1), None);
        assert_eq!(taken(true, 610), None);
        // A campaign's own gold target is not a step and is not a stranger's word.
        assert_eq!(taken(false, 1), Some(1));
    }

    #[test]
    fn fury_outside_an_eliminator_or_on_a_title_without_it_is_the_titles_own() {
        let mut report = Vec::new();
        let race = chosen(
            &options(RuleSet::Fury, oag_race::Mode::SingleRace),
            oag_pulse::TITLE,
            &mut report,
        );
        assert_eq!(race.rule, EliminatorRule::Kills);
        assert!(report.is_empty());
        let pure = chosen(
            &options(RuleSet::Fury, oag_race::Mode::Eliminator),
            oag_pure::TITLE,
            &mut report,
        );
        assert_eq!(pure.rule, EliminatorRule::Kills);
        assert_eq!(report.len(), 1, "{report:?}");
    }
}
