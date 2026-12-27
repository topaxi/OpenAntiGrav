//! What a capture draws over its resolved race: the panels, the board or the HUD and the
//! overlays on them, in the order the window draws them. Its place against the Pulse and Pure
//! glow is the frame plan's (`oag_raceplay::Scene::closing`).

use anyhow::Result;
use log::warn;
use oag_raceplay::Encoding;

use super::{CaptureOptions, describe, overlays};

/// What the closing HUD pass reads besides the [`overlays::Shot`].
pub(super) struct Parts<'a> {
    pub options: &'a CaptureOptions,
    /// The window drawn of a multi-window race, `None` for the single window.
    pub window: Option<usize>,
    pub hud: &'a oag_hud::Assets,
    pub track_panel: &'a Option<oag_raceplay::track_panel::Assets>,
    pub demo_overlay: Option<&'a oag_raceplay::demo_overlay::Assets>,
}

pub(super) fn draw(
    Encoding { gpu, encoder }: Encoding<'_>,
    shot: &overlays::Shot<'_>,
    parts: &Parts<'_>,
) -> Result<()> {
    let (device, queue) = (gpu.device, gpu.queue);
    let format = gpu.view.texture().format();
    let paint = (device, queue, format);
    let (race, options) = (shot.race, parts.options);
    // The track-description panel, over the flyby and fading out behind the chase view - the
    // same overlay `RaceStage::draw_hud` draws, ahead of the HUD as there, and on every
    // window of a multi-window race against that window's own views.
    crate::track_panel::draw_captured(
        paint,
        parts.track_panel.clone().filter(|_| !options.shot.no_hud),
        (race, parts.window),
        (&mut *encoder, shot.view, shot.viewport),
    );
    // An attract demo's screen, as the window draws it over a demo.
    crate::demo_overlay::draw_once(
        paint,
        parts
            .demo_overlay
            .filter(|_| options.demo && !options.wallpaper),
        (&mut *encoder, shot.view, shot.viewport),
        race.core.sim.world.tick as f32 / 60.0,
    );
    let scale = options.hud_scale;
    // Every window that holds a seat shows the board, as the window frame loop does
    // (`RaceStage::draw_end_screens`).
    match race.core.results().filter(|_| !options.shot.no_hud) {
        Some(board) => match crate::scoreboard::Overlay::new(device, queue, format, parts.hud) {
            Ok(mut overlay) => {
                let observation = describe::observation(race);
                // A split's result is nobody's record (slot 0's was a race a second
                // person was in): no personal-best lines, as the window draws none.
                let personal_best = (race.view_state().viewport_count() <= 1).then(|| {
                    oag_records::PersonalBest::compare(
                        race.core.sim.world.mode().name(),
                        options.previous_best.as_ref(),
                        &observation,
                    )
                });
                overlay.draw(
                    device,
                    queue,
                    encoder,
                    shot.view,
                    board,
                    personal_best.as_ref(),
                    shot.viewport,
                );
            }
            Err(why) => warn!("the scoreboard did not build ({why}); capturing without one"),
        },
        // A demo draws no HUD (measured on Pulse PSP), as the window's draw does not.
        None if !(race.hud_shown() || race.tags_outlive_hud())
            || options.demo
            || options.shot.no_hud => {}
        None => {
            match crate::hud_overlay::Overlay::new(device, queue, format, parts.hud, scale).map(
                |built| {
                    built.map(|mut o| {
                        o.set_text_rows_down(options.hud_text_rows_down);
                        o.set_tags_only(race.tags_outlive_hud());
                        if let Some(art) = options.hud_art {
                            o.set_art(art);
                        }
                        o.set_dynamic_hud(
                            options.dynamic_hud,
                            race.camera_view() == oag_display::display::CameraView::Internal,
                        );
                        o.with_safe_area(options.hud_safe_area)
                    })
                },
            ) {
                Ok(Some(mut overlay)) => {
                    overlays::draw_hud(paint, encoder, &mut overlay, shot);
                }
                Ok(None) => warn!("no HUD layout: capturing without one"),
                Err(why) => warn!("the HUD overlay did not build ({why}); capturing without one"),
            }
        }
    }
    if options.net_overlay
        && let Some(net) = &options.net
    {
        crate::net_play::draw_overlay(net, paint, encoder, shot.view, shot.size)?;
    }
    // The simulation mods block, on the same switch: a modded race only.
    if options.net_overlay
        && let Some(readout) = crate::mod_extensions::readout(race)
    {
        crate::touch_controls::overlay_pass(paint, encoder, shot.view, shot.size, |_, space| {
            oag_present::perf::mods::draw_list(Some(&readout), space.size.0, 0.0).0
        })?;
    }
    if let Some(demo) = options.touch_demo {
        crate::touch_controls::draw_pose(demo, paint, encoder, shot.view, shot.size)?;
    }
    Ok(())
}
