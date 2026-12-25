//! Stereo 3D in the window: the second eye's target, how the screen is packed and what every
//! layout and pointer reads as the screen's size under it.

use oag_display::stereo::Layout;
use oag_raceplay::stereo::{Eye, Side};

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
        let windowed = race.is_some_and(|stage| stage.race.several_windows());
        if let Some(title) = title {
            let stereo = self.stereo_config().is_some() && !windowed;
            profile.scenery_sort = crate::stereo::scenery_sort(profile.scenery_sort, title, stereo);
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
        if self.race_across_windows() {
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

    /// The size every stage lays out at: the surface's, except under a frame-packed
    /// output, whose eyes are 1280x720 whatever the window.
    pub(crate) fn canvas_size(&self) -> (u32, u32) {
        let surface = self.gpu.output.size();
        self.packing()
            .map_or(surface, |(layout, _)| layout.canvas(surface))
    }

    /// The share of the canvas's pixels each eye of a packed output is drawn with: its slot's, as
    /// the rest would only be thrown away. A photo is taken at the whole canvas.
    pub(super) fn eye_fit(&self) -> oag_gpu::fit::Fit {
        let Some((layout, _)) = self.packing().filter(|_| self.photo.is_none()) else {
            return oag_gpu::fit::Fit::WHOLE;
        };
        let surface = self.gpu.output.size();
        let (canvas, eye) = (layout.canvas(surface), layout.eye_size(surface));
        oag_gpu::fit::Fit {
            x: eye.0 as f32 / canvas.0.max(1) as f32,
            y: eye.1 as f32 / canvas.1.max(1) as f32,
        }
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

    /// Tells the race's HUD and glow, the menu backdrop and the ship-select craft which eye
    /// they are drawn for.
    pub(super) fn set_ui_eye(&mut self, side: Option<Side>) {
        let eye_of = |pair| side.map(|side| Eye { side, pair });
        let backdrop = self.backdrop_pair().and_then(eye_of);
        if let Stage::Race(stage) = self.stack.top() {
            let eye = stage
                .stereo
                .eyes()
                .and_then(|eyes| eye_of(eyes.stereo.pair));
            stage.race.view_state().set_hud_eye(eye);
            if let Some(scene) = &stage.scene {
                scene.set_glow_eye(side);
            }
        }
        if let Some(parked) = self.stack.paused_race_mut() {
            let eye = parked
                .stereo
                .eyes()
                .and_then(|eyes| eye_of(eyes.stereo.pair));
            parked.race.view_state().set_hud_eye(eye);
            if let Some(scene) = &parked.scene {
                scene.set_glow_eye(side);
            }
        }
        let share = self
            .stereo_config()
            .map(|config| config.strength.depth_share());
        if let Stage::Loading(stage) = self.stack.top_mut() {
            stage.eye = side.zip(share);
        }
        if let Stage::Launcher(stage) = self.stack.top_mut() {
            stage.eye = side.zip(share);
        }
        let depth = self.backdrop_depth();
        if let Stage::Frontend(stage) = self.stack.top_mut() {
            stage.eye = side.zip(share);
            stage.backdrop_depth = depth;
        }
        let page = self.page_depth();
        let craft = self.craft_pair().and_then(eye_of);
        if let Some(open) = self.stack.pickers_mut() {
            open.picker.set_stereo_eye(craft);
            if let Some(partner) = open.partner.as_deref_mut() {
                partner.set_stereo_eye(craft);
            }
        }
        if let Some((stage, _)) = self.stack.menus_and_screen_mut() {
            stage.eye = side.zip(share);
            stage.page_depth = page;
            stage.renderer.set_stereo_eye(backdrop.map(|eye| eye.side));
            if let Some(styled) = &mut stage.styled {
                styled.set_eye(backdrop);
            }
        }
    }

    /// A frame drawn mono: what only the right eye remembers is dropped.
    pub(super) fn forget_eye_history(&mut self) {
        if let Some((stage, _)) = self.stack.menus_and_screen_mut() {
            stage.renderer.forget_stereo_history();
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

    /// The depth of the looping movie behind the menus, while there is one.
    fn backdrop_depth(&self) -> Option<oag_title::MovieShape> {
        self.backdrop.as_ref()?;
        self.backdrop_shape?.depth
    }

    /// How deep the title's menu page changes go.
    fn page_depth(&self) -> Option<f32> {
        self.shell.as_ref()?.title.looks.stereo?.page_change
    }

    /// The eye pair the ship-select craft is offset by, when stereo is asked for, the title
    /// authors one and the screen on top draws a craft.
    fn craft_pair(&self) -> Option<oag_raceplay::stereo::EyePair> {
        let config = self.stereo_config()?;
        let law = self.shell.as_ref()?.title.looks.stereo?;
        self.stack.pickers()?.picker.draws_craft().then_some(())?;
        Some(oag_raceplay::stereo::pair(law.craft?, config.strength))
    }

    /// The right eye's target when this frame shows a stereo race, running or parked under the
    /// menus, menus with a backdrop, movie, page change or craft at depth, a front-end screen
    /// over a movie at depth, the title chooser, or a loading screen with a wave at depth. `None` draws mono, and a target that would not
    /// build draws mono with a warning.
    pub(super) fn right_eye(&mut self) -> Option<wgpu::TextureView> {
        let config = self.stereo_config();
        let wanted = if let Stage::Loading(stage) = self.stack.top() {
            // With no shell there is no title yet, and nothing is packed.
            config.is_some() && self.shell.is_some() && stage.screen.wave_in_depth()
        } else if self.stack.menus().is_some() {
            if self.stack.paused_race().is_some() {
                self.stack
                    .paused_race_mut()
                    .is_some_and(|parked| parked.set_stereo(config))
            } else {
                !self.race_across_windows()
                    && (self.backdrop_pair().is_some()
                        || self.craft_pair().is_some()
                        || config.is_some()
                            && self
                                .stack
                                .menus()
                                .is_some_and(|menus| menus.draws_at_depth(self.page_depth())))
            }
        } else {
            let movie = config.is_some() && self.shell.is_some() && self.backdrop_depth().is_some();
            match self.stack.top_mut() {
                Stage::Race(stage) => stage.set_stereo(config),
                Stage::Frontend(stage) => movie && stage.shows_backdrop(),
                Stage::Launcher(_) => config.is_some(),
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
