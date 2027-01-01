//! The screen of a race load, painted once before the load begins: what it shows is
//! `n3ds_drive::loading`'s.

use glam::Mat4;
use n3ds_drive::buttons::substitution;
use n3ds_drive::loading::{self, Still};
use n3ds_drive::ui::Screen;
use oag_ui::quads::{Faces, HudStretch};
use oag_ui_screens::loading::tip_card::GameKind;

use super::*;
use crate::gu;
use crate::pages::{self, Band, sheet_bands};

impl Front {
    /// Paints the screen of a load of `choice` and leaves it on show, the GE idle and nothing of
    /// it held. `seed` picks the tip, and is the load's own, never the race's.
    #[inline(never)]
    pub fn show_loading(&mut self, choice: &Choice, seed: u64) -> Result<(), String> {
        let title = self.offer.title();
        let mut archives = oag_assets::Archives::open(&self.source, title)
            .map_err(|e| format!("the disc: {e}"))?;
        let still = loading::screen(
            &mut archives,
            title,
            &loading::From::Disc(&self.source),
            &loading::Ask {
                strings: &self.strings,
                language: &self.language,
                mode: choice.mode,
                game: if self.resume_campaign.is_some() {
                    GameKind::Campaign
                } else {
                    GameKind::Racebox
                },
                class: &choice.class,
                seed,
                body: self.atlases[BODY].as_ref(),
                title_face: self.atlases[TITLE].as_ref(),
                globals: &self.layout.globals,
                viewport: (gu::WIDTH as f32, gu::HEIGHT as f32),
            },
        )?;
        drop(archives);
        self.paint_loading(&still)
    }

    /// Where the screen's art is missing: the menu's page with the loading word on it.
    #[inline(never)]
    pub fn show_loading_word(&mut self) {
        self.say_loading();
        on_both_buffers(|_| {
            self.draw();
            self.paint_notice();
        });
    }

    /// Draws `still` and shows it.
    fn paint_loading(&mut self, still: &Still) -> Result<(), String> {
        let sheet = sheet_bands(&still.sheet)?;
        let title = self.offer.title();
        let substitution = substitution(title.prompts, self.menu_buttons().glyph_swap);
        // Pulse's body text and words are in the `Default` face, which holds the second slot.
        let primary = if self.atlases[BODY].is_some() {
            BODY
        } else {
            ROWS
        };
        let Some(rows) = self.atlases[primary].as_ref() else {
            return Err("the menu holds no face".into());
        };
        let faces = Faces {
            atlas: rows,
            face_atlas: self.atlases[BODY].as_ref(),
            face_role: self.body_role,
            buttons_atlas: self.atlases[TITLE].as_ref(),
            buttons_role: self.title_role,
            substitution: &substitution,
            hud: HudStretch::default(),
        };
        let mut screen = Screen::default();
        screen.set(&still.list, &faces, 0);
        let glyphs: [&[Band]; 3] = [&self.faces[primary], &self.faces[BODY], &self.faces[TITLE]];
        on_both_buffers(|gpu| {
            gpu.flush();
            pages::submit(
                &screen,
                still.grid,
                [&sheet, glyphs[0], glyphs[1], glyphs[2]],
            );
        });
        Ok(())
    }
}

/// `picture` drawn into both of the screen's buffers and shown, the GE idle afterwards: the
/// load that follows may point the display at either.
fn on_both_buffers(mut picture: impl FnMut(&mut gu::Gpu)) {
    let mut gpu = gu::Gpu::new();
    for _ in 0..2 {
        gpu.begin_frame(0xff00_0000, Mat4::IDENTITY, Mat4::IDENTITY);
        picture(&mut gpu);
        gpu.end_frame();
        gpu.show(true);
    }
    gu::idle();
}
