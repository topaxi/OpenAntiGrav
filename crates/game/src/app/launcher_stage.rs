//! The disc chooser on screen: the cards or the list, and the renderer that
//! draws it.
//!
//! The one stage that runs before anything has been opened, which is what
//! decides everything about it. There is no disc, so there is no font, no
//! sprite sheet and no title skin - it draws with [`oag_ui::font::Atlas::build`]
//! and, until the cards' art has been read, [`oag_hud::sprite::Sheet::default`]:
//! the same disc-free pair the performance overlay is built from, in the 480x272
//! grid the renderer defaults to. The art is read on a worker
//! ([`crate::launcher::art`]) and swapped in when it lands.

mod adding;

use oag_thread::counter::Counter64;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::launcher::{self, Launcher, art};
use crate::render::Renderer;
use crate::steam;
use oag_disc::vpk::IndexError;
use oag_gameplay::input::Input;
use oag_hud::sprite::Sheet;
use oag_thread::Task;
use oag_ui_screens::shell::launcher::depth;
use oag_ui_screens::shell::launcher::steam::Report;

use crate::app::gpu::Gpu;

/// What the window shows while a player is choosing which image to boot.
pub(crate) struct LauncherStage {
    pub(crate) renderer: Renderer,
    pub(crate) launcher: Launcher,
    /// The source the player settled on, waiting for the top of the next frame.
    ///
    /// Held for one frame rather than acted on where it is raised, for the
    /// reason `Session::frame`'s `Launch Game` check gives for its own
    /// ordering: the load that follows stalls the window for a second or so,
    /// and the frame that shows the row lighting up should be on screen before
    /// it does.
    pub(crate) picked: Option<String>,
    /// The source picked, while its picture grows to fill the screen: [`Self::picked`] after.
    leaving: Option<String>,
    /// The cards' pictures, empty until read.
    sheet: Sheet,
    /// The read in flight.
    art: Option<Task<oag_ui_screens::shell::launcher::art::Loaded>>,
    /// The sources a read has been started for, `None` before the first: that one also brings
    /// the screens' own lettering, which a chooser with no game needs too.
    requested: Option<Vec<String>>,
    /// [`Self::sheet`] has changed and the renderer has not been told.
    upload: bool,
    /// The Steam change in flight, and the id it is for.
    steam: Option<(String, Task<Report>)>,
    /// The `.vpk` indexing in flight.
    index: Option<Index>,
    /// The add flow's workers.
    adding: adding::Jobs,
    /// The mods, read again after one was added, for the run's menus to be built from.
    pub(crate) reloaded: Option<Box<crate::mods::Mods>>,
    /// The player pressed QUIT.
    pub(crate) quit: bool,
    /// The stereo eye this draw is for and the share of the depth it shows, `None` for mono.
    pub(crate) eye: Option<(oag_mesh::stereo::Side, f32)>,
}

/// A worker indexing a `.vpk`'s archives, and what it is watched by.
struct Index {
    task: Task<Result<oag_ui_screens::shell::launcher::Candidate, IndexError>>,
    done: Arc<Counter64>,
    cancel: Arc<AtomicBool>,
    total: u64,
}

impl Drop for LauncherStage {
    fn drop(&mut self) {
        if let Some(running) = &self.index {
            running.cancel.store(true, Ordering::Relaxed);
        }
        self.adding.stop();
    }
}

/// The chooser's reach on a `viewport` taller than its PSP grid (`oag_ui::bands`).
pub(crate) fn reach(viewport: (f32, f32, f32, f32)) -> oag_ui::bands::Reach {
    oag_ui::bands::Reach::unframed(oag_display::space::Space::PSP, viewport)
}

impl LauncherStage {
    pub(crate) fn new(renderer: Renderer, launcher: Launcher) -> Self {
        Self {
            renderer,
            launcher,
            picked: None,
            leaving: None,
            reloaded: None,
            sheet: Sheet::default(),
            art: None,
            requested: None,
            upload: false,
            steam: None,
            index: None,
            adding: adding::Jobs::default(),
            quit: false,
            eye: None,
        }
    }

