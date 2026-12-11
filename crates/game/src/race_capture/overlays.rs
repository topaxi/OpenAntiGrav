//! What a capture draws over the HUD: Detonator's medal and the start-line countdown, split out
//! of `race_capture.rs` under the size ratchet.

use oag_raceplay::{Race, Scene};

/// What the start shows at this tick, on the same terms the window draws it on.
fn start_shown(
    race: &Race,
    scene: &Scene,
    art: Option<oag_title::hud::StartCountdown>,
) -> crate::start_countdown::Shown {
    crate::start_countdown::shown(
        art,
        race.core.sim.world.tick,
        race.clock_seconds(),
        scene.draws_gantry(),
    )
    .unwrap_or_default()
}

/// The start's word for the HUD's own frame.
pub(super) fn start_word<'a>(
    race: &Race,
    scene: &Scene,
    hud: &oag_hud::Assets,
) -> Option<crate::hud_views::HudCount<'a>> {
    start_shown(race, scene, hud.art.start_countdown)
        .word
        .map(crate::hud_views::HudCount::Start)
}

/// The medal and the countdown, on the same terms `RaceStage::draw_window_hud` draws them on.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_over_hud(
    (device, queue, format): (&wgpu::Device, &wgpu::Queue, wgpu::TextureFormat),
    encoder: &mut wgpu::CommandEncoder,
    hud_view: &wgpu::TextureView,
    (race, scene, overlay): (&Race, &Scene, &crate::hud_overlay::Overlay),
    medal_models: &[(oag_hud::ImageModel, oag_mesh::mesh::Model)],
    start_art: &oag_raceplay::StartArt,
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
    let art = overlay.start_countdown();
    let shown = start_shown(race, scene, art);
    let mut drew = false;
    if let Some(art) = art {
        let pass = art.pass();
        let models = start_art.clone();
        match crate::hud_countdown::StartModels::new((device, queue, format), models, pass) {
            Ok(mut models) => {
                drew = models.draw(
                    (device, queue),
                    encoder,
                    crate::hud_countdown::Surface {
                        view: hud_view,
                        viewport: hud_viewport,
                        target_size: size,
                    },
                    &shown,
                );
            }
            Err(why) => {
                log::warn!("the countdown overlay did not build ({why}); capturing without one");
            }
        }
    }
    log::debug!(
        "start countdown at tick {}: digits {}, ring {}, drawn {drew}, text {:?}, gantry {}",
        race.core.sim.world.tick,
        shown.digits.is_some(),
        shown.ring.is_some(),
        overlay.count_drawn(),
        scene.draws_gantry(),
    );
}
