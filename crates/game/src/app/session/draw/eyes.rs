//! A stereo frame's second eye in the window: the target the race draws it into.

use super::super::Session;

impl Session {
    /// The right eye's scene target when this frame shows a stereo race, running or parked under
    /// the menus. `None` draws mono, and a target that would not build draws mono with a warning.
    pub(super) fn right_eye(&mut self) -> Option<wgpu::TextureView> {
        let wanted = if self.stack.menus().is_some() {
            self.stack
                .paused_race_mut()
                .is_some_and(|parked| parked.stereo_wanted())
        } else {
            match self.stack.top_mut() {
                crate::app::stage::Stage::Race(stage) => stage.stereo_wanted(),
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