    /// Whether a card's art is still being read.
    pub(crate) fn reading_art(&self) -> bool {
        self.art.is_some()
            || self.wants_art()
            || self.steam.is_some()
            || self.index.is_some()
            || self.adding.busy()
    }

    /// Takes a finished Steam change, and starts the one the player asked for.
    ///
    /// On a worker: it reads the disc's picture, writes four PNGs and the
    /// shortcut list.
    fn poll_steam(&mut self) {
        if let Some((id, task)) = &mut self.steam
            && task.is_finished()
        {
            let report = match task.join() {
                Some(Ok(report)) => report,
                _ => Report::Failed("the Steam task stopped".into()),
            };
            self.launcher.set_steam_report(id, &report);
            self.steam = None;
        }
        if self.steam.is_none()
            && let Some(request) = self.launcher.take_steam_request()
        {
            let row = self.launcher.steam_candidate(&request).cloned();
            let (id, add) = (request.id.clone(), request.add);
            let task = Task::spawn("steam-shortcut", move || {
                let report = steam_change(&id, add, row.as_ref());
                if let Report::Failed(why) = &report {
                    log::warn!("steam: {why}");
                }
                report
            });
            self.steam = Some((request.id, task));
        }
    }

    /// Cards, with a disc no read has covered: the first frame, a dropped disc,
    /// or one a key has just unlocked.
    fn wants_art(&self) -> bool {
        let Some(requested) = &self.requested else {
            return true;
        };
        self.launcher.is_cards()
            && self
                .launcher
                .art_sources()
                .any(|source| !requested.iter().any(|seen| seen == source))
    }

    /// Starts the pass the player confirmed, reports how far it is, and
    /// boots the file once it is read again.
    fn poll_index(&mut self) {
        if let Some(running) = &mut self.index {
            if self.launcher.index_cancelled() {
                running.cancel.store(true, Ordering::Relaxed);
            }
            let done = running.done.get();
            let percent = done.saturating_mul(100) / running.total.max(1);
            self.launcher.set_index_percent(percent.min(100) as u8);
            if running.task.is_finished() {
                let outcome = match running.task.join() {
                    Some(Ok(outcome)) => outcome,
                    _ => Err(IndexError::Io("the indexing worker stopped".into())),
                };
                self.index = None;
                if let Some(source) = self.launcher.finish_index(outcome) {
                    self.picked = Some(source);
                }
            }
            return;
        }
        let Some(source) = self.launcher.take_index_request() else {
            return;
        };
        let total = self
            .launcher
            .rows()
            .iter()
            .find_map(|row| match row.state {
                oag_ui_screens::shell::launcher::State::NeedsIndex { bytes, .. }
                    if row.source == source =>
                {
                    Some(bytes)
                }
                _ => None,
            })
            .unwrap_or(0);
        let done = Arc::new(Counter64::new(0));
        let cancel = Arc::new(AtomicBool::new(false));
        let (worker_done, worker_cancel) = (done.clone(), cancel.clone());
        let task = Task::spawn("vpk-index", move || {
            let path = std::path::PathBuf::from(&source);
            let watch = oag_disc::vpk::Watch {
                done: &worker_done,
                cancel: &worker_cancel,
            };
            oag_disc::vpk::index_set(&path, watch)?;
            // Read again here: identifying the title mounts the archives.
            Ok(launcher::survey(&[path]).remove(0))
        });
        self.index = Some(Index {
            task,
            done,
            cancel,
            total,
        });
    }

