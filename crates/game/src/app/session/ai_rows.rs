//! The Racebox's AI DRIVER and AI PROTOTYPES rows: which driver a Racebox race's opponents
//! fly, and whether one of them may be a prototype ship
//! (`docs/gameplay/ai.md`, "Which AI flies").

use super::Session;
use oag_ui::menu;

/// What a Racebox launch asked of the AI, carried by the run so a restart asks it again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RaceboxAi {
    /// This project's driver flies the opponents.
    pub(crate) ours: bool,
    /// The race may field one opponent as a prototype ship.
    pub(crate) prototypes: bool,
}

impl Session {
    /// Whether this Racebox page has two drivers to pick from, and a room's server does not.
    fn racebox_chooses_a_driver(&self) -> bool {
        !self.online_creating()
            && !self.lan_hosting_settings()
            && self.shell.as_ref().is_some_and(|shell| {
                oag_raceplay::ai_driver::drivers_to_choose(
                    shell.title,
                    self.race_mode(),
                    &self.settings.race.class,
                )
            })
    }

    /// Whether the Racebox race as set up flies this project's driver.
    fn racebox_flies_ours(&self) -> bool {
        let flag = self.ai_choice == crate::ai_choice::AiChoice::Ours;
        (flag || self.racebox_chooses_a_driver())
            && crate::ai_choice::racebox_ours(self.ai_choice, &self.settings.ai.driver)
    }

    /// The team a Racebox launch would fly, which the stored one is not on a fresh profile or
    /// after another title: the launch falls back to this source's own craft.
    fn racebox_team(&self) -> String {
        let (Some(shell), Some(options)) = (&self.shell, &self.race_options) else {
            return self.settings.race.team.clone();
        };
        let mut options = options.clone();
        // Warned about by the launch itself, not by every redraw of the page.
        let _ = super::menus::team::apply_race_team(
            shell.title,
            &shell.teams,
            &self.settings.race,
            &mut options,
        );
        options
            .team
            .unwrap_or_else(|| shell.title.race.team.to_string())
    }

    /// The AI DRIVER and AI PROTOTYPES rows' values: none where a row would have no effect,
    /// which leaves it out of the page.
    fn ai_row_choices(&self) -> [(menu::ValueSource, Vec<menu::Choice>); 2] {
        let drivers = match &self.shell {
            Some(shell) if self.racebox_chooses_a_driver() => {
                oag_raceplay::ai_driver::driver_choices(
                    shell.title,
                    self.race_mode(),
                    &self.settings.race.class,
                )
            }
            _ => Vec::new(),
        };
        let prototypes = match &self.shell {
            Some(shell) if !drivers.is_empty() => crate::ai_choice::prototype_choices(
                shell.title,
                &self.racebox_team(),
                self.race_mode(),
                self.racebox_flies_ours(),
            ),
            _ => Vec::new(),
        };
        [
            (menu::ValueSource::AiDrivers, drivers),
            (menu::ValueSource::AiPrototypes, prototypes),
        ]
    }

    /// Fills the AI rows of a menu being built.
    pub(super) fn supply_ai_rows(&self, model: &mut menu::Menu) {
        for (source, choices) in self.ai_row_choices() {
            model.supply(source, &choices);
        }
    }

    /// Re-supplies the AI rows after a setting they depend on moved.
    pub(crate) fn resupply_ai_rows(&mut self) {
        let rows = self.ai_row_choices();
        if let Some(stage) = self.stack.menus_mut() {
            for (source, choices) in rows {
                stage.menu.supply(source, &choices);
            }
        }
    }

    /// Records what this Racebox launch asks of the AI on its run. A room's race flies what the
    /// server says, so a network launch records nothing.
    pub(super) fn note_racebox_ai(&mut self) {
        if self.online_creating() || self.lan_hosting_settings() {
            return;
        }
        let ours = self.racebox_flies_ours();
        let prototypes = ours && self.settings.ai.prototypes.eq_ignore_ascii_case("on");
        self.run.get_or_insert_default().racebox_ai = Some(RaceboxAi { ours, prototypes });
    }
}
