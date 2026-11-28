//! The session's half of photo mode's rewind and accumulated shot: moving the race on screen to
//! the tick the rewind row names, and drawing a shot of several frames one frame at a time.
//!
//! The rules are `oag_raceplay::photo::{rewind, shot}`; this is the frame loop around them. A
//! shot runs behind a progress bar and any input abandons it, as 2048's accumulation does
//! (`docs/ghidra/functions/vita-2048-eu-v104/photo-mode.md`, state 3). Each frame is read back
//! from the presentation target before the grade and without the HUD, which is drawn once over the
//! average (`photo_hud`), and the frames are averaged in 16 bits a channel.

use log::{debug, warn};
use oag_gameplay::input::InputSnapshot;
use oag_raceplay::photo::effects;
use oag_raceplay::photo::rewind::Rewind;
use oag_raceplay::photo::shot::{Mover, Shot};
use oag_ui::pointer::Pointer;

use super::photo::Origin;
use crate::app::stage::Stage;
use crate::shot_meta;

/// The stick deflection that abandons a shot under way: 2048's own threshold.
const ABANDON_STICK: f32 = 0.2;

/// The most ticks a full trigger pull moves the REWIND row in a frame (half a second of the
/// race): **chosen, not measured**.
pub(super) const SCRUB_MOST: u32 = 30;

/// A trigger let go below this re-arms the full pull that turns PLAY on.
const PLAY_RELEASE: f32 = 0.5;

/// A shot of several frames under way.
#[derive(Debug)]
pub(super) struct Job {
    shot: Shot,
    /// The frames so far, summed.
    sum: crate::photo::average::Sum,
    path: std::path::PathBuf,
    /// The description and stream of the tick the shot is taken at.
    pending: Option<super::photo_meta::Pending>,
    started: web_time::Instant,
}

impl super::Session {
    /// Moves the race on screen to the tick the rewind row names, when that is not where it
    /// stands.
    pub(super) fn photo_rewind_sync(&mut self) {
        if self
            .photo
            .as_ref()
            .is_some_and(|open| open.origin() == Origin::Viewer)
        {
            self.photo_viewer_sync();
            return;
        }
        let (Stage::Race(stage), Some(open)) = (self.stack.top_mut(), self.photo.as_mut()) else {
            return;
        };
        let Some(photo) = stage.race.photo() else {
            return;
        };
        let target = photo.effects().target_tick();
        if target == open.asked {
            return;
        }
        open.asked = target;
        let Some(keeper) = stage.keeper.as_mut() else {
            return;
        };
        if open.rewind.is_none() {
            open.rewind = Rewind::begin(keeper, &mut stage.race);
        }
        let Some(rewind) = open.rewind.as_mut() else {
            stage
                .race
                .photo_effects(|effects| effects.set_target_tick(effects.live()));
            return;
        };
        let started = web_time::Instant::now();
        let reached = rewind.seek(keeper, &mut stage.race, target);
        debug!(
            "photo mode: rewound to tick {reached} (asked {target}, live {}) in {:?}",
            rewind.live(),
            started.elapsed()
        );
        // With no recording the race stands at a keyframe: the row shows where it really is.
        if reached != target {
            open.asked = reached;
            stage
                .race
                .photo_effects(|effects| effects.set_target_tick(reached));
        }
    }

    /// The viewer's race moved to the tick the rewind row names, by the viewer's own seek: the
    /// scrub is a seek, and the viewer carries on from where it lands.
    fn photo_viewer_sync(&mut self) {
        let (Stage::Race(stage), Some(open), Some(active)) = (
            self.stack.top_mut(),
            self.photo.as_mut(),
            self.viewer.as_mut(),
        ) else {
            return;
        };
        let Some(target) = stage.race.photo().map(|p| p.effects().target_tick()) else {
            return;
        };
        if target == open.asked {
            return;
        }
        active.viewer.seek(&mut stage.race, target);
        stage.race.photo_repose();
        let reached = active.viewer.at();
        debug!("photo mode: the viewer sought to tick {reached} (asked {target})");
        open.asked = reached;
        if reached != target {
            stage
                .race
                .photo_effects(|effects| effects.set_target_tick(reached));
        }
    }

