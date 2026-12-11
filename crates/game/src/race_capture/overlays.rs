//! What a capture draws over the HUD: Detonator's medal and the start-line countdown, split out
//! of `race_capture.rs` under the size ratchet.

use oag_raceplay::{Race, Scene};

/// The count a start says as text, in the HUD's own frame. A capture says it in
/// English: it carries no language.
pub(super) fn start_word(race: &Race, scene: &Scene, hud: &oag_hud::Assets) -> Option<String> {
    let go = oag_ui::strings::project_table(None);
    crate::start_countdown::word(
        race.core.sim.world.tick,
        scene.draws_gantry(),
        hud.art.start_countdown_text,
        go.get(crate::pause::strings::GO).unwrap_or("GO"),
    )
    .map(str::to_string)
}

/// The medal and the countdown, on the same terms `RaceStage::draw_window_hud` draws them on.
///
/// The countdown follows `crate::start_countdown`, which stands it down where the circuit's
/// own gantry is already showing the count.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_over_hud(
    (device, queue, format): (&wgpu::Device, &wgpu::Queue, wgpu::TextureFormat),
    encoder: &mut wgpu::CommandEncoder,
    hud_view: &wgpu::TextureView,
    (race, scene, overlay): (&Race, &Scene, &crate::hud_overlay::Overlay),
    medal_models: &[(oag_hud::ImageModel, oag_mesh::mesh::Model)],
    countdown_model: Option<&(oag_mesh::mesh::Model, oag_hud::Model)>,
    hud_viewport: (f32, f32, f32, f32),
    size: (u32, u32),
) {
    if !medal_models.is_empty() {
        crate::hud_medal::Medals::new(device, queue, format, medal_models.to_vec()).draw(
            device,
            queue,
            encoder,
            hud_view,
            race.detonator_medal(),
            race.clock_seconds(),
            overlay.space(),
            &|rect| overlay.place_rect(rect),
            hud_viewport,
            size,
        );
    }
    let seconds = crate::start_countdown::art_seconds(
        race.core.sim.world.tick,
        race.clock_seconds(),
        scene.draws_gantry(),
    );
    let mut art = false;
    if let (Some((model, widget)), Some(seconds)) = (countdown_model, seconds) {
        match crate::hud_countdown::Countdown::new(device, queue, format, model.clone(), widget) {
            Ok(mut countdown) => {
                countdown.draw(
                    device,
                    queue,
                    encoder,
                    hud_view,
                    seconds,
                    None,
                    hud_viewport,
                    size,
                );
                art = true;
            }
            Err(why) => {
                log::warn!("the countdown overlay did not build ({why}); capturing without one");
            }
        }
    }
    log::debug!(
        "start countdown at tick {}: art {art}, text {:?}, gantry {}",
        race.core.sim.world.tick,
        overlay.count_drawn(),
        scene.draws_gantry(),
    );
}
