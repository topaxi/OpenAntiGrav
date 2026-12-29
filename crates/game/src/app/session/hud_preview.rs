//! Feeds [`crate::app::hud_preview`] while the `hud` settings page is up.

use super::Session;
use crate::app::hud_preview::{self, Key, Request};
use crate::app::stage::Stage;

impl Session {
    /// Loads, refreshes or drops the `hud` page's preview for this frame.
    pub(crate) fn update_hud_preview(&mut self) {
        let on_page = self
            .stack
            .menus()
            .is_some_and(|stage| stage.menu.page().id == hud_preview::PAGE);
        let (Some(shell), Some(options)) = (self.shell.as_ref(), self.race_options.as_ref()) else {
            self.hud_preview.close();
            return;
        };
        if !on_page {
            self.hud_preview.close();
            return;
        }
        // A parked split screen keeps its own per-view HUD under the menu.
        let parked = self.stack.paused_race();
        if parked.is_some_and(|parked| parked.race.view_state().viewport_count() > 1) {
            self.hud_preview.close();
            return;
        }
        let parked = parked.and_then(|parked| {
            let scene = parked.scene.as_deref()?;
            let readout = crate::hud_views::readout(
                &parked.race,
                scene,
                parked.race.core.player_slot(),
                parked.run.campaign_cell.as_ref(),
                parked.record_target.as_ref(),
            );
            let cockpit =
                parked.race.camera_view() == oag_display::display::CameraView::Internal;
            Some((readout, parked.race.core.sim.world.mode(), cockpit))
        });
        let mut options = options.clone();
        self.take_drawing_settings(&mut options);
        options.views = 1;
        let cockpit;
        let readout;
        if let Some((values, mode, internal)) = parked {
            options.mode = mode;
            readout = values;
            cockpit = internal;
        } else {
            options.mode = oag_race::Mode::SingleRace;
            options.track = None;
            options.add_on_campaign = None;
            readout = hud_preview::sample();
            cockpit = false;
        }
        let title = shell.title;
        let request = Request {
            key: Key {
                title: title.name,
                source: options.source.clone(),
                language: options.language.clone(),
                style: options.hud_style.clone(),
                mode: options.mode,
                track: options.track.clone(),
            },
            title,
            dlc: options.dlc.clone(),
            options,
        };
        if matches!(self.stack.top(), Stage::Menu(_)) {
            self.hud_preview
                .update(&self.gpu, &self.settings, request, readout, cockpit);
        }
    }
}