    /// Takes a finished read, and starts one for whatever has none.
    pub(crate) fn poll_art(&mut self) {
        self.poll_steam();
        self.poll_index();
        self.poll_add();
        if let Some(task) = &mut self.art
            && task.is_finished()
        {
            match task.join() {
                Some(Ok(loaded)) => {
                    for (source, name) in loaded.pictures {
                        self.launcher.set_picture(&source, &name);
                    }
                    self.sheet = loaded.sheet;
                    self.upload = true;
                }
                _ => log::warn!("reading the launcher's art failed; the cards show names"),
            }
            self.art = None;
        }
        if self.art.is_none() && self.wants_art() {
            let sources: Vec<String> = if self.launcher.is_cards() {
                self.launcher.art_sources().map(str::to_string).collect()
            } else {
                Vec::new()
            };
            self.requested = Some(sources.clone());
            let route = self.launcher.is_route();
            self.art = Some(Task::spawn("launcher-art", move || {
                art::load(&sources, route)
            }));
        }
    }

    /// One tick: move the cursor, and take a confirmation if one arrives.
    pub(crate) fn update(&mut self, input: &mut Input, back: oag_gameplay::input::Button) {
        if self.picked.is_some() {
            return;
        }
        if self.leaving.is_some() {
            if self.launcher.step_leaving() {
                self.picked = self.leaving.take();
            }
            return;
        }
        let picked = self.launcher.update(input, back);
        self.settle(picked);
    }

    /// Tells the cards how far the window reaches beyond the grid.
    pub(crate) fn set_viewport(&mut self, viewport: (f32, f32, f32, f32)) {
        let reach = reach(viewport);
        let art_read = self.art.is_none() && !self.wants_art();
        self.launcher.set_stage(reach.extra, reach.side, art_read);
    }

    /// The same tick's pointer, on the same terms as [`Self::update`].
    pub(crate) fn pointer(&mut self, pointer: &oag_ui::pointer::Pointer) {
        if self.picked.is_some() || self.leaving.is_some() {
            return;
        }
        let picked = self.launcher.pointer(pointer);
        self.settle(picked);
    }

    /// Boots `picked`, after its picture has filled the screen where the cards do that.
    fn settle(&mut self, picked: Option<String>) {
        if picked.is_some() && self.launcher.leave() {
            self.leaving = picked;
        } else {
            self.picked = picked;
        }
    }

    /// The picked game's picture alone, `alpha` of it, and the renderer that holds it.
    pub(crate) fn cover(
        &mut self,
        viewport: (f32, f32, f32, f32),
        alpha: f32,
    ) -> (&mut crate::render::Renderer, Vec<oag_ui::frontend::Draw>) {
        self.set_viewport(viewport);
        let list = self.launcher.cover(&self.sheet, alpha);
        (&mut self.renderer, list)
    }

    /// Draws the chooser into `target`.
    pub(crate) fn render(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        viewport: (f32, f32, f32, f32),
    ) {
        if std::mem::take(&mut self.upload) {
            self.renderer
                .set_sprites(&gpu.device, &gpu.queue, &self.sheet);
        }
        self.set_viewport(viewport);
        let (mut list, layers) = launcher::draw_layered(&self.launcher, &self.sheet);
        if let Some((side, share)) = self.eye {
            let width = oag_display::space::SCREEN.0 + 2.0 * reach(viewport).side;
            let left = side == oag_mesh::stereo::Side::Left;
            depth::shift(&mut list, &layers, share, width, left);
        }
        self.renderer.render(
            &gpu.device,
            &gpu.queue,
            encoder,
            target,
            &list,
            viewport,
            None,
        );
    }
}

/// One Add or Remove, from a fresh look at the Steam install.
fn steam_change(
    id: &str,
    add: bool,
    row: Option<&oag_ui_screens::shell::launcher::Candidate>,
) -> Report {
    let steam = match steam::connect_here(None) {
        Ok(steam) => steam,
        Err(why) => return Report::Failed(why.to_string()),
    };
    match (add, row) {
        (true, Some(row)) => steam::add(&steam, row),
        (true, None) => Report::Failed("that title is not installed".into()),
        (false, _) => steam::remove(&steam, id),
    }
}
