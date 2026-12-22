//! Stereo 3D in the window: the second eye's target, how the screen is packed and what every
//! layout and pointer reads as the screen's size under it.

use oag_display::stereo::Layout;

use crate::app::stage::Stage;

use super::super::Session;

impl Session {
    /// What stereo 3D is asked for.
    pub(crate) fn stereo_config(&self) -> Option<crate::stereo::Config> {
        crate::stereo::Config::resolve(&self.settings.stereo)
    }

    /// `profile` as the race draws it: sorted by depth while stereo draws two eyes of it
    /// ([`crate::stereo::scenery_sort`]). Applied where the profile is read for drawing and
    /// loading, never to the stored setting.
    pub(crate) fn sort_for_stereo(
        &self,
        mut profile: crate::settings::RenderProfile,
    ) -> crate::settings::RenderProfile {
        let race = match self.stack.top() {
            Stage::Race(stage) => Some(&**stage),
            _ => self.stack.races_under_top().next(),
        };
        let title = self
            .shell
            .as_ref()
            .map(|shell| shell.title)
            .or_else(|| race.map(|stage| stage.title));
        let split = race.is_some_and(|stage| {
            stage.race.view_state().viewport_count() > 1 || stage.race.windowed()
        });
        if let Some(title) = title {
            let stereo = self.stereo_config().is_some() && !split;
            profile.scenery_sort =
                crate::stereo::scenery_sort(profile.scenery_sort, title, stereo);
        }
        profile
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

    /// The right eye's scene target when this frame shows a stereo race, running or parked under
    /// the menus. `None` draws mono, and a target that would not build draws mono with a warning.
    pub(super) fn right_eye(&mut self) -> Option<wgpu::TextureView> {
        let config = self.stereo_config();
        let wanted = if self.stack.menus().is_some() {
            self.stack
                .paused_race_mut()
                .is_some_and(|parked| parked.set_stereo(config))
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
