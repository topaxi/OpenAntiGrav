//! The Racebox's AI DRIVER row: which driver a Racebox race's opponents fly
//! (`docs/gameplay/ai.md`, "Which AI flies").

use super::Session;
use oag_ui::menu;

/// What a Racebox launch asked of the AI, carried by the run so a restart asks it again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RaceboxAi {
    /// This project's driver flies the opponents.
    pub(crate) ours: bool,
}

impl Session {
    /// Whether this Racebox page has two drivers to pick from, and a room's server does not.
    fn racebox_chooses_a_driver(&self) -> bool {
        !self.online_creating()
            && !self.lan_hosting_settings()
            && self.shell.as_ref().is_some_and(|shell| {
                crate::ai_choice::drivers_to_choose(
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

    /// The AI DRIVER row's values: none where there is nothing to choose, which leaves it out
    /// of the page.
    fn ai_driver_choices(&self) -> Vec<menu::Choice> {
        match &self.shell {
            Some(shell) if self.racebox_chooses_a_driver() => crate::ai_choice::driver_choices(
                shell.title,
                self.race_mode(),
                &self.settings.race.class,
            ),
            _ => Vec::new(),
        }
    }

    /// Fills the AI row of a menu being built.
    pub(super) fn supply_ai_rows(&self, model: &mut menu::Menu) {
        model.supply(menu::ValueSource::AiDrivers, &self.ai_driver_choices());
    }

    /// Re-supplies the AI row after a setting it depends on moved.
    pub(crate) fn resupply_ai_rows(&mut self) {
        let choices = self.ai_driver_choices();
        if let Some(stage) = self.stack.menus_mut() {
            stage.menu.supply(menu::ValueSource::AiDrivers, &choices);
        }
    }

    /// Records what this Racebox launch asks of the AI on its run. A room's race flies what the
    /// server says, so a network launch records nothing.
    pub(super) fn note_racebox_ai(&mut self) {
        if self.online_creating() || self.lan_hosting_settings() {
            return;
        }
        let ours = self.racebox_flies_ours();
        self.run.get_or_insert_default().racebox_ai = Some(RaceboxAi { ours });
    }
}
