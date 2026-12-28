//! What the player changes on a front-end screen and the session keeps the tick it moves.

use log::warn;
use oag_sound::Audio;
use oag_ui::storage_warning::{Answer, dismiss_key};

use super::{BenchmarkState, Shell};
use crate::app::frontend_stage::FrontendStage;
use crate::settings::Settings;

/// Applies and saves this tick's choices on `stage`: the save notice's OK, DON'T SHOW AGAIN,
/// SCREEN SIZE and the music order.
pub(super) fn keep(
    stage: &mut FrontendStage,
    settings: &mut Settings,
    audio: &mut Audio,
    benchmark: &BenchmarkState,
    shell: Option<&Shell>,
) {
    if stage.frontend.take_save_answer() == Some(Answer::DontShowAgain)
        && let Some(shell) = shell
        && settings
            .notices
            .dismissed
            .insert(dismiss_key(shell.title.name))
    {
        crate::settings::background::save_in_background(settings);
    }
    // SCREEN SIZE on a touch front end, saved like every other row.
    if let (Some(scale), Some(percent)) = (
        stage.frontend.screen_size_scale(),
        stage.frontend.screen_size_choice(),
    ) {
        stage.renderer.set_inset(scale);
        if settings.graphics.hud_safe_area != Some(percent) {
            settings.graphics.hud_safe_area = Some(percent);
            if let Err(e) = benchmark.save(settings) {
                warn!("could not save the screen size: {e:#}");
            }
        }
    }
    // `OptionsAudio`'s music order toggles: the setting every title's options row writes,
    // applied to the playlist.
    if let Some(random) = stage.frontend.music_order_choice() {
        let order = if random {
            oag_sound::MusicOrder::Random
        } else {
            oag_sound::MusicOrder::Sequential
        };
        if settings.audio.music_order != order {
            settings.audio.music_order = order;
            audio.set_music_order(order);
            if let Err(e) = benchmark.save(settings) {
                warn!("could not save the music order: {e:#}");
            }
        }
    }
}