    /// The triggers while the mode is open (ADR-0088): L2 scrubs the REWIND row back and R2 on,
    /// the speed following how far it is pulled; a full pull of R2 turns PLAY on and L2 turns it
    /// off, so the mode has a key for it. Read apart from the buttons, whatever the trigger mode.
    pub(super) fn photo_triggers(&mut self, view: &oag_input::view::ViewReading) {
        use oag_input::view::PLAY_PULL;
        let (Stage::Race(stage), Some(open)) = (self.stack.top_mut(), self.photo.as_mut()) else {
            return;
        };
        let Some(photo) = stage.race.photo() else {
            return;
        };
        if !photo.effects().rewinds() {
            return;
        }
        let playing = photo.effects().playing();
        let full = view.r2 >= PLAY_PULL;
        let edge = full && !open.play_latched;
        if full {
            open.play_latched = true;
        } else if view.r2 < PLAY_RELEASE {
            open.play_latched = false;
        }
        if playing && view.l2 > 0.0 {
            stage
                .race
                .photo_effects(|effects| effects.set_playing(false));
        } else if edge {
            stage
                .race
                .photo_effects(|effects| effects.set_playing(true));
        } else if !playing {
            let pull = view.r2 - view.l2;
            let ticks = effects::scrub_ticks(pull.abs(), SCRUB_MOST);
            if ticks != 0 {
                let ticks = if pull < 0.0 { -ticks } else { ticks };
                stage.race.photo_effects(|effects| effects.scrub(ticks));
            }
        }
    }

    /// One tick of the PLAY row: with it on, the recording plays on from the moment on screen at
    /// the speed it was made, the rewind row following, until it reaches the live tick or the
    /// end of the recording, where the row turns itself off. A live race is moved by its
    /// [`Rewind`] and put back to the bit on leaving; a watched one by the viewer.
    pub(super) fn photo_play_tick(&mut self) {
        let (Stage::Race(stage), Some(open)) = (self.stack.top_mut(), self.photo.as_mut()) else {
            return;
        };
        if !stage.race.photo().is_some_and(|p| p.effects().playing()) {
            return;
        }
        let at = if let Some(active) = self.viewer.as_mut() {
            let viewer = &mut active.viewer;
            viewer.set_playing(true);
            let before = viewer.at();
            let moved = viewer.update(&mut stage.race);
            stage.race.photo_repose();
            let state = viewer.state();
            active.stepping = false;
            (moved != oag_raceplay::viewer::Moved::Still
                && viewer.at() > before
                && state == oag_raceplay::viewer::State::Ready)
                .then(|| viewer.at())
        } else {
            let Some(keeper) = stage.keeper.as_mut() else {
                stage
                    .race
                    .photo_effects(|effects| effects.set_playing(false));
                return;
            };
            if open.rewind.is_none() {
                open.rewind = Rewind::begin(keeper, &mut stage.race);
            }
            open.rewind
                .as_mut()
                .and_then(|rewind| rewind.step(&mut stage.race).then(|| rewind.at()))
        };
        match at {
            Some(at) => {
                open.asked = at;
                stage
                    .race
                    .photo_effects(|effects| effects.set_target_tick(at));
            }
            None => {
                if let Some(active) = self.viewer.as_mut() {
                    active.viewer.set_playing(false);
                }
                stage
                    .race
                    .photo_effects(|effects| effects.set_playing(false));
            }
        }
    }

    /// Whether the player did anything that abandons a shot under way.
    pub(super) fn photo_input_abandons(
        pad: &oag_raceplay::photo::Pad,
        pointer: &Pointer,
        input: &InputSnapshot,
        view: &oag_input::view::ViewReading,
    ) -> bool {
        pad.shot
            || pad.leave
            || pad.help
            || pad.reset
            || pad.previous
            || pad.next
            || pad.touch != oag_raceplay::photo::touch::Touch::default()
            || pointer.clicked
            || pointer.back
            || pointer.drag != (0.0, 0.0)
            || pointer.scroll != 0
            || pointer.zoom != 0
            || pointer.roll != 0
            || input.stick_x.abs() > ABANDON_STICK
            || input.stick_y.abs() > ABANDON_STICK
            || view.right.0.abs() > ABANDON_STICK
            || view.right.1.abs() > ABANDON_STICK
            || view.l2 > ABANDON_STICK
            || view.r2 > ABANDON_STICK
    }

