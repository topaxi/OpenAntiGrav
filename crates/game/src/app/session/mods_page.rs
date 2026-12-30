//! The MODS pages: opening a mod from the list, and turning one on or off, live.
//!
//! A switch saves `settings::Mods::disabled` and rebuilds what the mods make, the way
//! a boot builds it (`crate::app::prepare::mods_menu` and `crate::app::prepare::finish_definition`):
//! the menu tree with its rows, the MODS listing, the mod campaigns and a two-title race page's
//! mod tracks. The menu model is built again on the new tree with the same
//! [`Session::menu_model`] the menus open with, and reopened where the player stood:
//! the same page, the cursor and scroll window where they were, the list in the order it was
//! entered in, the same mod on the MOD row, BACK leading where it led.
//!
//! Live rather than on the next launch because nothing a mod adds is held past the
//! front end: a race reads its options when it launches, a campaign when it opens. A
//! race parked under the menus (`ActivityStack::paused_race`) keeps what it started with.

use log::{error, info};

use crate::mods;
use oag_ui::menu;

use crate::app::stage::Stage;

use super::Session;

/// The menu tree, the MODS listing and the mod campaigns a rebuild makes.
pub(crate) type Rebuilt = (
    menu::Definition,
    Vec<mods::Listing>,
    crate::campaign::custom::Installed,
    mods::ForLoads,
);

/// A rebuild's inputs, owned.
pub(crate) struct RebuildJob {
    bases: Vec<std::path::PathBuf>,
    switches: crate::settings::Mods,
    language: Option<String>,
    title: &'static oag_title::Title,
    platform: oag_assets::Platform,
    updated: bool,
    strings: oag_ui::language::StringTable,
}

impl RebuildJob {
    /// Reads every mod from disk and builds the tree: the part that touches files.
    pub(crate) fn run(self) -> anyhow::Result<Rebuilt> {
        crate::menu_tree::rebuilt(
            &self.bases,
            &self.switches,
            self.language.as_deref(),
            self.title,
            self.platform,
            self.updated,
            &self.strings,
        )
    }
}

impl Session {
    /// A row of the list: its detail page.
    pub(crate) fn open_mod_item(&mut self, id: &str) {
        let Some(shell) = self.shell.as_ref() else {
            return;
        };
        if let Some(stage) = self.stack.menus_mut() {
            mods::open_item(&mut stage.menu, id, &shell.mods, &shell.strings);
        }
    }

    /// Re-supplies the ENABLED row for the mod the MOD row holds.
    pub(crate) fn resupply_mod_switch(&mut self) {
        let Some(shell) = self.shell.as_ref() else {
            return;
        };
        if let Some(stage) = self.stack.menus_mut() {
            mods::resupply_switch(&mut stage.menu, &shell.mods, &shell.strings);
        }
    }

    /// The MOD row moved: its ENABLED row, and the list's cursor goes with it, so BACK lands
    /// on the mod the page showed.
    pub(crate) fn follow_mod_row(&mut self) {
        self.resupply_mod_switch();
        if let Some(stage) = self.stack.menus_mut()
            && let Some(id) = mods::selection(&stage.menu)
        {
            stage.menu.point_item(mods::PAGE, &id);
        }
    }

    /// The SETTINGS row: walks into the settings page of the mod the MOD row is on, so BACK
    /// lands on the MODS page with the same mod.
    pub(crate) fn open_selected_mod_settings(&mut self) {
        let (Some(shell), Stage::Menu(stage)) = (self.shell.as_ref(), self.stack.top_mut()) else {
            return;
        };
        if let Some(page) = mods::settings_page(&stage.menu, &shell.mods) {
            stage.menu.push(&page);
        }
    }

    /// The ENABLED row moved to `on`: [`Self::switch_mod`] for the mod the MOD row is on.
    pub(crate) fn switch_selected_mod(&mut self, on: bool) {
        let Some(stage) = self.stack.menus() else {
            return;
        };
        if let Some(id) = mods::selection(&stage.menu) {
            self.switch_mod(&id, on);
        }
    }

    /// The ORDER row moved: the mod the MOD row is on goes to `place` in the load order,
    /// saved and rebuilt live.
    pub(crate) fn move_selected_mod(&mut self, place: usize) {
        let (Some(shell), Some(stage)) = (self.shell.as_ref(), self.stack.menus()) else {
            return;
        };
        let Some(id) = mods::selection(&stage.menu) else {
            return;
        };
        if !mods::reorder(&mut self.settings.mods, &shell.mods, &id, place) {
            return;
        }
        info!("mod {id}: moved to place {place} on the MODS page");
        let texture_packs = shell.mods.iter().any(|mod_| mod_.pictures);
        if let Err(e) = self.save_settings() {
            error!("could not save settings: {e:#}");
        }
        if texture_packs {
            self.resupply_language();
        } else {
            self.rebuild_menus(None);
        }
    }

