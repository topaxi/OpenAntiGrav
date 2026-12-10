//! What the window does with the request Wipeout 2048's own front end
//! leaves it - see `oag_ui::frontend::Launch`.
//!
//! Every other title's boot ends on `Launch Game`, which opens this build's
//! menus at their root and stops. 2048's ends on the disc's own
//! `Launch 2048`, and it carries where the player was going: a campaign
//! event tapped on the map, or one of this build's own tiles (a page of its menu
//! tree - `oag_ui::frontend::touch`'s module docs). The menus are opened
//! first either way, so a race that fails to load has the same place to
//! fall back to as one started from the menus themselves.

use log::{debug, warn};

use crate::boot;
use oag_ui::frontend::Launch;

use crate::app::run_context::Origin;
use crate::app::stage::Stage;

use super::Session;
use super::menus::combine_variant;

impl Session {
    /// Acts on the front end's request, with the menus already open.
    pub(crate) fn follow_launch(
        &mut self,
        launch: Option<Launch>,
        card: Option<oag_ui::frontend::LaunchedCard>,
    ) {
        match launch {
            None => {}
            Some(Launch::Event(name)) => {
                self.sync_race_team();
                debug!("Launch 2048: starting campaign event {name:?}");
                self.keep_event_cursor(&name);
                self.end_run();
                let run = self.run_mut();
                run.pending_event = Some(name);
                run.event_card.clone_from(&card);
                run.pending_card = card;
                run.origin = Some(Origin::CampaignMap);
                if let Err(e) = self.launch_race() {
                    log::error!("cannot start the campaign event: {e:#}");
                }
                self.return_to_map_if_refused();
            }
            Some(Launch::Cell(name)) => {
                self.keep_event_cursor(&name);
                self.launch_tier_cell(&name);
                if let Some(run) = self.run.as_mut() {
                    run.event_card = card;
                }
                self.return_to_map_if_refused();
            }
            // Walked into rather than jumped to, so BACK from either page
            // lands on the menu root the way it does from the root's own
            // row - `oag_ui::menu::Menu::push`.
            Some(Launch::Page(id)) => self.push_page(&id),
        }
    }

    /// A cell of a downloadable campaign: found in the grids its package opens,
    /// then launched the way every other title's campaign cell is, flying the
    /// campaign's own craft (`oag_title::AddOn::default_team`).
    fn launch_tier_cell(&mut self, name: &str) {
        let Some(tiers) = self.with_menu_archives("a downloadable campaign's cell", |archives| {
            boot::tiers2048::read(archives, &mut Vec::new())
        }) else {
            return;
        };
        let Some((tier, _, cell)) = boot::tiers2048::find(&tiers, name) else {
            warn!("no cell named {name:?} in the campaigns this source mounts");
            return;
        };
        debug!(
            "Launch 2048: starting {} cell {name:?}",
            tier.add_on.campaign
        );
        let cell = cell.clone();
        let difficulty = self.shell.as_ref().map(|shell| {
            let title = crate::records::campaign_title(shell.title, shell.platform);
            boot::tiers2048::difficulty(tier.add_on, &self.records, &title)
        });
        self.run_mut().campaign_add_on = Some(tier.add_on);
        self.launch_campaign_cell(cell, difficulty);
        if let Some(run) = self.run.as_mut() {
            run.campaign_add_on = None;
            run.origin = Some(Origin::CampaignMap);
        }
    }

    /// A launch off the map that was refused before any load started leaves the menus on
    /// screen: the map comes back on the event or cell that was chosen
    /// (`docs/ui/endrace-2048.md`, "Back to the campaign map").
    fn return_to_map_if_refused(&mut self) {
        if !matches!(self.stack.top(), Stage::Menu(_) | Stage::Screen(_)) {
            return;
        }
        self.end_run();
        // A campaign screen the launch left standing (Omega's chooser) is not opened again.
        let chooser_stands = self.stack.campaign_mut().is_some();
        if let Some(parked) = &mut self.parked_map {
            parked.over_screen &= !chooser_stands;
        }
        self.show_campaign_map();
    }

    fn push_page(&mut self, id: &str) {
        debug!("Launch 2048: opening this build's {id} page");
        if let Some(stage) = self.stack.menus_mut()
            && !stage.menu.push(id)
        {
            log::warn!("the menu tree has no page {id:?}; staying on the root");
        }
    }

    /// Recombines `race_options.team`/`hull_variant` from
    /// `settings.race.team`/`variant` before a direct campaign launch.
    ///
    /// **The gap this closes**: [`Self::follow_launch`]'s `Launch::Event` arm
    /// calls [`Self::launch_race`] straight off `self.race_options`, the same
    /// field the RACE page's own [`super::menus`] `LAUNCH RACE` row rebuilds
    /// from `settings.race.team`/`variant` (through [`combine_variant`])
    /// every time *that* row fires. 2048's own campaign path never visits
    /// the RACE page - a map tap goes straight from `Team` to `Launch 2048` -
    /// so without this, a craft picked on `Team` (`Session::frame`'s own
    /// `team_choice()` read, which lands in `settings.race` just before this
    /// runs) would sit in `settings` while `race_options.team` kept
    /// whichever team the source booted with. `oag_2048::campaign::craft`'s
    /// own restriction check reads `race_options.team`, so this has to run
    /// first for that check to see the player's real choice.
    fn sync_race_team(&mut self) {
        let Some(mut race_options) = self.race_options.take() else {
            return;
        };
        let resolved = self.shell.as_ref().and_then(|shell| {
            shell
                .team(&self.settings.race.team)
                .map(|team| (shell.title, team.to_string()))
        });
        match resolved {
            Some((title, team)) => {
                let (combined, hull_variant, warning) =
                    combine_variant(title, &team, &self.settings.race.variant);
                if let Some(warning) = warning {
                    warn!("{warning}");
                }
                race_options.team = Some(combined);
                race_options.hull_variant = hull_variant.map(str::to_string);
            }
            None => warn!(
                "this source does not offer team {:?}, racing as {} instead",
                self.settings.race.team,
                race_options
                    .team
                    .as_deref()
                    .unwrap_or("this source's own default"),
            ),
        }
        self.race_options = Some(race_options);
    }
}
