//! The picked game's picture, held over the screen from the chooser to the boot sequence
//! ([`crate::launcher::route`]): over the load and its screen, then faded out over the intro.

use oag_ui::frontend::Draw;

use crate::app::launcher_stage::LauncherStage;
use crate::app::stage::Stage;

use super::Session;

/// How long the fade takes, in ticks.
const FADE: u32 = 42;
/// How long the loading screen stays hidden before it is let through: past this the player
/// wants to see how far it is.
const PATIENCE: u32 = 360;
/// How long the fade waits for the intro's first picture.
const FIRST_PICTURE: u32 = 60;

pub(crate) struct Cover {
    /// The chooser that was left: its renderer holds the picture.
    stage: Box<LauncherStage>,
    loading: u32,
    waiting: u32,
    fading: Option<u32>,
}

impl Session {
    /// The cover, over whatever is in the presentation target.
    pub(super) fn draw_cover(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        rect: (f32, f32, f32, f32),
    ) {
        if let Some(cover) = &mut self.cover {
            let (renderer, list) = cover.drawn(rect);
            let (device, queue) = (&self.gpu.device, &self.gpu.queue);
            renderer.overlay(
                device,
                queue,
                encoder,
                self.framebuffer.output(),
                &list,
                rect,
            );
        }
    }

    /// Keeps `left` as the cover, if it is a chooser whose picture fills the screen.
    pub(crate) fn keep_cover(&mut self, left: Stage) {
        if let Stage::Launcher(stage) = left
            && stage.launcher.is_leaving()
        {
            self.cover = Some(Cover {
                stage,
                loading: 0,
                waiting: 0,
                fading: None,
            });
        }
    }

    pub(crate) fn tick_cover(&mut self) {
        let notice = self.boot_notice_open();
        let Some(cover) = &mut self.cover else { return };
        if let Some(ticks) = &mut cover.fading {
            *ticks += 1;
            if *ticks >= FADE {
                self.cover = None;
            }
            return;
        }
        let go = match self.stack.top() {
            Stage::Loading(_) => {
                cover.loading += 1;
                notice || cover.loading > PATIENCE
            }
            Stage::Frontend(stage) => {
                cover.waiting += 1;
                stage.feed.is_none() || stage.shown || cover.waiting > FIRST_PICTURE
            }
            _ => true,
        };
        if go {
            cover.fading = Some(0);
        }
    }
}

impl Cover {
    /// The renderer that holds the picture, and what it draws over a window of `viewport`.
    pub(crate) fn drawn(
        &mut self,
        viewport: (f32, f32, f32, f32),
    ) -> (&mut crate::render::Renderer, Vec<Draw>) {
        let gone = self.fading.unwrap_or(0) as f32 / FADE as f32;
        let alpha = 1.0 - gone * gone * (3.0 - 2.0 * gone);
        self.stage.cover(viewport, alpha)
    }
}
