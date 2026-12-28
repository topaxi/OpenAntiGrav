//! Builds a race's EndRace screens on a worker while the race runs.
//!
//! Opening the disc image, reading `EndRace_Definition.xml`, uploading the sprite sheet and
//! building the trophy previews take tens of milliseconds on a desktop and several times that
//! on a handheld, and none of it depends on how the race went. Done on the frame that crosses
//! the line it was the finish-line hitch (`docs/rendering/frame-thread-cpu.md`, "The finish
//! frame"). Here it starts on the race's first frame and the finish only assembles the result.

use log::warn;
use oag_thread::prepared::Prepared;

use crate::app::race_stage::endrace::EndRacePrep;
use crate::app::race_stage::endrace_pure::{Build as PureBuild, PurePrep};
use crate::app::race_stage::endrace_touch::TouchPrep;
use crate::app::stage::Stage;

use super::super::Session;

/// What the worker built, in the dialect of the title's own end-of-race pages.
pub(crate) enum EndRaceBuilt {
    /// Pulse's and HD's screens.
    Disc(Box<EndRacePrep>),
    /// 2048's `RaceSummary` pages.
    Touch(Box<TouchPrep>),
    /// Pure's `Race End *` pages.
    Pure(Box<PurePrep>),
}

/// The inputs only 2048's pages need.
struct TouchArgs {
    front_end: &'static oag_title::FrontEnd,
    space: oag_display::space::Space,
    scales: Vec<(String, f32)>,
}

/// The inputs only Pure's pages need.
struct PureArgs {
    entry: &'static str,
    space: oag_display::space::Space,
}

/// The worker building a race's EndRace screens. Nothing is ever started on the web (wgpu's web
/// types are not `Send`), so every `Option` of it is `None` there.
pub(crate) type Prefetch = Prepared<Option<EndRaceBuilt>>;

