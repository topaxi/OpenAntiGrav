//! The session's reads that were once made on the frame: each is started on a worker, taken on
//! a later frame ([`oag_thread::prepared::Prepared`]) and polled here once a frame
//! (`docs/architecture/frame-thread-reads.md`).

use std::time::Duration;

use oag_thread::prepared::Prepared;
use oag_ui::menu;

use super::Session;

/// The longest a press waits for a short read, half a 60 Hz frame: past it the result lands on a
/// later frame. Chosen.
pub(crate) const PRESS_WAIT: Duration = Duration::from_millis(8);

/// What is being read for the screen on top.
#[derive(Default)]
pub(crate) struct Preps {
    listing: Option<Prepared<Vec<crate::replays::Entry>>>,
    /// The REPLAY row to stand on once the listing lands.
    select: Option<String>,
    watch: Option<PendingWatch>,
    /// A dropped or named screenshot being read (`session::shot_open`).
    pub(crate) shot: Option<(std::path::PathBuf, Prepared<Option<Vec<u8>>>)>,
    /// The player's screen filters being re-read.
    screens: Option<Prepared<(crate::screen::Catalogue, bool)>>,
    shell: Option<Prepared<Result<Reload, String>>>,
    loading: Option<Prepared<crate::loading::Assets>>,
    /// The campaign screens' read, made ahead of them (`session::campaign_read`).
    pub(crate) campaign: Option<super::campaign_read::Read>,
    /// The circuits' records the open campaign's cells scale their AI by
    /// (`Session::resolve_campaign_ai_skill_scale`).
    pub(crate) campaign_stats: Option<super::campaign_read::TrackTimes>,
    /// The home disc's archives, for a cross-disc mod campaign's Ship Select.
    pub(crate) home_archives: Option<(String, crate::app::picker_stage::SharedArchives)>,
    /// A pressed-for campaign screen waiting on that read: whether it is the editor.
    pub(crate) campaign_wanted: Option<bool>,
}

impl Session {
    /// Whether what the last press asked for has yet to show: a campaign screen, a reloaded
    /// front end, a dropped screenshot or Pure's row art, each read on a worker.
    pub(crate) fn screen_pending(&mut self) -> bool {
        let art = matches!(
            self.stack.screen_mut(),
            Some(crate::app::screen_stage::Screen::PureChain(open)) if open.art().is_reading()
        );
        art || self.preps.campaign_wanted.is_some()
            || self.preps.shell.is_some()
            || self.preps.shot.is_some()
    }
}

impl Preps {
    /// Whether anything is still being read.
    /// Whether the front end is being read again.
    pub(crate) fn rereading_menus(&self) -> bool {
        self.shell.is_some()
    }

    pub(crate) fn busy(&self) -> bool {
        let running = |ready: Option<bool>| ready == Some(false);
        running(self.shell.as_ref().map(Prepared::is_ready))
            || running(self.loading.as_ref().map(Prepared::is_ready))
            || self.campaign_wanted.is_some()
            // Until it is taken in, not merely until it has landed: a WATCH pressed before then
            // has no recording under the cursor.
            || self.listing.is_some()
            // A recording WATCH asked for: refused or played only once it is taken in.
            || self.watch.is_some()
    }
}

/// The front end read again, for another language or mod list.
pub(crate) struct Reload {
    pub(crate) shell: crate::boot::Shell,
    pub(crate) title: &'static oag_title::Title,
    /// The loading screen's own assets, read with the new strings.
    pub(crate) loading: crate::loading::Assets,
    /// The menus built again for the language and mods; `None` where there are none to
    /// rebuild or they would not build (said by the worker).
    pub(crate) rebuilt: Option<Rebuilt>,
}

/// What [`crate::menu_tree::rebuilt`] gives.
pub(crate) type Rebuilt = (
    oag_ui::menu::Definition,
    Vec<crate::mods::Listing>,
    crate::campaign::custom::Installed,
    crate::mods::ForLoads,
);

