//! The RACE page's rule rows: `RULES`, `KILLS`, `TARGET` and `ZONE TARGET`.

use oag_ui::menu;

use super::super::Session;

impl Session {
    /// Re-supplies the RACE page's `RULES`, `KILLS` and `TARGET` rows for the mode and rule set
    /// now picked: `RULES` is there in an Eliminator and gone in every other mode, `KILLS` and
    /// `TARGET` follow the rule set, like [`Self::resupply_tracks_for_mode`].
    pub(crate) fn resupply_eliminator_rules(&mut self) {
        let (mode, rules) = (self.race_mode(), self.rules_picked());
        let Some(shell) = &self.shell else { return };
        let title = shell.title;
        let targets = self.room_rules_title().unwrap_or(title);
        let rows = [
            (
                menu::ValueSource::EliminatorRules,
                crate::rules_row::choices(title, mode),
            ),
            (
                menu::ValueSource::KillTargets,
                crate::rules_row::kill_targets(title, mode, rules, &shell.kill_targets),
            ),
            (
                menu::ValueSource::ScoreTargets,
                crate::rules_row::score_targets(targets, mode, rules, &shell.score_targets),
            ),
            (
                menu::ValueSource::ZoneTargets,
                crate::rules_row::zone_targets(targets, mode, &shell.zone_targets),
            ),
        ];
        // An untouched ZONE TARGET stated by the rules in play (no slider of the title's to
        // seed from) reads the target the race runs to.
        let untouched = (self.settings.race.zone_target.is_empty()
            && shell.zone_targets.is_empty())
        .then(|| targets.race.zone_battle.map(|zb| zb.default_target))
        .flatten();
        if let Some(stage) = self.stack.menus_mut() {
            for (source, choices) in rows {
                stage.menu.supply(source, &choices);
            }
            if let Some(default) = untouched {
                stage
                    .menu
                    .seed("race.zone_target", &menu::Value::Text(default.to_string()));
            }
        }
    }

    /// The Eliminator rule set the RULES row holds for the race now picked.
    pub(super) fn rules_picked(&self) -> oag_title::eliminator::RuleSet {
        self.settings.race.eliminator_rules(self.race_mode())
    }
}