    /// Whether a shot of several frames is under way.
    pub(crate) fn photo_job_running(&self) -> bool {
        self.photo.as_ref().is_some_and(|open| open.job.is_some())
    }

    /// How far a shot of several frames has got: `(frames drawn, frames)`.
    pub(super) fn photo_progress(&self) -> Option<(u32, u32)> {
        let job = self.photo.as_ref()?.job.as_ref()?;
        Some((job.shot.next(), job.shot.plan().frames()))
    }

    /// Begins the shot the mode asks for, written to `path` when it is done. `Err` hands `pending`
    /// back when it is the one frame on screen, which the caller then saves as it always did.
    pub(super) fn start_photo_job(
        &mut self,
        path: &std::path::Path,
        mut pending: Option<super::photo_meta::Pending>,
    ) -> Result<(), Option<super::photo_meta::Pending>> {
        // The field the frames are drawn with, which the lens ring is sized in.
        let rect = oag_display::display::viewport(self.gpu.output.size(), self.aspect());
        let (aspect, setting) = (rect.2 / rect.3, self.settings.graphics.fov);
        let (Stage::Race(stage), Some(open)) = (self.stack.top_mut(), self.photo.as_mut()) else {
            return Err(pending);
        };
        let Some(effects) = stage.race.photo().map(|photo| *photo.effects()) else {
            return Err(pending);
        };
        if effects.blur().is_some()
            && open.rewind.is_none()
            && let Some(keeper) = stage.keeper.as_mut()
        {
            open.rewind = Rewind::begin(keeper, &mut stage.race);
        }
        let resimulates = open.rewind.as_ref().is_some_and(Rewind::resimulates);
        let tick = stage.race.core.sim.world.tick;
        let Some(plan) = stage.race.photo_plan(tick, resimulates, aspect, setting) else {
            return Err(pending);
        };
        // The controls the shot kept: a blur the race cannot draw is not one of them.
        if let Some(pending) = pending.as_mut() {
            pending.meta.picture = Some(shot_meta::Picture::of(&effects, Some(&plan)));
            // A track blur has the camera ride the craft; `--from-png` draws its frames with it.
            if matches!(plan.blur(), Some((effects::Blur::Track, _)))
                && let Some(camera) = pending.meta.camera.as_mut()
            {
                camera.mount = stage.race.photo_mount().as_ref().map(shot_meta::Mount::of);
            }
        }
        debug!(
            "photo mode: a shot of {} frames at tick {tick} (blur {:?}, lens {})",
            plan.frames(),
            plan.blur(),
            plan.has_lens()
        );
        let mover = open.rewind.as_mut().zip(stage.keeper.as_mut());
        let shot = Shot::start(
            plan,
            mover.map(|(rewind, keeper)| Mover { rewind, keeper }),
            &mut stage.race,
        );
        open.job = Some(Job {
            shot,
            sum: crate::photo::average::Sum::default(),
            path: path.to_path_buf(),
            pending,
            started: web_time::Instant::now(),
        });
        Ok(())
    }

    /// Before a frame is drawn: stands the race at the shot's next frame and returns how far
    /// between its ticks to draw it. `None` with no shot under way.
    pub(super) fn photo_job_prepare(&mut self) -> Option<f32> {
        let (Stage::Race(stage), Some(open)) = (self.stack.top_mut(), self.photo.as_mut()) else {
            return None;
        };
        let job = open.job.as_mut()?;
        let mover = open.rewind.as_mut().zip(stage.keeper.as_mut());
        Some(job.shot.prepare(
            mover.map(|(rewind, keeper)| Mover { rewind, keeper }),
            &mut stage.race,
        ))
    }