/// What the menus are rebuilt from, besides the shell: the tree is built again for the new
/// language, as a boot builds it, so every mod's rows and the MODS page read it. A `--menu` file
/// has no mods to rebuild and keeps its tree.
pub(crate) struct TreeInputs {
    pub(crate) switches: crate::settings::Mods,
    pub(crate) language: Option<String>,
    pub(crate) updated: bool,
}

/// A listed recording being read for the WATCH row.
struct PendingWatch {
    entry: crate::replays::Entry,
    read: Prepared<Result<oag_replay::Replay, String>>,
}

impl Session {
    /// Takes in the reads that have landed; called once a frame.
    pub(crate) fn poll_preps(&mut self) {
        self.poll_replay_listing();
        self.poll_watch();
        self.poll_shell_reload();
        self.poll_loading_assets();
        self.poll_campaign_read();
        self.poll_shot();
        self.poll_screen_scan();
        self.poll_lent_backdrop();
    }

    /// Puts a lent backdrop on a menu stage that opened before it was read.
    fn poll_lent_backdrop(&mut self) {
        let (Some(shell), Some(stage)) = (&self.shell, self.stack.menus_mut()) else {
            return;
        };
        let Some(assets) = (shell.fury_backdrop.as_ref())
            .filter(|assets| stage.styled.is_none() && assets.lent_landed())
        else {
            return;
        };
        assets.install(&mut stage.renderer, &self.gpu.device, &self.gpu.queue);
        stage.styled = assets.live();
    }

    /// Re-reads the player's screen filters on a worker, unless a re-read is under way: a
    /// preset saved in an editor shows once it lands.
    pub(crate) fn start_screen_scan(&mut self) {
        if self.preps.screens.is_some() || !self.screen_filters.has_directory() {
            return;
        }
        let mut catalogue = self.screen_filters.clone();
        self.preps.screens = Some(Prepared::spawn("screen-scan", move || {
            let changed = catalogue.poll();
            (catalogue, changed)
        }));
    }

    fn poll_screen_scan(&mut self) {
        if !self.preps.screens.as_ref().is_some_and(Prepared::is_ready) {
            return;
        }
        if let Some((catalogue, true)) = self.preps.screens.take().and_then(|mut read| read.take())
        {
            self.screen_filters = catalogue;
        }
    }

    /// Reads the whole front end again on a worker; [`Self::apply_shell_reload`] takes it once
    /// read. A newer ask replaces one still under way.
    pub(crate) fn start_shell_reload(
        &mut self,
        options: crate::boot::Options,
        style: Option<String>,
        tree: Option<TreeInputs>,
    ) {
        self.preps.shell = Some(Prepared::spawn("shell-reload", move || {
            let begun = web_time::Instant::now();
            let (shell, _archives, title) = crate::boot::load_shell_in(&options, style.as_deref())
                .map_err(|e| format!("{e:#}"))?;
            let shell_read = begun.elapsed();
            let loading = crate::loading::Assets::load_for(
                &options.source,
                &shell.strings,
                shell.entries.as_deref(),
                style.as_deref(),
                options.language.as_deref(),
            );
            let loading_read = begun.elapsed();
            let rebuilt = tree.and_then(|tree| {
                crate::menu_tree::rebuilt(
                    &oag_mod::mods_search_path(),
                    &tree.switches,
                    tree.language.as_deref(),
                    title,
                    shell.platform,
                    tree.updated,
                    &shell.strings,
                )
                .map_err(|e| log::error!("could not rebuild the menus for the language: {e:#}"))
                .ok()
            });
            log::debug!(
                "front end read again in {:.0?}: the front end {:.0?}, the loading screen {:.0?}, the menus {:.0?}",
                begun.elapsed(),
                shell_read,
                loading_read - shell_read,
                begun.elapsed() - loading_read,
            );
            Ok(Reload {
                shell,
                title,
                loading,
                rebuilt,
            })
        }));
    }

