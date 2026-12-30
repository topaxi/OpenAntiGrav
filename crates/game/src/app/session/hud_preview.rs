//! Feeds [`crate::app::hud_preview`] while the `hud` settings page is up: one menu tick of its
//! presses and pointer, and once a frame the HUD it shows.

use oag_gameplay::input::Button;
use oag_input::Controls;
use oag_ui::menu::MenuEvent;
use oag_ui::pointer::Pointer;

use super::pointer;
use crate::app::hud_preview::HudPreview;
use crate::app::menu_stage::MenuStage;

#[cfg(not(target_arch = "wasm32"))]
use super::Session;
#[cfg(not(target_arch = "wasm32"))]
use crate::app::hud_preview::{self, Key, Request};
#[cfg(not(target_arch = "wasm32"))]
use crate::app::stage::Stage;

/// One menu tick of a page the preview may be over: the menu's presses, the pointer as the
/// preview lets it through, and the preview's own clock. `back` is the button that leaves.
pub(super) fn tick_menu(
    stage: &mut MenuStage,
    preview: &mut HudPreview,
    pointer: Pointer,
    awaiting_binding: &mut Option<Button>,
    controls: &mut Controls,
    back: Button,
) -> Vec<MenuEvent> {
    // Read before the menu takes the presses. Each does its own job too.
    let dismissed = {
        let buttons = controls.buttons_mut();
        [
            Button::Up,
            Button::Down,
            Button::Cross,
            Button::Square,
            back,
        ]
        .into_iter()
        .any(|button| buttons.is_pressed(button))
    };
    let mut events = if stage.sync_hub() {
        super::options_hub::update(stage, controls, back)
    } else {
        stage.menu.update(controls.buttons_mut())
    };
    if let Some(pointer) = preview.pointer(pointer) {
        events.extend(pointer::menu_pointer(
            stage,
            &pointer,
            awaiting_binding,
            controls,
        ));
    }
    let changed = events.iter().filter_map(|event| match event {
        MenuEvent::Changed { setting, .. } => Some(setting.as_str()),
        _ => None,
    });
    preview.pressed(changed, &stage.menu, dismissed);
    preview.tick();
    events
}

#[cfg(not(target_arch = "wasm32"))]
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
            // A page left while the preview is up fades it out first.
            if self.hud_preview.alpha() > 0.0 && matches!(self.stack.top(), Stage::Menu(_)) {
                return;
            }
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
            let cockpit = parked.race.camera_view() == oag_display::display::CameraView::Internal;
            Some((readout, parked.race.core.sim.world.mode(), cockpit))
        });
        let language = self.settings.language.clone();
        // As a race's load resolves it: a saved skin still locked draws the default.
        let style = oag_raceplay::campaign::unlock::available_hud_style(
            self.settings.display.hud_style_choice(),
            &self.records,
            shell.title,
        );
        let front_end = parked.is_none();
        let (mode, track, readout, cockpit) = match parked {
            Some((readout, mode, cockpit)) => (mode, options.track.clone(), readout, cockpit),
            None => (
                oag_race::Mode::SingleRace,
                None,
                hud_preview::sample(),
                false,
            ),
        };
        let title = shell.title;
        let key = Key {
            title: title.name,
            source: options.source.clone(),
            language,
            style,
            mode,
            track,
        };
        // Only a load takes the options, so a frame on the page costs no more than the key.
        let request = |key: Key| {
            let mut options = options.clone();
            options.language = key.language.clone();
            options.hud_style = key.style.clone();
            options.mode = key.mode;
            options.track = key.track.clone();
            options.views = 1;
            if front_end {
                options.add_on_campaign = None;
            }
            Request {
                title,
                dlc: options.dlc.clone(),
                key,
                options,
            }
        };
        if matches!(self.stack.top(), Stage::Menu(_)) {
            self.hud_preview
                .update(&self.gpu, &self.settings, key, request, readout, cockpit);
        }
    }
}
