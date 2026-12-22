//! Stereo 3D in the window: the second eye's target, how the screen is packed and what every
//! layout and pointer reads as the screen's size under it.

use anyhow::Result;
use oag_display::stereo::Layout;
use oag_raceplay::stereo::{Eye, Side};

use crate::app::stage::Stage;

use super::super::Session;
use super::ui::UiFrame;

impl Session {
    /// What stereo 3D is asked for.
    pub(crate) fn stereo_config(&self) -> Option<crate::stereo::Config> {
        crate::stereo::Config::resolve(&self.settings.stereo)
    }

    /// The packed output every screen is drawn under, and whether the eyes are swapped: side by
    /// side, top and bottom or frame-packed, on a title with an eye law (or the title chooser)
    /// and one window.
    /// `None` is one picture on the screen, which an anaglyph and mono are.
    pub(crate) fn packing(&self) -> Option<(Layout, bool)> {
        let config = self.stereo_config()?;
        config.layout.slots((2, 2))?;
        if self.windowed_race() {
            return None;
        }
        // The title chooser belongs to no title, so it follows the player's mode alone.
        let title = match (&self.shell, self.stack.top()) {
            (_, Stage::Launcher(_)) => None,
            (Some(shell), _) => Some(shell.title),
            (None, Stage::Race(stage)) => Some(stage.title),
            (None, _) => return None,
        };
        if title.is_some_and(|title| title.looks.stereo.is_none()) {
            return None;
        }
        Some((config.layout, config.swapped))
    }

    /// Whether the eyes trade places.
    pub(super) fn eyes_swapped(&self) -> bool {
        self.stereo_config().is_some_and(|config| config.swapped)
    }

    /// Where what covers the whole screen is drawn: each half of a packed output, else `whole`.
    pub(super) fn screen_slots(
        &self,
        whole: oag_display::stereo::Rect,
    ) -> Vec<oag_display::stereo::Rect> {
        self.packing()
            .and_then(|(layout, _)| layout.slots(self.gpu.output.size()))
            .map_or_else(|| vec![whole], |slots| slots.to_vec())
    }

    /// The presentation target onto the surface: as it is, or packed for a 3D screen with the
    /// second eye (`right`) in the other half, and the same picture in both without one.
    pub(super) fn composite_frame(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        surface: &wgpu::TextureView,
        right: bool,
        frame: oag_present::upscale::Composite,
    ) {
        let slots = self.packing().and_then(|(layout, swapped)| {
            let [a, b] = layout.slots(self.gpu.output.size())?;
            Some(if swapped { [b, a] } else { [a, b] })
        });
        match slots {
            Some(slots) => self.framebuffer.composite_packed(
                &self.gpu.queue,
                encoder,
                surface,
                (frame.brightness, frame.gamma),
                slots,
                right,
            ),
            None => self.framebuffer.composite(
                &self.gpu.device,
                &self.gpu.queue,
                encoder,
                surface,
                frame,
            ),
        }
    }

    /// The size every stage draws and lays out at: the surface's, except under a frame-packed
    /// output, whose eyes are 1280x720 whatever the window.
    pub(crate) fn canvas_size(&self) -> (u32, u32) {
        let surface = self.gpu.output.size();
        self.packing()
            .map_or(surface, |(layout, _)| layout.canvas(surface))
    }

    /// The canvas point a window point shows: the pointer and fingers map back through the
    /// packing.
    pub(crate) fn to_canvas(&self, x: f64, y: f64) -> (f64, f64) {
        let Some((layout, _)) = self.packing() else {
            return (x, y);
        };
        let (x, y) = layout.to_canvas(self.gpu.output.size(), (x as f32, y as f32));
        (f64::from(x), f64::from(y))
    }

    /// What goes over the resolved scene: once, or once per eye of a stereo frame with that
    /// eye's presentation target, the lock-on sights at the marked craft's depth and the menu
    /// backdrop at its own. Everything else lands at screen depth, at the same place in both.
    ///
    /// **Each eye is submitted on its own.** The eyes differ, and both write the same vertex
    /// and uniform buffers, so two passes in one command buffer would draw the right eye's
    /// data twice.
    pub(super) fn draw_ui_eyes(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        ui: UiFrame,
        stereo: bool,
    ) -> Result<()> {
        if !stereo {
            return self.draw_ui(encoder, ui);
        }
        self.set_ui_eye(Some(Side::Left));
        let drawn = self.draw_ui(encoder, ui);
        let left = std::mem::replace(
            encoder,
            self.gpu
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("right eye"),
                }),
        );
        oag_gpu::split_finish::submit_with_closed(&self.gpu.queue, left.finish());
        let drawn = drawn.and_then(|()| {
            self.set_ui_eye(Some(Side::Right));
            self.framebuffer.swap_eyes();
            let drawn = self.draw_ui(encoder, ui);
            self.framebuffer.swap_eyes();
            drawn
        });
        self.set_ui_eye(None);
        drawn?;
        if self.packing().is_none() {
            self.framebuffer
                .lay_anaglyph(&self.gpu.device, encoder, self.eyes_swapped());
        }
        Ok(())
    }

    /// Tells the race's HUD and the menu backdrop which eye they are drawn for.
    fn set_ui_eye(&mut self, side: Option<Side>) {
        let eye_of = |pair| side.map(|side| Eye { side, pair });
        let backdrop = self.backdrop_pair().and_then(eye_of);
        if let Stage::Race(stage) = self.stack.top() {
            let eye = stage
                .stereo
                .eyes()
                .and_then(|eyes| eye_of(eyes.stereo.pair));
            stage.race.view_state().set_sight_eye(eye);
        }
        if let Some(parked) = self.stack.paused_race_mut() {
            let eye = parked
                .stereo
                .eyes()
                .and_then(|eyes| eye_of(eyes.stereo.pair));
            parked.race.view_state().set_sight_eye(eye);
        }
        if let Some((stage, _)) = self.stack.menus_and_screen_mut() {
            stage.renderer.set_stereo_eye(backdrop.map(|eye| eye.side));
            if let Some(styled) = &mut stage.styled {
                styled.set_eye(backdrop);
            }
        }
    }

    /// The eye pair the menus' animated backdrop is offset by, when stereo is asked for, the
    /// title authors one and a backdrop is showing.
    fn backdrop_pair(&self) -> Option<oag_raceplay::stereo::EyePair> {
        let config = self.stereo_config()?;
        let law = self.shell.as_ref()?.title.looks.stereo?;
        self.stack.menus()?.styled.as_ref()?;
        Some(oag_raceplay::stereo::pair(law.backdrop?, config.strength))
    }

    /// The right eye's target when this frame shows a stereo race, running or parked under the
    /// menus, or menus with a backdrop at depth. `None` draws mono, and a target that would not
    /// build draws mono with a warning.
    pub(super) fn right_eye(&mut self) -> Option<wgpu::TextureView> {
        let config = self.stereo_config();
        let wanted = if self.stack.menus().is_some() {
            if self.stack.paused_race().is_some() {
                self.stack
                    .paused_race_mut()
                    .is_some_and(|parked| parked.set_stereo(config))
            } else {
                !self.windowed_race() && self.backdrop_pair().is_some()
            }
        } else {
            match self.stack.top_mut() {
                Stage::Race(stage) => stage.set_stereo(config),
                _ => false,
            }
        };
        if !wanted {
            return None;
        }
        match self.framebuffer.right_eye_view(&self.gpu.device) {
            Ok(view) => Some(view),
            Err(why) => {
                log::warn!("the right eye's target did not build ({why:#}); drawing mono");
                None
            }
        }
    }
}
