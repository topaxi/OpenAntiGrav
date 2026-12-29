//! What a frame draws over its resolved scene, in the presentation target: the race's HUD, a
//! parked race's HUD under the pause tint and the menus. A stereo frame runs it once per eye,
//! with that eye's targets in place (`oag_present::upscale::Framebuffer::swap_eyes`), so the HUD
//! and the menus land at the same place in both, at screen depth.

use anyhow::Result;
use oag_raceplay::{CallerPass, pilots};

use crate::app::stage::Stage;

use super::super::Session;

/// What [`Session::draw_ui`] needs from the frame `draw` is building.
#[derive(Debug, Clone, Copy)]
pub(super) struct UiFrame {
    /// The aspect rectangle of the presentation target.
    pub(super) rect: (f32, f32, f32, f32),
    pub(super) pose_view: bool,
    pub(super) viewer_hud_off: bool,
    pub(super) photo_job: bool,
    pub(super) menu_alpha: f32,
    pub(super) glow_offset: oag_display::display::GlowOffset,
}

impl Session {
    pub(super) fn draw_ui(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        frame: UiFrame,
    ) -> Result<()> {
        let UiFrame {
            rect,
            pose_view,
            viewer_hud_off,
            photo_job,
            menu_alpha,
            glow_offset,
        } = frame;
        let placed = oag_gpu::fit::viewport(rect);
        // The front end draws here only in 3D, once per eye; mono drew it already.
        if let Stage::Frontend(stage) = self.stack.top_mut()
            && stage.eye.is_some()
        {
            let size = self.framebuffer.output_size();
            stage.render(
                &self.gpu,
                encoder,
                self.framebuffer.output(),
                rect,
                size,
                self.backdrop.as_mut(),
            )?;
        }
        // The chooser too: in 3D only, once per eye.
        if let Stage::Launcher(stage) = self.stack.top_mut()
            && stage.eye.is_some()
        {
            stage.render(&self.gpu, encoder, self.framebuffer.output(), rect);
        }
        // Over the front end and under the loading screen.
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
        if matches!(self.stack.top(), Stage::Loading(_)) {
            // A plain read of settled state, ahead of the borrow of the stage.
            let (phase, progress) = self.loading_progress();
            let waiting = self.waiting_line();
            if let Stage::Loading(stage) = self.stack.top_mut() {
                stage.notice = self
                    .boot_notice
                    .as_ref()
                    .map(|notice| notice.draws(&stage.atlas))
                    .unwrap_or_default();
                stage.notice.extend(waiting);
                let target = self.framebuffer.output();
                stage.render(&self.gpu, encoder, target, rect, phase, &progress);
            }
        }
        if let Stage::Race(stage) = self.stack.top_mut() {
            // The HUD and the Pulse or Pure glow in the order the frame plan lists them.
            for pass in stage.closing() {
                match pass {
                    // `Framebuffer::output_size`, not `self.gpu.output.size()`: the two
                    // usually agree, since `resize_output` above just asked for
                    // exactly that, but not always - a failed reallocation there
                    // keeps the previous, smaller target and only warns, so reading
                    // the size back off the framebuffer is what stays correct on
                    // that path too. `RaceStage::draw_hud`'s `target_size` has to be
                    // `view`'s real size rather than assumed from `gpu.output.config`
                    // internally - see its own doc.
                    // Photo mode draws the race's HUD only when its row is on, and never
                    // the end screens or the track panel: the picture is the view.
                    CallerPass::Hud => {
                        match stage.race.photo().map(oag_raceplay::photo::Photo::hud) {
                            // POSE VIEW: hulls at their recorded poses, no HUD. A viewer whose
                            // SQUARE turned the HUD off draws none either.
                            None if pose_view => {}
                            None if viewer_hud_off => stage.draw_demo_screen(
                                &self.gpu,
                                encoder,
                                self.framebuffer.output(),
                                rect,
                            ),
                            None => stage.draw_hud(
                                &self.gpu,
                                encoder,
                                self.framebuffer.output(),
                                rect,
                                self.framebuffer.output_size(),
                            ),
                            // Every frame of a shot of several leaves the HUD out; the average
                            // has it once.
                            Some(true) if photo_job => {}
                            Some(true) => stage.draw_view_hud(
                                &self.gpu,
                                encoder,
                                self.framebuffer.output(),
                                rect,
                                self.framebuffer.output_size(),
                            ),
                            Some(false) => {}
                        }
                    }
                    CallerPass::BloomComposite => {
                        if let Some(scene) = &stage.scene {
                            scene.composite_bloom(encoder, self.framebuffer.output(), placed);
                        }
                    }
                }
            }
        }
        // A race parked behind the menus has no HUD, except under a pause screen whose title
        // keeps it (dimmed by the tint the menus draw over it); its glow still lands, before
        // the menu rows go on.
        let pause_table = match self.stack.menus() {
            // A title whose pause page is the front end's own list (Pulse) has no view, and its table
            // still says what stays under the tint.
            Some(menu) if menu.pause_scrim.is_some() => menu
                .pause_view
                .as_ref()
                .map(|view| view.table)
                .or_else(|| self.shell.as_ref().and_then(|shell| shell.title.pause_menu)),
            _ => None,
        };
        let hud_under_tint = pause_table.is_some_and(|table| table.hud_under_scrim);
        let song_line_held = pause_table.is_some_and(|table| !table.song_line_under_scrim);
        let in_menus = self.stack.menus().is_some();
        if let Some(parked) = self.stack.paused_race_mut().filter(|_| in_menus) {
            for pass in parked.closing() {
                match pass {
                    CallerPass::Hud if hud_under_tint && self.hud_preview.alpha() <= 0.0 => {
                        if let Some(hud) = &mut parked.hud {
                            hud.hold_song_line(song_line_held);
                        }
                        parked.draw_view_hud(
                            &self.gpu,
                            encoder,
                            self.framebuffer.output(),
                            rect,
                            self.framebuffer.output_size(),
                        );
                        if let Some(hud) = &mut parked.hud {
                            hud.hold_song_line(false);
                        }
                    }
                    CallerPass::Hud => {}
                    CallerPass::BloomComposite => {
                        if let Some(scene) = &parked.scene {
                            scene.composite_bloom(encoder, self.framebuffer.output(), placed);
                        }
                    }
                }
            }
        }

        // **The menus draw here, after the resolve, rather than in the match
        // above.** Every other stage owns the presentation target outright and
        // draws into it first; the menus cannot, because a race parked behind
        // them (`ActivityStack::paused_race`) rendered its own scene into
        // `scene_target` in that same match, and `resolve_scene` above has not
        // run yet at that point in the function - drawing the menu there and
        // resolving the scene here would have the resolve overwrite the rows
        // the menu had just drawn. Waiting until here, in the same slot the
        // HUD already uses, means the menu paints onto whatever the frame
        // already carries: the parked race's resolved picture when one is
        // parked, or nothing when the presentation target was never touched
        // this frame (`has_scene` is `false`) - either way `MenuStage::render`
        // itself decides whether to clear or load, off `ActivityStack::paused_race`.
        // The BUTTONS page's own key-capture prompt, resolved here rather
        // than carried on `MenuStage` itself: the text names the button
        // being rebound, off `Session::awaiting_binding`, and `MenuStage`
        // holds no session state to read that from - the same reason
        // `bound_keys` two lines down is a closure built at this call site
        // rather than a field on the stage. `crate::app::rebind::prompt` is the
        // pure half of this, under its own unit test - this method needs a
        // live `Gpu` to reach at all, which is exactly why that lookup does
        // not live inline here. See `docs/architecture/menus.md`'s Rebinding
        // section for why this prompt exists at all and `MenuStage::render`'s
        // own doc for how it is drawn.
        let binding_prompt = self.awaiting_binding.map(|button| {
            crate::app::rebind::prompt(button, self.shell.as_ref().map(|s| &s.strings))
        });
        let binding_prompt = binding_prompt.or_else(|| self.stereo_button_prompt());
        let paused = self.stack.paused_race().is_some();
        let lobby_line = self.online_page_line();
        if let Some((stage, screen)) = self.stack.menus_and_screen_mut() {
            stage.renderer.set_glow_offset(glow_offset);
            // What the `AXIS` row currently means, read live off the page's
            // own rows - `None` off any page but AI PILOTS. Computed here
            // rather than inside `MenuStage::render`, which holds no
            // `StringTable` of its own; see `pilots::axis_preview_for`'s own
            // doc for why the pure half of this lives in the library crate
            // rather than beside `session::pilot_editor`'s other rows.
            // The ONLINE page says which lobby it is on in the same line.
            let axis_preview =
                pilots::axis_preview_for(&stage.menu, self.shell.as_ref().map(|s| &s.strings))
                    .or_else(|| lobby_line.filter(|_| stage.menu.page().id == "online"));
            // The RECORDS page's own per-class table - `None` off any page
            // but RECORDS, or before a shell has loaded, both of which
            // `crate::app::records_page::table_for` already answers with an
            // empty table rather than a missing one. See that function's
            // own doc.
            let records_table = self
                .shell
                .as_ref()
                .and_then(|shell| {
                    crate::app::records_page::table_for(&stage.menu, shell, &self.records)
                        .or_else(|| {
                            crate::mods::table_for(&stage.menu, &shell.mods, &shell.strings)
                        })
                        .or_else(|| {
                            let cx = crate::app::session::replays::context(
                                shell,
                                &self.custom_tracks,
                                &self.replay_refused,
                                self.settings.replay.record,
                            );
                            crate::replays::page::table_for(&stage.menu, &self.replay_list, &cx)
                        })
                })
                .unwrap_or_default();
            // The footer ticker's own honest rotation, off `Session::records` -
            // `None` shell answers empty, the same "nothing loaded yet" gap
            // `records_table` above already has. See
            // `crate::records::ticker_tips`'s own doc for why this is the
            // one function every reader of this save file rotates through.
            if let Some(shell) = self.shell.as_ref() {
                let from = (
                    shell.title.name,
                    self.records.lifetime(shell.title.name).events(),
                );
                if self
                    .ticker_tips
                    .as_ref()
                    .is_none_or(|(key, _)| *key != from)
                {
                    let tips = crate::records::ticker_tips(
                        shell.ticker.as_ref(),
                        &shell.strings,
                        &self.records,
                        crate::records::session_ticker_seed(),
                    );
                    self.ticker_tips = Some((from, tips));
                }
            }
            let ticker_tips = self
                .ticker_tips
                .as_ref()
                .map_or(&[][..], |(_, tips)| tips.as_slice());
            stage.draw_alpha = menu_alpha;
            stage.render(
                &self.gpu,
                encoder,
                self.framebuffer.output(),
                rect,
                self.backdrop.as_mut(),
                &|button| self.controls.bound_keys(button),
                paused,
                binding_prompt.as_deref(),
                axis_preview.as_deref(),
                &records_table,
                ticker_tips,
                self.framebuffer.output_size(),
                screen,
                &mut self.hud_preview,
            )?;
        }
        Ok(())
    }
}