    /// Turns the mod `id` on or off, saves, and rebuilds the menus with it. The built-in and a
    /// mod that never opened do not switch; their row holds one value.
    ///
    /// A texture pack adds no rows but changes the front end's faces, which are built with
    /// the shell, so its switch reloads the shell ([`Session::resupply_language`], which
    /// also builds the tree again) instead of only the menus.
    pub(crate) fn switch_mod(&mut self, id: &str, on: bool) {
        let Some(shell) = self.shell.as_ref() else {
            return;
        };
        let Some((default_enabled, texture_pack)) = shell
            .mods
            .iter()
            .find(|mod_| mod_.id == id && mod_.enabled.is_some())
            .map(|mod_| (mod_.default_enabled, mod_.pictures))
        else {
            return;
        };
        if !mods::switch(&mut self.settings.mods, id, on, default_enabled) {
            self.resupply_mod_switch();
            return;
        }
        info!(
            "mod {id}: turned {} on the MODS page",
            if on { "on" } else { "off" }
        );
        if let Err(e) = self.save_settings() {
            error!("could not save settings: {e:#}");
        }
        if texture_pack {
            self.resupply_language();
        } else {
            self.rebuild_menus(None);
        }
    }

    /// Builds the tree, listing, campaigns and tracks again for the switches in
    /// `self.settings`, and reopens the menus where they were; with `select`, that mod
    /// is on the MOD row. A campaign saved from the editor is found this way.
    pub(super) fn rebuild_menus(&mut self, select: Option<&str>) {
        let Some(job) = self.rebuild_job() else {
            info!("a --menu file has no mods to rebuild; the switch is saved");
            return;
        };
        let built = job.run().map_err(|e| format!("{e:#}"));
        self.apply_rebuilt(built, select);
    }

    /// What a rebuild needs, owned, so it can run on a worker thread. `None` for a
    /// `--menu` file, which has no mods.
    pub(super) fn rebuild_job(&self) -> Option<RebuildJob> {
        let shell = self.shell.as_ref()?;
        let rebuild = shell.rebuild?;
        Some(RebuildJob {
            bases: oag_mod::mods_search_path(),
            switches: self.settings.mods.clone(),
            language: self.settings.language.clone(),
            title: shell.title,
            platform: shell.platform,
            updated: rebuild.updated,
            strings: shell.strings.clone(),
        })
    }

    /// Puts a finished rebuild in place and reopens the menus where they were; with `select`,
    /// that mod is on the MOD row.
    pub(super) fn apply_rebuilt(&mut self, built: Result<Rebuilt, String>, select: Option<&str>) {
        let Some(mut shell) = self.shell.clone() else {
            return;
        };
        let built = match built {
            Ok(built) => built,
            Err(e) => {
                error!(
                    "could not rebuild the menus for the mods: {e}; the change applies from the next launch"
                );
                return;
            }
        };
        self.custom_tracks.set_mod_files(&built.2.tracks);
        shell.adopt_rebuilt(built);
        // Read through the mods' entries as they were.
        self.disc_data = Default::default();
        let Some(mut model) = self.reopened_menu(&shell) else {
            self.shell = Some(shell);
            return;
        };
        if let Some(id) = select {
            mods::reseat(&mut model, id, &shell.mods, &shell.strings);
        }
        if let Some(stage) = self.stack.menus_mut() {
            model.take_over(&stage.menu);
            stage.menu = model;
        }
        self.shell = Some(shell);
        self.resupply_race_modes();
        self.stalled = true;
    }

    /// The menu model built on `shell`'s tree and opened where the open menus stand: the
    /// same pages, the cursor on the same rows, the MOD row on the same mod. `None` when no
    /// menu is open.
    pub(crate) fn reopened_menu(&mut self, shell: &super::Shell) -> Option<menu::Menu> {
        let (model, restored) = self.model_where_stood(shell)?;
        if !restored {
            error!("the rebuilt menus lack a page the player was on");
        }
        Some(model)
    }

    /// A menu model built on `shell`, standing where the open menus stand: the trail of pages
    /// and rows, and the mod the MOD row is on, which no setting holds. `None` when no menu is
    /// open; the flag says whether every page of the trail exists in the new tree. Every rebuild
    /// that keeps the player in place goes through this, so none can forget a row that is stored
    /// nowhere.
    pub(crate) fn model_where_stood(&mut self, shell: &super::Shell) -> Option<(menu::Menu, bool)> {
        let stage = self.stack.menus()?;
        let trail = stage.menu.trail();
        let held = mods::selection(&stage.menu);
        let skin = stage.skin;
        let mut model = self.menu_model(shell, &skin);
        let restored = mods::restore(
            &mut model,
            &trail,
            held.as_deref(),
            &shell.mods,
            &shell.strings,
        );
        Some((model, restored))
    }
}