    fn poll_shell_reload(&mut self) {
        if !self.preps.shell.as_ref().is_some_and(Prepared::is_ready) {
            return;
        }
        // A new style waits until its fade hides the page.
        if (self.stack.menus_mut())
            .and_then(|stage| stage.restyle.as_ref())
            .is_some_and(|fade| !fade.covered())
        {
            return;
        }
        match self.preps.shell.take().and_then(|mut read| read.take()) {
            Some(Ok(reload)) => {
                // Read from the shell this one replaces.
                self.preps.campaign = None;
                self.apply_shell_reload(reload);
            }
            Some(Err(why)) => {
                log::error!("could not reload the menus: {why}");
                if let Some(stage) = self.stack.menus_mut()
                    && let Some(fade) = &mut stage.restyle
                {
                    fade.landed(crate::app::menu_stage::restyle::ground(&stage.frame));
                }
            }
            None => {}
        }
    }

    /// Reads the loading screen's assets on a worker.
    pub(crate) fn start_loading_assets(
        &mut self,
        source: String,
        strings: oag_ui::language::StringTable,
        entries: Option<String>,
        style: Option<String>,
        language: Option<String>,
    ) {
        self.preps.loading = Some(Prepared::spawn("loading-assets", move || {
            crate::loading::Assets::load_for(
                &source,
                &strings,
                entries.as_deref(),
                style.as_deref(),
                language.as_deref(),
            )
        }));
    }

    fn poll_loading_assets(&mut self) {
        if self.preps.loading.as_ref().is_some_and(Prepared::is_ready) {
            self.settle_loading_assets();
        }
    }

    /// Takes the loading screen's assets being read, waiting for them: a load about to show
    /// its screen must not show the styling before this one.
    pub(crate) fn settle_loading_assets(&mut self) {
        if let Some(assets) = self.preps.loading.take().and_then(|mut read| read.take()) {
            oag_raceplay::loader_log::lines(&assets.notes);
            self.loading_assets = assets;
        }
    }

    /// Reads `entry` for the WATCH row on a worker, and watches it once read.
    pub(crate) fn read_then_watch(&mut self, entry: crate::replays::Entry) {
        let path = entry.path.clone();
        let read = Prepared::spawn("replay-read", move || crate::replays::read_in(&path));
        let landed = read.wait_within(PRESS_WAIT);
        self.preps.watch = Some(PendingWatch { entry, read });
        if landed {
            self.poll_watch();
        }
    }

    /// Watches the recording once its read has landed, unless the player has left the menus.
    fn poll_watch(&mut self) {
        if !self.preps.watch.as_ref().is_some_and(|w| w.read.is_ready()) {
            return;
        }
        let Some(PendingWatch { entry, mut read }) = self.preps.watch.take() else {
            return;
        };
        if self.stack.menus().is_none() {
            return;
        }
        let read = read
            .take()
            .unwrap_or_else(|| Err("the file could not be read".to_string()));
        self.watch_read_replay(&entry, read);
    }

    /// Lists the replay folders again on a worker, keeping the row `select` names, and takes the
    /// list at once if it lands within [`PRESS_WAIT`].
    pub(crate) fn refresh_replay_listing(&mut self, select: Option<&str>) {
        let listing = Prepared::spawn("replay-list", || {
            crate::replays::finish_background_keeps();
            crate::replays::list()
        });
        let landed = listing.wait_within(PRESS_WAIT);
        self.preps.listing = Some(listing);
        self.preps.select = select.map(str::to_string);
        if landed {
            self.poll_replay_listing();
        }
    }

    /// Supplies the REPLAY row once the listing has landed.
    fn poll_replay_listing(&mut self) {
        if !self.preps.listing.as_ref().is_some_and(Prepared::is_ready) {
            return;
        }
        let Some(list) = self.preps.listing.take().and_then(|mut read| read.take()) else {
            return;
        };
        self.replay_list = list;
        let select = self.preps.select.take();
        self.supply_replays();
        if let (Some(stage), Some(key)) = (self.stack.menus_mut(), select) {
            stage
                .menu
                .seed(crate::replays::page::SELECTED, &menu::Value::Text(key));
        }
    }

    /// Fills the REPLAY row from the files last listed; it stays on the file it was on.
    pub(crate) fn supply_replays(&mut self) {
        let Some(shell) = self.shell.clone() else {
            return;
        };
        let choices = self.replay_choices(&shell);
        if let Some(stage) = self.stack.menus_mut() {
            stage.menu.supply(menu::ValueSource::Replays, &choices);
        }
    }
}
