//! The HUD of a capture: the start countdown under it, the HUD itself and Detonator's medal
//! over it, on the same terms `RaceStage::draw_window_hud` draws them on. Split out of
//! `race_capture.rs` under the size ratchet.

use oag_raceplay::{Race, Scene};

/// What a capture's HUD is drawn from.
pub(super) struct Shot<'a> {
    pub view: &'a wgpu::TextureView,
    pub race: &'a Race,
    pub scene: &'a Scene,
    pub window: usize,
    pub record_target: Option<&'a oag_hud::RecordTarget>,
    pub medal_models: &'a [(oag_hud::ImageModel, oag_mesh::mesh::Model)],
    pub start_art: &'a oag_raceplay::StartArt,
    pub viewport: (f32, f32, f32, f32),
    pub size: (u32, u32),
}

pub(super) fn draw_hud(
    gpu: (&wgpu::Device, &wgpu::Queue, wgpu::TextureFormat),
    encoder: &mut wgpu::CommandEncoder,
    overlay: &mut crate::hud_overlay::Overlay,
    shot: &Shot<'_>,
) {
    let (device, queue, format) = gpu;
    let shown = oag_hud::start_countdown::shown(
        overlay.start_countdown(),
        shot.race.core.sim.world.tick,
        shot.race.clock_seconds(),
        shot.scene.draws_gantry(),
    )
    .unwrap_or_default();
    // Under the HUD: the models' `<Mode3D>` block is `FirstPass`.
    let bare = shot.race.hud_bare();
    let drew = !bare && draw_start_art(gpu, encoder, overlay, shot, &shown);
    // No campaign cell on this path, so no ladder: `RECORD`.
    crate::hud_views::draw(
        overlay,
        device,
        queue,
        encoder,
        shot.view,
        shot.race,
        shot.scene,
        shot.window,
        None,
        shot.record_target,
        shown
            .word
            .filter(|_| !bare)
            .map(crate::hud_views::HudCount::Start),
        shot.viewport,
    );
    if !shot.medal_models.is_empty() && !bare {
        let lean = shot.race.steer_lean_follower();
        crate::hud_medal::Medals::new(device, queue, format, shot.medal_models.to_vec()).draw(
            device,
            queue,
            encoder,
            shot.view,
            &shot.race.hud_models_shown(),
            overlay.space(),
            &|rect| overlay.place_rect(rect, lean),
            shot.viewport,
            shot.size,
        );
    }
    // `start_countdown_ground_truth` reads this line.
    log::debug!(
        "start countdown at tick {}: digits {}, ring {}, drawn {drew}, text {:?}, gantry {}",
        shot.race.core.sim.world.tick,
        shown.digits.is_some(),
        shown.ring.is_some(),
        overlay.count_drawn(),
        shot.scene.draws_gantry(),
    );
}

/// The start's models, one picture a view; `true` if anything drew.
fn draw_start_art(
    (device, queue, format): (&wgpu::Device, &wgpu::Queue, wgpu::TextureFormat),
    encoder: &mut wgpu::CommandEncoder,
    overlay: &crate::hud_overlay::Overlay,
    shot: &Shot<'_>,
    shown: &oag_hud::start_countdown::Shown,
) -> bool {
    let Some(art) = overlay.start_countdown() else {
        return false;
    };
    let built = crate::hud_countdown::StartModels::new(
        (device, queue, format),
        shot.start_art.clone(),
        art.pass(),
    );
    let mut models = match built {
        Ok(models) => models,
        Err(why) => {
            log::warn!("the countdown overlay did not build ({why}); capturing without one");
            return false;
        }
    };
    let rects = crate::hud_countdown::view_rects(shot.race, shot.window, shot.viewport);
    let mut drew = false;
    for &rect in &rects {
        drew |= models.draw(
            (device, queue),
            encoder,
            crate::hud_countdown::Surface {
                view: shot.view,
                viewport: rect,
                target_size: shot.size,
            },
            shown,
            rects.len() > 1,
        );
    }
    drew
}