/// What the build needs, all owned so the closure can leave the frame thread.
pub(crate) struct EndRacePrepArgs {
    source: String,
    dlc: Vec<std::path::PathBuf>,
    strings: oag_ui::language::StringTable,
    faces: oag_ui_screens::picker::FaceScales,
    grid: [f32; 2],
    globals: Vec<(String, String)>,
    /// The saved `FE Style` (`settings.display.front_end_style`), `None` for the served one.
    style: Option<String>,
    base_sprites: std::sync::Arc<oag_hud::sprite::Sheet>,
    /// `Some` for 2048, whose pages are read and built apart from the disc screens.
    touch: Option<TouchArgs>,
    /// `Some` for Pure, likewise.
    pure: Option<PureArgs>,
    atlas: oag_ui::font::Atlas,
    skin: &'static oag_title::MenuSkin,
    title_font: Option<oag_ui::font::Atlas>,
    buttons_font: Option<oag_ui::font::Atlas>,
    title: &'static oag_title::Title,
    device: wgpu::Device,
    queue: wgpu::Queue,
    format: wgpu::TextureFormat,
    anisotropy: oag_mesh_render::mesh_render::Anisotropy,
    with_trophies: bool,
    /// The race is a 2048 campaign event, whose results screen shows its own groups.
    event: bool,
    cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl EndRacePrepArgs {
    /// The process is exiting or this race's stage is being dropped.
    fn leaving(&self) -> bool {
        oag_thread::gpu_workers::stopping()
            || self.cancel.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Opens the source, reads the screens and builds the GPU side. `None` after saying why:
    /// the caller then keeps the built-in results table for this race.
    pub(crate) fn run(mut self) -> Option<EndRaceBuilt> {
        // Between its phases the worker looks at whether the process is leaving, so an exit
        // does not wait out a disc read and a GPU build nobody will see.
        // Debug builds only: the exit-while-prefetching test holds the worker up so the process
        // is leaving while it runs (`drive_ground_truth`).
        #[cfg(debug_assertions)]
        if let Some(ms) = std::env::var("OAG_TEST_PREFETCH_DELAY_MS")
            .ok()
            .and_then(|ms| ms.parse().ok())
        {
            std::thread::sleep(std::time::Duration::from_millis(ms));
        }
        if self.leaving() {
            return None;
        }
        let oag_source::dlc::Scan {
            pulse: packs,
            pure: pure_packs,
            problems,
            ..
        } = oag_source::dlc::packs_from_defaults(
            &self.dlc,
            &oag_source::cache::default_dlc_cache_dir(),
        );
        for problem in problems {
            warn!("{problem}");
        }
        let mut archives = match oag_source::title::open_source(&self.source, packs, pure_packs) {
            Ok(opened) => opened.archives,
            Err(error) => {
                warn!(
                    "cannot open {} for the EndRace screens: {error:#}",
                    self.source
                );
                return None;
            }
        };
        if self.leaving() {
            return None;
        }
        if let Some(touch) = self.touch.take() {
            return self.run_touch(&mut archives, touch);
        }
        if let Some(pure) = self.pure.take() {
            return self.run_pure(&mut archives, pure);
        }
        let style = crate::front_end_style::ScreenStyle::new(
            &mut archives,
            self.title,
            self.style.as_deref(),
            self.globals
                .iter()
                .map(|(key, value)| (key.as_str(), value.as_str())),
        );
        let global_refs = style.global_refs();
        let mut screens = match crate::endrace::load(
            &mut archives,
            &self.strings,
            self.faces,
            self.grid,
            &self.base_sprites,
            &global_refs,
            self.title,
        ) {
            Ok(screens) => screens,
            Err(error) => {
                // Not "this source has no EndRace screens": the entry name asked for is
                // Pulse's own, and a title that authors its own elsewhere reaches here too.
                // Wipeout HD ships `/data/plugins/frontend/gui/endrace_definition.xml` in
                // five of its seven archives, in a widget vocabulary this build does not
                // read yet - see `oag_ui_screens::shell::endrace::SCREEN_ENTRY`'s own doc.
                warn!(
                    "{error:#} - this title's EndRace screens are not read by this build; \
                     keeping the built-in results table"
                );
                return None;
            }
        };
        let event_groups = self
            .title
            .front_end
            .and_then(|front| front.endrace_style)
            .and_then(|style| style.events)
            .filter(|_| self.event);
        if let Some(groups) = event_groups
            && let Err(error) = crate::endrace::event::apply(
                &mut screens,
                &mut archives,
                &self.strings,
                self.faces,
                self.grid,
                &global_refs,
                groups,
            )
        {
            warn!("{error:#} - keeping the built-in results table for this event");
            return None;
        }
        if self.leaving() {
            return None;
        }
        let field = crate::endrace::dialect(self.title) == Some(oag_title::EndRaceDialect::Field);
        match EndRacePrep::build(
            &self.device,
            &self.queue,
            self.format,
            self.anisotropy,
            self.atlas.clone(),
            screens,
            style,
            self.with_trophies,
        ) {
            Ok(mut prep) => {
                if field {
                    prep.install_faces(
                        &self.device,
                        &self.queue,
                        self.skin,
                        &self.atlas,
                        self.title_font,
                        self.buttons_font,
                    );
                }
                Some(EndRaceBuilt::Disc(Box::new(prep)))
            }
            Err(error) => {
                warn!("cannot build the EndRace screens' own renderer: {error:#}");
                None
            }
        }
    }

    /// Pure's half of [`Self::run`]: the pages' layout, their renderer and the trophies.
    fn run_pure(self, archives: &mut oag_assets::Archives, pure: PureArgs) -> Option<EndRaceBuilt> {
        let global_refs: Vec<(&str, &str)> = self
            .globals
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .collect();
        let screens = match oag_ui_screens::shell::endrace::pure::load(
            archives,
            pure.entry,
            &self.strings,
            self.faces,
            self.grid,
            &global_refs,
        ) {
            Ok(screens) => screens,
            Err(error) => {
                warn!("{error:#} - keeping the built-in results table");
                return None;
            }
        };
        let trophies = crate::endrace::load_pure_trophies(
            archives,
            screens.layout(oag_ui_screens::endrace::pure::Page::Results),
        );
        if self.leaving() {
            return None;
        }
        match PurePrep::build(PureBuild {
            device: &self.device,
            queue: &self.queue,
            format: self.format,
            anisotropy: self.anisotropy,
            screens,
            trophies,
            space: pure.space,
            atlas: self.atlas,
            sprites: &self.base_sprites,
        }) {
            Ok(prep) => Some(EndRaceBuilt::Pure(Box::new(prep))),
            Err(error) => {
                warn!("cannot build Pure's EndRace renderer: {error:#}");
                None
            }
        }
    }

    /// 2048's half of [`Self::run`]: the pages' layout, their sheet and their renderer.
    fn run_touch(
        self,
        archives: &mut oag_assets::Archives,
        touch: TouchArgs,
    ) -> Option<EndRaceBuilt> {
        let global_refs: Vec<(&str, &str)> = self
            .globals
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .collect();
        let screens = match crate::endrace::touch::load(
            archives,
            touch.front_end,
            &self.strings,
            oag_ui_screens::picker::FaceScales::default(),
            self.grid,
            &self.base_sprites,
            &global_refs,
        ) {
            Ok(screens) => screens,
            Err(error) => {
                warn!("{error:#} - keeping the built-in results table");
                return None;
            }
        };
        if self.leaving() {
            return None;
        }
        match TouchPrep::build(
            &self.device,
            &self.queue,
            self.format,
            screens,
            touch.space,
            self.atlas,
            touch.scales,
        ) {
            Ok(prep) => {
                log::debug!("endrace: the touch pages are built");
                Some(EndRaceBuilt::Touch(Box::new(prep)))
            }
            Err(error) => {
                warn!("cannot build the EndRace pages' renderer: {error:#}");
                None
            }
        }
    }
}

impl Session {
    /// The inputs of [`EndRacePrepArgs::run`] for the race on screen, `None` when there is no
    /// shell to read them from (`--race`) or the title names no page file.
    pub(crate) fn endrace_prep_args(&self) -> Option<EndRacePrepArgs> {
        let Stage::Race(stage) = self.stack.top() else {
            return None;
        };
        let shell = self.shell.as_ref()?;
        let race_options = self.race_options.as_ref()?;
        let dialect = crate::endrace::dialect(shell.title);
        let pure = match dialect {
            Some(oag_title::EndRaceDialect::Pure) => Some(PureArgs {
                entry: shell
                    .title
                    .front_end
                    .and_then(|front| front.endrace_entry)?,
                space: shell.space,
            }),
            _ => None,
        };
        let touch = match dialect {
            Some(oag_title::EndRaceDialect::Touch) => {
                shell.title.front_end.map(|front_end| TouchArgs {
                    front_end,
                    space: shell.space,
                    scales: shell.face_scales.clone(),
                })
            }
            _ => None,
        };
        // A campaign event on another disc's circuit swapped `source` to it; the screens
        // are the booted title's, on the disc the event came from.
        // 2048's own events stay on their own disc.
        let source = stage
            .run
            .campaign_home
            .as_ref()
            .filter(|_| touch.is_none() && pure.is_none())
            .map_or_else(|| race_options.source.clone(), |home| home.source.clone());
        Some(EndRacePrepArgs {
            source,
            dlc: race_options.dlc.clone(),
            strings: shell.strings.clone(),
            faces: oag_ui_screens::picker::FaceScales {
                default: oag_ui_screens::picker::FaceScales::default_ratio(
                    shell.font.line_height,
                    shell.menu_font.as_ref().map(|menu| menu.line_height),
                    shell.menu_skin.default_face_is_row_face,
                ),
                ..oag_ui_screens::picker::FaceScales::default()
            },
            grid: [shell.space.size.0, shell.space.size.1],
            globals: shell
                .globals
                .iter()
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect(),
            style: crate::front_end_style::style_of(&self.settings).map(str::to_string),
            base_sprites: std::sync::Arc::clone(&shell.sprites),
            // 2048's pages are set in the front end's own font, the disc screens in the menus'.
            atlas: match (&touch, &shell.menu_font) {
                (None, Some(menu)) => menu.clone(),
                _ => shell.font.clone(),
            },
            touch,
            pure,
            skin: shell.menu_skin,
            title_font: shell.title_font.clone(),
            buttons_font: shell.buttons_font.clone(),
            title: shell.title,
            device: self.gpu.device.clone(),
            queue: self.gpu.queue.clone(),
            format: self.gpu.output.config.format,
            anisotropy: self.anisotropy,
            with_trophies: stage.run.campaign_cell.is_some(),
            event: stage.campaign_2048_event.is_some() || stage.watched_event.is_some(),
            cancel: std::sync::Arc::clone(&stage.endrace_cancel),
        })
    }

    /// Starts the worker that builds this race's EndRace screens, once per race, on the first
    /// frame the race runs. A no-op on every later frame, on a finished race and where there is
    /// nothing to build.
    pub(crate) fn start_endrace_prefetch(&mut self) {
        let Stage::Race(stage) = self.stack.top() else {
            return;
        };
        if stage.endrace_prefetch_started || stage.race.core.sim.finished() {
            return;
        }
        // Not on the web: wgpu's web types belong to the page's thread and the race build runs
        // inline there too (docs/tools/web.md, "Threads"), so the finishing frame builds the
        // screens itself as it did before the prefetch.
        #[cfg(not(target_arch = "wasm32"))]
        {
            let args = self.endrace_prep_args();
            let Stage::Race(stage) = self.stack.top_mut() else {
                return;
            };
            stage.endrace_prefetch =
                args.map(|args| Prepared::spawn_gpu("endrace-prefetch", move || args.run()));
        }
        let Stage::Race(stage) = self.stack.top_mut() else {
            return;
        };
        stage.endrace_prefetch_started = true;
    }

    /// The prepared screens: the worker's when it ran and succeeded, else built here. `None`
    /// when they cannot be built, which has been said already.
    pub(super) fn take_endrace_prep(&mut self) -> Option<EndRaceBuilt> {
        let prefetch = match self.stack.top_mut() {
            Stage::Race(stage) => stage.endrace_prefetch.take(),
            _ => None,
        };
        let build_now = || self.endrace_prep_args()?.run();
        match prefetch {
            Some(prefetch) => prefetch.take_or_else(build_now),
            None => build_now(),
        }
    }
}

#[cfg(test)]
mod tests {
    /// The body of `Session::build_endrace`: the one function that runs on the frame that
    /// crosses the line.
    fn build_endrace_body() -> &'static str {
        let source = include_str!("../endrace.rs");
        let start = source
            .find("pub(crate) fn build_endrace(&mut self)")
            .expect("build_endrace is in endrace.rs");
        let end = source[start..]
            .find("pub(super) fn mark_endrace_unavailable")
            .expect("mark_endrace_unavailable follows it");
        &source[start..start + end]
    }

    /// The finish-line hitch was a disc open, an XML read, a sprite upload and a mesh build on
    /// the finishing frame. They live in [`super::EndRacePrepArgs::run`], which the worker
    /// calls; the finishing frame may only take the result (`take_endrace_prep`).
    #[test]
    fn the_finishing_frame_reads_no_disc_and_builds_no_gpu_resource() {
        let body = build_endrace_body();
        for forbidden in [
            "open_source(",
            "packs_from_defaults(",
            "endrace::load(",
            "Renderer::new(",
            "Preview::new(",
            "read_image(",
            "std::fs::",
        ] {
            assert!(
                !body.contains(forbidden),
                "build_endrace runs on the finishing frame and must not call {forbidden}"
            );
        }
        assert!(
            body.contains("take_endrace_prep()"),
            "the finishing frame takes the prefetched screens"
        );
    }

    /// Pure's finishing-frame branch is a file of its own, held to the same rule.
    #[test]
    fn pures_finishing_frame_reads_no_disc_either() {
        let source = include_str!("pure.rs");
        for forbidden in [
            "open_source(",
            "packs_from_defaults(",
            "pure::load(",
            "Renderer::new(",
            "Preview::new(",
            "std::fs::",
        ] {
            assert!(
                !source.contains(forbidden),
                "build_endrace_pure runs on the finishing frame and must not call {forbidden}"
            );
        }
        assert!(source.contains("take_endrace_prep()"));
    }

    /// The worker's two functions: from `run` to the `impl Session` after them, so a needle
    /// written in these tests cannot satisfy its own search.
    fn worker_body(source: &str) -> &str {
        let run = &source[source.find("pub(crate) fn run(mut self)").unwrap()..];
        &run[..run.find("impl Session {").unwrap()]
    }

    /// The worker's side is where those calls went: if this fails the prefetch builds nothing.
    #[test]
    fn the_worker_does_the_disc_read_and_the_gpu_build() {
        let source = include_str!("prefetch.rs");
        let run = worker_body(source);
        for needed in [
            "open_source(",
            "endrace::load(",
            "EndRacePrep::build(",
            "touch::load(",
            "TouchPrep::build(",
            "endrace::pure::load(",
            "PurePrep::build(",
        ] {
            assert!(
                run.contains(needed),
                "EndRacePrepArgs::run must call {needed}"
            );
        }
    }

    /// 2048's pages are the same hitch on their own path (`build_endrace_touch`): a disc open,
    /// a sprite upload and a renderer on the finishing frame.
    #[test]
    fn the_touch_finishing_frame_reads_no_disc_and_builds_no_gpu_resource() {
        let source = include_str!("touch.rs");
        let start = source
            .find("pub(super) fn build_endrace_touch(&mut self)")
            .expect("build_endrace_touch is in touch.rs");
        let end = source[start..]
            .find("pub(super) fn tick_endrace_touch")
            .expect("tick_endrace_touch follows it");
        let body = &source[start..start + end];
        for forbidden in [
            "open_source(",
            "packs_from_defaults(",
            "read_name(",
            "endrace::touch::load(",
            "load(\n",
            "TouchPrep::build(",
            "Renderer::new(",
            "std::fs::",
        ] {
            assert!(
                !body.contains(forbidden),
                "build_endrace_touch runs on the finishing frame and must not call {forbidden}"
            );
        }
        assert!(
            body.contains("take_endrace_prep()"),
            "the finishing frame takes the prefetched pages"
        );
    }

    /// The saved `FE Style` reaches the screens' colours in the worker and their block corners
    /// in the runtime; without either, a player who chose `HD` still sees Fury's red.
    #[test]
    fn the_saved_front_end_style_reaches_the_live_screens() {
        let source = include_str!("prefetch.rs");
        let run = worker_body(source);
        for needed in ["ScreenStyle::new(", "self.style.as_deref()", "&global_refs"] {
            assert!(run.contains(needed), "EndRacePrepArgs::run: {needed}");
        }
        assert!(
            source.contains("style: crate::front_end_style::style_of(&self.settings)"),
            "the prep takes the saved style"
        );
        assert!(
            include_str!("../../race_stage/endrace.rs")
                .contains("let frame = style.frame(&frame);"),
            "the runtime draws the frame in the style the screens were read in"
        );
        let still = include_str!("../../../capture/endrace_page.rs");
        for needed in ["ScreenStyle::new(", "style.frame(frame)"] {
            assert!(still.contains(needed), "--menu-page: {needed}");
        }
        assert!(
            include_str!("../../../capture.rs").contains("style_of(&options.settings)"),
            "--menu-page takes the saved style"
        );
    }
}