    /// After a frame is drawn and submitted: takes it into the sum, and writes the picture when
    /// it was the last.
    pub(super) fn photo_job_collect(&mut self) {
        if !self.photo_job_running() {
            return;
        }
        let frame = self.read_photo_output();
        let Some(open) = self.photo.as_mut() else {
            return;
        };
        let Some(job) = open.job.as_mut() else {
            return;
        };
        match frame {
            Ok((pixels, width, height)) => {
                if job.sum.add(&pixels, (width, height)) {
                    job.shot.advance();
                }
            }
            Err(why) => {
                warn!("photo mode: cannot read a frame of the shot: {why:#}");
                self.photo_job_end(false);
                return;
            }
        }
        if job.shot.done() {
            self.photo_job_end(true);
        }
    }

    /// Abandons a shot under way: nothing is written.
    pub(super) fn photo_job_cancel(&mut self) {
        if self.photo_job_running() {
            self.photo_job_end(false);
        }
    }

    /// Ends the shot: the average of its frames is written when `finished`, and the race is put
    /// back at the tick the shot was taken at.
    fn photo_job_end(&mut self, finished: bool) {
        let Some(job) = self.photo.as_mut().and_then(|open| open.job.take()) else {
            return;
        };
        let Job {
            shot,
            sum,
            path,
            pending,
            started,
        } = job;
        let frames = u32::from(finished) * shot.plan().frames();
        if let (Stage::Race(stage), Some(open)) = (self.stack.top_mut(), self.photo.as_mut()) {
            let mover = open.rewind.as_mut().zip(stage.keeper.as_mut());
            shot.finish(
                mover.map(|(rewind, keeper)| Mover { rewind, keeper }),
                &mut stage.race,
            );
        }
        if !finished {
            self.photo_message(crate::photo::strings::CANCELLED);
            return;
        }
        let (pixels, size) = (sum.average(frames), sum.size());
        let averaged = super::photo_hud::Averaged {
            pixels,
            size,
            path,
            pending,
            frames,
            started,
            under_hud: false,
        };
        // The HUD is drawn once over the average, at the tick the shot is taken at, by the
        // frame that follows (`photo_hud`).
        let hud = matches!(self.stack.top(), Stage::Race(stage)
            if stage.race.photo().is_some_and(oag_raceplay::photo::Photo::hud));
        if hud && size == self.framebuffer.output_size() {
            if let Some(open) = self.photo.as_mut() {
                open.averaged = Some(averaged);
            }
        } else {
            self.photo_write_shot(averaged);
        }
    }

    /// Writes a finished shot to its file and says so on the mode's screen.
    pub(super) fn photo_write_shot(&mut self, shot: super::photo_hud::Averaged) {
        let super::photo_hud::Averaged {
            pixels,
            size,
            path,
            pending,
            frames,
            started,
            ..
        } = shot;
        if let Some(open) = self.photo.as_mut() {
            open.clear_redraw_clock();
        }
        let written = match pending {
            Some(pending) => pending.write(&path, size.0, size.1, &pixels),
            None => crate::capture::write_png(&path, size.0, size.1, &pixels),
        };
        match written {
            Ok(()) => {
                debug!(
                    "photo mode: saved {} ({frames} frames in {:?})",
                    path.display(),
                    started.elapsed()
                );
                self.photo_message(crate::photo::saved_word(&path));
            }
            Err(why) => {
                warn!("photo mode: cannot save {}: {why:#}", path.display());
                self.photo_message(crate::photo::strings::FAILED);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Any input abandons a shot of several frames, the modified wheel and
    /// the middle button's included.
    #[test]
    fn a_modified_wheel_and_a_pan_abandon_a_shot_and_nothing_does_not() {
        let abandons = |pointer: Pointer| {
            super::super::Session::photo_input_abandons(
                &oag_raceplay::photo::Pad::default(),
                &pointer,
                &InputSnapshot::default(),
                &oag_input::view::ViewReading::default(),
            )
        };
        assert!(!abandons(Pointer::default()));
        assert!(abandons(Pointer {
            zoom: 1,
            ..Pointer::default()
        }));
        assert!(abandons(Pointer {
            roll: -1,
            ..Pointer::default()
        }));
    }
}
