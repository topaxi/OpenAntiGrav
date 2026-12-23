//! Opening the menus, and what a menu event does.

use anyhow::{Context, Result};
use log::{error, info, warn};

use crate::livery_row::{gated_variant_choices, mode_choices};
use crate::render::{Renderer, VideoFormat};
use crate::{boot, movie, settings};
use oag_display::display;
use oag_raceplay::catalogue;
use oag_ui::{menu, strings};
use oag_ui_screens::marquee;

use crate::app::frontend_stage::HeldFrame;
use crate::app::hints;
use crate::app::menu_stage::{Backdrop, MenuStage, menu_playhead};
use crate::app::run_context::Origin;
use crate::app::stage::{Stage, StageKind};
use crate::app::window::monitor_names;

use super::{Session, picker, queries};

/// Moved to `crate::scoreboard::speed_class_choices`, re-exported here
/// under its own name so every call site in this module (and
/// `crate::app::records_page`, which names this exact path in its own doc)
/// keeps working unchanged. It moved because `crate::capture::menu_page` -
/// the `--menu-page records` still - needs the identical list for the
/// RECORDS page's own per-class table, and this binary's `session` module is
/// not reachable from the library crate that lives in. See that function's
/// own doc for the full reasoning, including the `oag_title::SpeedClasses::
/// is_offered_on_race_page` confinement.
pub(crate) use crate::scoreboard::speed_class_choices;

/// [`speed_class_choices`]' shared tail, so the per-title row and a two-title race page's
/// union spell a class exactly the same way.
pub(super) fn to_choices(names: Vec<&'static str>) -> Vec<menu::Choice> {
    names
        .into_iter()
        .map(|name| menu::Choice::labelled(name.to_lowercase(), name))
        .collect()
}

/// What the ordinary RACE page should actually launch on, given the mode, the stored
/// `race.class` and the title it booted - `None` meaning "leave the previous
/// class in place", the same as an empty stored value always has. A mode with a class of its
/// own ([`oag_race::Mode::fixed_class`]) races it whatever is stored.
///
/// **This exists because a stored `race.class` can name a rung this page does
/// not offer**: a settings file written while a `speed_classes_union` row (every
/// rung [`oag_title::SpeedClasses::is_selectable`] allows, `VECTOR` included
/// when a Pure source is mounted) saved under it, or edited by hand. Such a
/// value is one this page's own row no longer lists (see
/// [`speed_class_choices`]'s confinement to
/// [`oag_title::SpeedClasses::is_offered_on_race_page`]). `Menu::supply`
/// only ever changes the widget's own display index, never the stored
/// setting, so without this check the row would *display* the fallback
/// (`"venom"`) while [`Session::handle_menu`]'s `LaunchRace` arm launched
/// whatever was still in storage (`"vector"`) underneath it - a menu saying
/// one thing and a race doing another, which is exactly the silent mismatch
/// [`oag_title::SpeedClasses::is_selectable`]'s own doc comment forbids.
///
/// Mirrors the CIRCUIT and TEAM fallbacks in the same handler: a stored value
/// this page does not offer races the first one the row does, with a warning,
/// rather than silently keeping the mismatch.
///
/// `title` is `None` only when [`Session::shell`] itself is - unreachable in
/// practice, since there are no menus before a disc has been chosen - and in
/// that case `stored` is carried through unclamped, the same as before this
/// check existed, because there is no row to check it against.
fn resolve_race_page_class(
    title: Option<&'static oag_title::Title>,
    mode: oag_race::Mode,
    stored: &str,
) -> Option<String> {
    let stored = crate::pending_race::raced_class(mode, stored);
    let stored = stored.as_str();
    if stored.is_empty() {
        return None;
    }
    let Some(title) = title else {
        return Some(stored.to_string());
    };
    let choices = speed_class_choices(title);
    let resolved = choices
        .iter()
        .find(|choice| choice.value.eq_ignore_ascii_case(stored))
        .or_else(|| {
            warn!(
                "this page does not offer speed class {stored:?}; racing {} instead, \
                 which is what the menu shows",
                choices
                    .first()
                    .map(|choice| choice.value.as_str())
                    .unwrap_or("this source's own default"),
            );
            choices.first()
        });
    resolved.map(|choice| choice.value.clone())
}

/// Which picture [`Session::open_menus`] should seed the new renderer's
/// planes with.
///
/// **The front end's own held frame on the boot path** (`frontend_held`,
/// only ever `Some` when the stage being replaced is [`crate::app::stage::Stage::Frontend`]).
/// **The menus' own last picture on the `escape` path** (`held_menu_backdrop`,
/// only consulted when `is_race`): the `MenuStage` that showed it is gone by
/// the time a race ends, so `Session::launch_race` moves it out to
/// [`Session::held_menu_backdrop`] before dropping that stage, and this reads
/// it back rather than the stage itself. `None` on every other transition,
/// and also whenever the candidate for the path taken is itself `None` - a
/// source with no backdrop at all seeds nothing on either path.
///
/// **Takes the two candidates and `is_race` rather than `&Stage`
/// itself**, which is what makes this a plain function over data instead of
/// a method that needs a live stage - and a live `Stage::Race` carries a
/// whole GPU scene, which has no business existing just to be matched on in
/// a test. See `main/tests.rs`.
pub(crate) fn backdrop_seed(
    frontend_held: Option<&HeldFrame>,
    is_race: bool,
    held_menu_backdrop: Option<&HeldFrame>,
) -> Option<HeldFrame> {
    let held = if is_race {
        held_menu_backdrop
    } else {
        frontend_held
    };
    held.map(|held| HeldFrame {
        index: held.index,
        picture: held.picture.clone(),
    })
}

mod room_ship;
mod variant;
pub(crate) use variant::combine_variant;

pub(crate) mod team;

impl Session {
    /// Replaces the front end with the menus, seeded from the settings.
    ///
    /// The renderer moves across rather than being rebuilt - it holds the disc's
    /// font atlas and sprite sheet, already uploaded, and a menu row is text and
    /// a rectangle. A stage that is not the front end leaves the menus where
    /// they are, which is what makes this safe to call from the frame loop.
    pub(crate) fn open_menus(&mut self) -> Result<()> {
        self.open_menus_from(None)
    }

    /// [`Self::open_menus`] for a run that ended: one whose origin is the REPLAYS page lands on
    /// it, and one off the 2048 map on the map (ADR-0099, decision 1).
    pub(crate) fn open_menus_from(&mut self, origin: Option<Origin>) -> Result<()> {
        // Every way out of a network race comes through here.
        self.count_network_race();
        // Whatever opens the menus ends photo mode, so a race parked behind them is not held by it.
        self.leave_photo();
        self.stop_rumble();
        self.restore_campaign_home();
        let shell = self
            .shell
            .clone()
            .context("this run has no menus: nothing loaded a font or a sprite sheet")?;
        // Everything below this is a load, and a load is not a frame time.
        self.stalled = true;
        // The skin decides the row pitch, and the pitch decides how many rows a
        // page shows - so the window has to be told before anything scrolls.
        // The face the rows will be drawn in, which is also the face whose
        // line height sets the pitch - so the two are chosen together or the
        // rows would be spaced for a font they are not drawn in.
        let rows_face = shell
            .menu_font
            .clone()
            .unwrap_or_else(|| shell.font.clone());
        // The source's own grid, not the PSP's: HD authors its `FEGlobals` at
        // 1920x1080 and its faces are rasterised for that screen, so the rows
        // are laid out and drawn where the disc says rather than shrunk into
        // another console's coordinates. `Space::PSP` on both PSP titles, where
        // the ratio is exactly 1.0 and nothing moves. See `menu::Skin::new`.
        let mut skin = menu::Skin::new(shell.menu_skin, shell.space, rows_face.line_height);
        // And where that face keeps its ink, for the pointer bands on the
        // selection screens' rows - the renderer below draws them with it.
        skin.set_row_ink(oag_ui::pointer::RowInk::measure(&rows_face));
        // And where its capitals stand, for what sits under the rows (the pause music list).
        skin.set_row_baseline(oag_ui::pointer::RowInk::baseline(&rows_face));
        let model = self.menu_model(&shell, &skin);
        let pause_scrim = shell
            .title
            .pause_menu
            .filter(|_| model.definition().pages[model.definition().root].id == menu::PAUSE_PAGE)
            .map(|pause| pause.scrim_argb);
        let pause_view = pause_scrim.and_then(|_| self.pause_view());
        // **The movie planes are asked for only when there is a movie to put in
        // them.** This used to be unconditionally `None`, on the grounds that
        // wanting them would tie the menus to a stage that had played one; that
        // reasoning still holds and this does not break it. What the menus are
        // tied to is a *movie*, handed to them by whoever built the session, and
        // it is optional - the menus open with no backdrop on a source that has
        // none and on `--no-video`, and draw on black there.
        //
        // **Asked of the feed, not of a `Movie`.** The frames moved onto a decode
        // thread when the session was built, so a `Movie`'s `frames` is `None`
        // by now and testing it would build a renderer with no video pipeline and
        // draw the menus on black - with no error anywhere, and with
        // `--menu-page` still looking right, because that flag goes through the
        // headless capture path and its movie is a different one that kept its
        // frames. See `VideoFormat::of_feed`.
        //
        // **The playhead is carried over the front end's shoulder, not built
        // fresh.** See `menu_playhead`: coming out of the boot sequence there is
        // already one running, and rebuilding it at frame zero is what made the
        // picture jump back to the start of the loop the instant START was
        // pressed. The feed is only restarted when there is nothing to carry -
        // the two share an origin already, and restarting one of them is exactly
        // what would put them at odds.
        let shape = self.backdrop_shape.filter(|_| self.backdrop.is_some());
        let format = self.backdrop.as_ref().map(VideoFormat::of_feed);
        let frames = self.backdrop.as_ref().map_or(0, movie::Feed::len);
        // Cloned before the move below: the renderer takes the atlas to build
        // its own GPU-side texture from, but the stage also wants it plain,
        // to measure a value column's text against. See
        // `MenuStage::text_atlas`.
        let text_atlas = rows_face.clone();
        let mut renderer = Renderer::new(
            &self.gpu.device,
            &self.gpu.queue,
            self.gpu.output.config.format,
            format,
            rows_face,
            &shell.sprites,
        )?;
        // **A fresh `Renderer` is `Space::PSP` until told otherwise**, and the
        // menus are the one stage that never told it. That was right while their
        // every coordinate was this build's own 480x272; it stopped being right
        // when `Skin` started handing back the source's. Both halves move
        // together or neither does - the `screen` uniform normalising a rect and
        // the rect itself have to be in the same grid, and being wrong in the
        // same direction is exactly what made this invisible until a 1920-wide
        // source arrived.
        renderer.set_space(skin.space());
        // The front end's widgets are drawn inside the title's `Safe Area Setting`, as the
        // original's are (`crate::render::inset`); `1.0` on a title without one.
        renderer.set_inset(
            shell
                .title
                .hud_art
                .safe_area_scale(self.settings.graphics.hud_safe_area),
        );
        // The screen title's own face, when this title names a role for it -
        // mirrors `rows_face` above, one widget over. On both PSP titles,
        // whose chrome names no `Title` role, this slot instead carries the
        // `Default`-role atlas so `oag_ui_screens::campaign::footer`'s
        // `Draw::FacedText { role: "Default", .. }` can draw its own body
        // face beside the unchanged `menu`-role primary - see
        // `boot::fonts::face_atlas_slot`'s own doc. See `capture::run`'s own
        // call for why this has to happen on both the live and the headless
        // path.
        boot::fonts::install_faces(
            &mut renderer,
            &self.gpu.device,
            &self.gpu.queue,
            shell.menu_skin,
            &shell.font,
            shell.title_font.clone(),
            shell.buttons_font.clone(),
        );
        // The pause screen's card draws its bold texts in the front end's tile label face.
        if pause_view.as_ref().is_some_and(|view| view.card.is_some()) {
            boot::fonts::install_boot_face(
                &mut renderer,
                &self.gpu.device,
                &self.gpu.queue,
                shell.menu_skin,
                shell.menu_font.as_ref(),
                shell.label_face.as_ref(),
            );
        }
        // The style's backdrop, uploaded once per menu stage the same way the
        // sprite sheet is; the model that moves is built from the same assets.
        if let Some(assets) = &shell.fury_backdrop {
            assets.install(&mut renderer, &self.gpu.device, &self.gpu.queue);
        }
        let styled = shell
            .fury_backdrop
            .as_ref()
            .and_then(|assets| assets.live());
        // **The picture moves across as well as the playhead**, and it has to,
        // because the renderer does not. A fresh `Renderer` is fresh planes:
        // zeroed, which is green rather than black, so the first menu frame
        // would draw its rows on the black fill instead and the picture would
        // only appear once the playhead reached the next decoded frame. That is
        // one to three frames of menu-on-black on every boot - the flicker on
        // the START press. Seeding the planes here closes it, and `shown` is
        // seeded to match so the draw list names the frame that is really in
        // them. **`escape` -> menus carries this too, off `held_menu_backdrop`
        // rather than a live stage** - it carries no playhead, which restarts
        // deliberately (see `menu_playhead`), but the picture that playhead
        // last showed is not lost with it.
        let frontend_held = match self.stack.top() {
            Stage::Frontend(stage) => stage.held_backdrop.as_ref(),
            _ => None,
        };
        let is_race = matches!(self.stack.top(), Stage::Race(_));
        let seed = backdrop_seed(frontend_held, is_race, self.held_menu_backdrop.as_ref());
        if let Some(held) = &seed {
            renderer.upload_frame(&self.gpu.queue, &held.picture)?;
        }
        let seeded = seed.as_ref().map(|held| held.index);
        // Past the last fallible step, so a renderer that could not be built
        // leaves the front end holding its own backdrop rather than stripped of
        // one it is still drawing.
        let carried = match self.stack.top_mut() {
            Stage::Frontend(stage) => stage.frontend.take_backdrop(),
            _ => None,
        };
        if carried.is_none()
            && let Some(feed) = self.backdrop.as_mut()
        {
            feed.restart();
        }
        // A race left for the menus (escape, quit, results) stops its motors with it.
        self.controls.silence_motors();
        // **Finished is excluded deliberately.** A player leaving the results
        // table is not pausing - there is nothing there to resume back into -
        // so that race is discarded exactly as it always was. Only a race still
        // running when `escape` reached here is worth keeping: the menus are
        // pushed over it, and every other stage is replaced.
        // A LAN race is the server's and cannot be parked: leaving it leaves the game.
        // Nor is a benchmark's: leaving it ends the run, whether or not its race had
        // finished (`docs/tools/in-game-benchmark.md`).
        let pauses = self.net.is_none()
            && matches!(self.stack.top(), Stage::Race(stage) if Self::race_parks(stage));
        // Anything over menus already on the stack (a hosted campaign map, a replay watch) ends,
        // and those menus are the ones replaced; with no menus on it the stack is replaced whole.
        if !pauses {
            drop(self.stack.unwind_to(StageKind::Menu));
        }
        let whole = !pauses && !self.stack.menus().is_some();
        let run = self
            .stack
            .top_run()
            .filter(|_| pauses || self.stack.menus().is_some());
        let menus = Stage::Menu(Box::new(MenuStage {
            renderer,
            menu: model,
            skin,
            text_atlas,
            default_atlas: shell.font.clone(),
            stats_atlas: shell
                .buttons_font
                .clone()
                .filter(|_| shell.menu_skin.stats_font.is_some()),
            small_atlas: shell
                .title_font
                .clone()
                .filter(|_| shell.menu_skin.small_font.is_some()),
            pens: crate::boot::fonts::pens_of(shell.menu_skin),
            frame: if pause_view.is_some() {
                // The pause screen keeps the front end's row budget: its hints sit where
                // that frame's footer does.
                oag_ui::menu::Frame {
                    floor: shell.frame.content_bottom(skin.space()),
                    ..shell.frame.without_marks()
                }
            } else if pause_scrim.is_some() {
                shell.frame.without_footer(skin.space().size.1)
            } else {
                shell.frame.clone()
            },
            nav_legend: super::player_name::tagged(
                shell.nav_legend.clone(),
                &self.settings.player,
                shell.title,
            ),
            ticker: shell.ticker.clone(),
            // Free-running from zero on every open, the same choice
            // `CampaignStage::ticker_elapsed` already makes and for the
            // same reason: nothing measured suggests the original resets
            // its phase on a menu open, so there is nothing to seed this
            // from instead.
            ticker_elapsed: 0.0,
            draw_alpha: 1.0,
            second_eye: false,
            change_tail: None,
            step_dt: 0.0,
            pause_scrim: pause_scrim.map(oag_ui::screen::argb_to_rgba),
            pause_view,
            scene_blur: 0.0,
            pad_cursor: true,
            marquee: marquee::Timer::default(),
            // Opening the menus is not a page change: the front end's own
            // hand-off already had its moment, and starting a transition
            // here would zoom the first page in from nothing on every boot.
            change: None,
            // Nothing is being typed or confirmed the instant the menus
            // open, and a prompt carried across a rebuild would be one
            // asking about a page that is no longer on screen.
            prompt: None,
            frontend_glow: shell.title.campaign.frontend_glow.is_some(),
            styled,
            backdrop: shape.map(|shape| Backdrop {
                player: menu_playhead(carried, frames, shape.frame_rate),
                rect: shape.rect,
                shown: seeded,
                held: seed,
            }),
        }));
        if pauses {
            self.stack.push(menus, run);
        } else if whole {
            for gone in self.stack.replace_all(menus, run) {
                // The booted 2048 front end a map event leaves through.
                self.park_campaign_map(gone, false);
            }
        } else {
            drop(self.stack.replace(menus, run));
        }
        let left = self.net.take();
        self.lan = None;
        self.gpu
            .output
            .window
            .set_title(&hints::shell_title(&strings::project_table(
                self.settings.language.as_deref(),
            )));
        // A recording left, or one the rebuild refused, lands on the list it came from.
        if origin == Some(Origin::Replays)
            && let Some(stage) = self.stack.menus_mut()
        {
            stage.menu.push(crate::replays::page::PAGE);
        }
        if origin == Some(Origin::CampaignMap) {
            self.show_campaign_map();
        }
        // An online race that ended lands back in its room.
        self.online_menus_opened(left);
        self.ask_player();
        Ok(())
    }

    /// Puts every setting the menus can edit onto the row that edits it.
    ///
    /// A key nothing edits is reported rather than ignored: it means a setting
    /// exists that a player has no way to change, which is a gap worth seeing in
    /// the log rather than a silent one.
    fn seed_menu(
        &self,
        model: &mut menu::Menu,
        title: &'static oag_title::Title,
        platform: oag_disc::Platform,
    ) {
        let rect = self.scene_rect(self.gpu.output.size());
        for (key, value) in settings::mod_settings::seeds(&self.settings.mod_settings) {
            model.seed(&key, &value);
        }
        for (key, value) in settings::menu_seeds(&self.settings, self.anisotropy, title, platform) {
            // The row reads what the game is drawn at, which under gamescope is not the stored
            // value until the player picks one.
            let value = match (key, &value) {
                // A class the profile has not opened reads as the one the race will run.
                ("race.class", menu::Value::Text(text)) => {
                    menu::Value::Text(crate::unlock::open_class(title, &self.records, text))
                }
                ("graphics.render_scale", _) => {
                    menu::Value::Text(self.render_scale_for(rect).to_string())
                }
                // An unpicked style reads as the one the menus and the loading screen are in.
                ("display.front_end_style", menu::Value::Text(text)) if text.is_empty() => self
                    .loading_assets
                    .style
                    .map_or(value, |style| menu::Value::Text(style.to_string())),
                // An untouched TARGET reads where the disc's own slider opens it.
                ("race.score_target", menu::Value::Text(text)) if text.is_empty() => self
                    .shell
                    .as_ref()
                    .and_then(|shell| shell.score_target_default.clone())
                    .map_or(value, menu::Value::Text),
                // An untouched ZONE TARGET reads the target a Zone Battle races to.
                ("race.zone_target", menu::Value::Text(text)) if text.is_empty() => self
                    .shell
                    .as_ref()
                    .and_then(|shell| shell.zone_target_default.clone())
                    .map_or(value, menu::Value::Text),
                // Offline pages do not list Tournament; a network page is re-seeded with it.
                ("race.mode", menu::Value::Text(_)) if self.settings.race.picks_tournament() => {
                    menu::Value::Text(oag_race::Mode::SingleRace.name().to_string())
                }
                _ => value,
            };
            // Rows this platform drops (`prepare.rs`) are not a gap.
            let dropped = if settings::platform::hidden_rows(oag_mobile::MOBILE).contains(&key) {
                true
            } else if cfg!(target_arch = "wasm32") {
                settings::web::HIDDEN_ROWS.contains(&key) || key == "display.window_size"
            } else {
                settings::web::WEB_ONLY_ROWS.contains(&key)
            };
            // An empty pick is "untouched": the row keeps its list's first entry, and the
            // race box's split rows are dropped on every title that authors no such list.
            let untouched = matches!(&value, menu::Value::Text(text) if text.is_empty());
            if !model.seed(key, &value) && !dropped && !untouched {
                warn!("nothing in the menus edits {key}");
            }
        }
    }

    /// The mode `race.mode` currently names, defaulting the way the menu's
    /// own row does when the setting names one this build does not have -
    /// see `oag_race::Mode::from_name`'s own docs. Used to pick which list
    /// the CIRCUIT row shows; a race actually being launched reads the
    /// resolved [`oag_race::Options::mode`] instead, which additionally
    /// preserves an in-flight value across an unrecognised token rather than
    /// defaulting it.
    pub(crate) fn race_mode(&self) -> oag_race::Mode {
        self.pending_race().mode
    }

    /// The race the selection screens lead to: a campaign cell's own launch options, else the
    /// RACE page's settings ([`crate::pending_race::PendingRace`]).
    ///
    /// A stored mode the title does not offer (a `detonator` on a Pulse whose Detonator data no
    /// mod that is on carries) previews and seeds the default mode, as its launch races it.
    pub(crate) fn pending_race(&self) -> crate::pending_race::PendingRace {
        let launch = self.launch_cell().and(self.race_options.as_ref());
        let mut pending = crate::pending_race::PendingRace::resolve(&self.settings.race, launch);
        if launch.is_none()
            && let Some(shell) = self.shell.as_ref()
        {
            let mode = crate::pending_race::PendingRace::stored_mode(&self.settings.race, |mode| {
                shell.offers_mode(mode)
            });
            pending = crate::pending_race::PendingRace::on_page(mode, &self.settings.race);
            // The previews, lap counts and circuit gate read the class that will be raced.
            if mode.fixed_class().is_none() {
                pending.class =
                    crate::unlock::open_class(shell.title, &self.records, &pending.class);
            }
        }
        pending
    }

    /// Re-supplies the CIRCUIT row from whichever list the current
    /// `race.mode` names, without touching any other row.
    ///
    /// **This is the fix for the menu offering all 24 circuits in Zone
    /// mode.** The row's list was supplied once in [`Self::open_menus`] and
    /// nothing told it again when MODE changed - `Menu::supply` only runs at
    /// menu-open, and a `Menu::seed` on `race.mode` changes what the row is
    /// *set to*, never what it may be set to. Called from
    /// [`Session::apply_setting`] whenever `race.mode` is the setting that
    /// changed, so this is the one other place `ValueSource::Tracks` is
    /// supplied outside a fresh menu build - and it has to pick the same list
    /// [`Self::open_menus`] would have, which is what [`Shell::tracks_for`]
    /// is for.
    ///
    /// A no-op when the menus are not open (no `Stage::Menu`) or nothing has
    /// loaded a shell yet - both real states elsewhere in this module, not
    /// oversights here.
    pub(crate) fn resupply_tracks_for_mode(&mut self) {
        let mode = self.race_mode();
        let Some(shell) = &self.shell else { return };
        let tracks: Vec<menu::Choice> = shell
            .tracks_for(mode)
            .iter()
            .map(|(track, name)| menu::Choice::labelled(&track.id, name))
            .collect();
        if let Some(stage) = self.stack.menus_mut() {
            stage.menu.supply(menu::ValueSource::Tracks, &tracks);
        }
    }

    /// Re-supplies the RACE page's `RULES`, `KILLS` and `TARGET` rows for the mode and rule set
    /// now picked: `RULES` is there in an Eliminator and gone in every other mode, `KILLS` and
    /// `TARGET` follow the rule set, like [`Self::resupply_tracks_for_mode`].
    pub(crate) fn resupply_eliminator_rules(&mut self) {
        let (mode, rules) = (self.race_mode(), self.rules_picked());
        let Some(shell) = &self.shell else { return };
        let title = shell.title;
        let targets = self.room_rules_title().unwrap_or(title);
        let rows = [
            (
                menu::ValueSource::EliminatorRules,
                crate::rules_row::choices(title, mode),
            ),
            (
                menu::ValueSource::KillTargets,
                crate::rules_row::kill_targets(title, mode, rules, &shell.kill_targets),
            ),
            (
                menu::ValueSource::ScoreTargets,
                crate::rules_row::score_targets(targets, mode, rules, &shell.score_targets),
            ),
            (
                menu::ValueSource::ZoneTargets,
                crate::rules_row::zone_targets(targets, mode, &shell.zone_targets),
            ),
        ];
        // An untouched ZONE TARGET stated by the rules in play (no slider of the title's to
        // seed from) reads the target the race runs to.
        let untouched = (self.settings.race.zone_target.is_empty()
            && shell.zone_targets.is_empty())
        .then(|| targets.race.zone_battle.map(|zb| zb.default_target))
        .flatten();
        if let Some(stage) = self.stack.menus_mut() {
            for (source, choices) in rows {
                stage.menu.supply(source, &choices);
            }
            if let Some(default) = untouched {
                stage
                    .menu
                    .seed("race.zone_target", &menu::Value::Text(default.to_string()));
            }
        }
    }

    /// The Eliminator rule set the RULES row holds for the race now picked.
    fn rules_picked(&self) -> oag_title::eliminator::RuleSet {
        self.settings.race.eliminator_rules(self.race_mode())
    }

    /// The RACE page's START, and the join screen's: through the race box's own
    /// screens first - Track Select, then Ship Select - and only straight to
    /// the race on a title that authors neither. See `session::picker`. Wipeout
    /// HD/Fury authors both, in files of their own
    /// (`oag_title::FrontEnd::track_select`/`team_select`), and takes the same
    /// path: `Track Creation` redirects to `Team Selection` by default. Zone
    /// takes the same path, except on a title whose own chain has no team step
    /// in it ([`picker::skips_team_step`]).
    pub(crate) fn start_race_box(&mut self) {
        // The RACE page's own race: a run left over from an abandoned campaign launch must not
        // make the selection screens read its cell's mode ([`Self::pending_race`]).
        self.end_run();
        let skipped = self
            .shell
            .as_ref()
            .is_some_and(|shell| picker::skips_team_step(shell.title, self.race_mode()));
        if self.open_track_picker() || (!skipped && self.open_ship_picker()) {
            return;
        }
        self.launch_from_settings();
    }

    /// Acts on one thing the menus did.
    pub(crate) fn handle_menu(&mut self, event: &menu::MenuEvent) {
        // A split-screen lobby is for the LOCAL MULTIPLAYER flow's RACE page and no
        // other: any menu event outside it means the player is doing something else.
        if !self.multiplayer {
            self.drop_split_lobby();
        }
        match event {
            menu::MenuEvent::Changed { setting, value } => {
                self.apply_setting(setting, value);
                self.apply_pause_setting(setting);
            }
            menu::MenuEvent::Fired(menu::Action::LaunchRace) => self.start_race_box(),
            // The MULTIPLAYER page's LOCAL MULTIPLAYER row (`session::multiplayer`).
            menu::MenuEvent::Fired(menu::Action::OpenMultiplayerLocal) => {
                self.open_multiplayer_local();
            }
            // The LAN page's two rows (`session::lan`).
            menu::MenuEvent::Fired(menu::Action::HostLan) => self.open_lan_host(),
            menu::MenuEvent::Fired(menu::Action::JoinLan) => self.open_lan_join(),
            // The MULTIPLAYER page's ONLINE row and the ONLINE page's two (`session::online`).
            menu::MenuEvent::Fired(menu::Action::OpenOnline) => self.open_online(),
            menu::MenuEvent::Fired(menu::Action::OnlineCreate) => self.open_online_create(),
            menu::MenuEvent::Fired(menu::Action::OnlineHost) => self.open_online_host(),
            menu::MenuEvent::Fired(menu::Action::OnlineJoin) => self.open_online_join(),
            menu::MenuEvent::Fired(menu::Action::OnlineLobby) => self.open_online_lobby(),
            // The OPTIONS page's PLAYER NAME and PLAYER TAG rows (`session::player_name`).
            menu::MenuEvent::Fired(menu::Action::EditPlayerName) => self.edit_player_name(),
            menu::MenuEvent::Fired(menu::Action::EditPlayerTag) => self.edit_player_tag(),
            // A `launch_race` row that names its inputs by setting key (`session::launch_keys`).
            menu::MenuEvent::Launch(keys) => self.launch_keyed(keys),
            // QUIT always quits, parked race or not - it is a row a player
            // chose deliberately, not a fall-through.
            menu::MenuEvent::Fired(menu::Action::Quit) => {
                self.quit = true;
            }
            // The pause menu's PHOTO MODE row (`session::photo`).
            menu::MenuEvent::Fired(menu::Action::PhotoMode) => self.open_photo_from_menu(),
            // The extras' BENCHMARK row opens the BENCHMARK OPTIONS page; its START BENCHMARK row flies the run (`session::benchmark`).
            menu::MenuEvent::Fired(menu::Action::Benchmark) => self.open_benchmark_options(),
            menu::MenuEvent::Fired(menu::Action::BenchmarkStart) => {
                self.start_benchmark_from_menu()
            }
            // The pause menu's RESTART RACE and QUIT RACE rows (`session::pause_menu`).
            menu::MenuEvent::Fired(menu::Action::RestartRace) => self.restart_parked_race(),
            menu::MenuEvent::Fired(menu::Action::QuitRace) => self.quit_parked_race(),
            menu::MenuEvent::Fired(menu::Action::EndSession) => self.end_parked_session(),
            // The REPLAYS page's three rows (`session::replays`).
            menu::MenuEvent::Fired(menu::Action::WatchReplay) => self.watch_selected_replay(),
            menu::MenuEvent::Fired(menu::Action::KeepReplay) => self.keep_selected_replay(),
            menu::MenuEvent::Fired(menu::Action::ExportReplay) => self.export_selected_replay(),
            menu::MenuEvent::Fired(menu::Action::DeleteReplay) => self.delete_selected_replay(),
            // The MODS page's SETTINGS row (`session::mods_page`).
            menu::MenuEvent::Fired(menu::Action::OpenModSettings) => {
                self.open_selected_mod_settings();
            }
            // A row of the MODS list or the LICENCES list (`session::licences`).
            menu::MenuEvent::OpenItem(id) => self.open_list_item(id),
            // The AI PILOTS page's own two actions - see `super::pilot_editor`.
            menu::MenuEvent::Fired(menu::Action::SavePilot) => self.save_pilot(),
            menu::MenuEvent::Fired(menu::Action::NewPilot) => self.new_pilot(),
            // Both open a modal prompt rather than doing anything: what they
            // fire is `MenuStage::prompt`, and `Session::finish_prompt` acts
            // on the answer. See `session::pilot_editor`.
            menu::MenuEvent::Fired(menu::Action::RenamePilot) => self.rename_pilot(),
            menu::MenuEvent::Fired(menu::Action::DeletePilot) => self.delete_pilot(),
            // RACE CAMPAIGN - see `session::campaign`.
            menu::MenuEvent::Fired(menu::Action::OpenCampaign) => {
                self.custom_campaign = None;
                self.request_campaign(false);
            }
            // The campaign picker's NEW CAMPAIGN row (`session::campaign_editor`).
            menu::MenuEvent::Fired(menu::Action::OpenCampaignEditor) => self.open_campaign_editor(),
            // A row of the campaign picker: the row's id names the mod campaign.
            menu::MenuEvent::Fired(menu::Action::OpenCustomCampaign) => {
                let key = match self.stack.top() {
                    Stage::Menu(stage) => stage
                        .menu
                        .page()
                        .meta
                        .get(stage.menu.selected())
                        .and_then(|meta| meta.id.as_deref())
                        .and_then(|id| id.strip_prefix(menu::CUSTOM_CAMPAIGN_ROW))
                        .map(str::to_string),
                    _ => None,
                };
                self.custom_campaign = key;
                self.request_campaign(false);
            }
            // Backing out of the root page used to always mean the same thing
            // as QUIT: there was nothing behind the menus to go back to. Now
            // there can be - a race `escape` parked rather than discarded -
            // and backing all the way out is the fourth place `escape`'s own
            // "one rule, three places it lands" doc comment lands: resuming
            // it, the same way stepping back onto a page still under it just
            // shows that page. Only when nothing is parked does this still
            // mean the desktop is behind the root page, exactly as before.
            // Back off a page the mode grid opened; with no grid kept, the root stands.
            menu::MenuEvent::LeftWalkedIn => self.show_campaign_map(),
            menu::MenuEvent::Closed => {
                if self.stack.paused_race().is_some() {
                    // The pause screen's music pick plays on a resume, not on PHOTO MODE, which
                    // leaves the race frozen (`docs/ui/pause-menu.md`, "Pulse").
                    self.take_pause_music_pick();
                    self.resume_race();
                } else if self.grid_is_parked() {
                    // 2048's menus are entered from its mode grid, which Back at their root
                    // returns to; nothing else leaves the game from here.
                    self.show_campaign_map();
                } else {
                    self.quit = true;
                }
            }
        }
    }

    // `Session::resume_race` and `Session::escape` are their own file now -
    // `session/escape.rs` - under the 1,000-line rule in
    // `scripts/check-file-size.py`. A move, with no behaviour change; see
    // that file's own doc for why it is the natural seam, not an arbitrary
    // cut.
}

impl Session {
    /// Starts the race the `race.*` settings describe - what the RACE page's
    /// START row did outright before the selection screens sat between.
    pub(crate) fn launch_from_settings(&mut self) {
        self.launch_race_box(None);
    }

    /// [`Self::launch_from_settings`], with the first player's team, variant and livery read from
    /// `lead` instead of the settings where it is given (the shared split Ship Select keeps its
    /// own rows).
    pub(crate) fn launch_race_box(&mut self, lead: Option<&crate::settings::Race>) {
        // The stored id names a *race*, and only this source can say
        // which file that is.
        //
        // **A source that does not offer the stored circuit races the
        // first one it *does* offer**, which is what the menu is already
        // showing. Keeping the previous option instead - which is what
        // this did - meant the menu displayed one circuit and the race
        // loaded another: `Menu::supply` resets the visible row to index
        // 0 when the stored id is gone, and nothing told the options.
        // The failure was then a missing archive entry naming a circuit
        // that was never on screen.
        //
        // Not a Pure bug, though Pure is where it became unmissable (no
        // circuit id is shared between the titles, so *every* stored
        // Pulse circuit misses): a settings file naming a pack circuit
        // the player no longer has takes the same path on Pulse.
        // Taken out and put back rather than reached through, so the
        // settings below can be read while it is being written. There
        // are no menus before a disc has been chosen, so the `None`
        // here is unreachable in practice and says so rather than
        // unwrapping.
        // A new run (ADR-0099). Defensive on the ordinary path: a campaign launch abandoned
        // mid-`Team Selection` (`Session::handle_picker`'s `Kind::Ship` `Event::Back` arm)
        // already ended its run, but ending it here too means a RACE-page launch can never
        // inherit a stale cell whatever path reached this function.
        self.end_run();
        self.note_racebox_ai();
        let Some(mut race_options) = self.race_options.take() else {
            warn!("no disc image has been chosen yet, so there is nothing to race");
            return;
        };
        self.inherit_cli_foreign_track(&mut race_options);
        team::forget_add_on_craft(&mut race_options);
        // The campaign writes both fields - see
        // `Session::launch_campaign_cell` - and a RACE-page launch must
        // never inherit one left over from a campaign cell that was backed
        // out of before racing. The kill and score targets are then set from
        // the KILLS and TARGET rows below.
        race_options.eliminator_kill_target = None;
        race_options.eliminator_score_target = None;
        race_options.eliminator_rules = oag_title::eliminator::RuleSet::Native;
        race_options.laps_override = None;
        // Resolved before the circuit below, and out of its usual
        // order beneath the class and difficulty rows: which list a
        // stored circuit is checked against - the race one or the
        // Zone one - depends on it, the same way the CIRCUIT row
        // itself switches lists on this setting. An unrecognised
        // token leaves the previous mode in place rather than
        // substituting one, so a settings file from a build with a
        // mode this one does not have still races - and still checks
        // the circuit against whichever list that leftover mode
        // implies.
        // A mode this title does not offer (a stored `detonator` on a Pulse whose Detonator
        // data no mod that is on carries) is refused the same way, with a line saying so.
        if let Some(mode) = self.settings.race.page_mode() {
            match self.shell.as_ref() {
                Some(shell) if !shell.offers_mode(mode) => log::warn!(
                    "race.mode {:?} is not a mode {} offers; racing {} instead",
                    mode.name(),
                    shell.title.name,
                    race_options.mode.name()
                ),
                _ => race_options.mode = mode,
            }
        }
        // **A stored mode that takes fewer people than are seated does not launch.** Head to
        // Head is two craft ([`oag_race::Mode::max_people`], chosen, not measured), and the
        // MODE row only dims it ([`oag_ui::menu::cap_modes`]): a stored pick survives the
        // join screen, so a third person can reach START with it. The race falls back to a
        // Single Race, the mode whose field the people fill, and says so in the log; the
        // stored setting is left alone, so the pick returns with fewer people.
        let seated = self
            .split_lobby
            .as_ref()
            .map_or(1, oag_input::lobby::Lobby::count);
        race_options.mode = mode_for_people(race_options.mode, seated);
        // The ZONE TARGET row's pick, for a Zone Battle only; untouched races the title's default.
        race_options.zone_battle_target = self.settings.race.zone_battle_target(race_options.mode);
        // The WEAPONS row's pick, for a single race whose page has the row.
        let stored = self.settings.race.weapons_override(race_options.mode);
        race_options.weapons_override = self
            .shell
            .as_ref()
            .and_then(|shell| crate::rules_row::weapons_pick(&shell.weapons, stored));
        // The RULES row's pick, for an Eliminator on a title that offers one.
        let picked = self.settings.race.eliminator_rules(race_options.mode);
        race_options.eliminator_rules = self.shell.as_ref().map_or(picked, |shell| {
            crate::rules_row::rules_in_play(shell.title, race_options.mode, picked)
        });
        // The KILLS row's pick, for an Eliminator whose page offers it.
        let stored = self.settings.race.eliminator_kill_target(race_options.mode);
        race_options.eliminator_kill_target = self.shell.as_ref().and_then(|shell| {
            crate::rules_row::kill_pick(
                shell.title,
                race_options.mode,
                race_options.eliminator_rules,
                &shell.kill_targets,
                stored,
            )
        });
        // The TARGET row's pick, for an Eliminator only. A stored value this disc's slider does
        // not step through (a hand edit, a pick from another source) races the minimum, as the
        // row shows.
        let network = self.lan_hosting_settings() || self.online_creating();
        let mode = race_options.mode;
        race_options.eliminator_score_target = self.shell.as_ref().and_then(|shell| {
            let offered = crate::rules_row::score_targets(
                self.room_rules_title().unwrap_or(shell.title),
                mode,
                race_options.eliminator_rules,
                &shell.score_targets,
            );
            crate::rules_row::score_pick(
                &offered,
                self.settings.race.eliminator_score_target(mode),
                shell.score_target_default.as_deref(),
                network && mode == oag_race::Mode::Eliminator,
            )
        });
        let chosen = self.shell.as_ref().and_then(|shell| {
            shell
                .track(race_options.mode, &self.settings.race.track)
                .or_else(|| {
                    warn!(
                        "this source does not offer {:?}; racing the first \
                                 circuit it does offer, which is what the menu shows",
                        self.settings.race.track
                    );
                    shell
                        .tracks_for(race_options.mode)
                        .first()
                        .map(|(track, _)| track)
                })
                .map(catalogue::Track::entry_name)
        });
        match chosen {
            Some(entry) => race_options.track = Some(entry),
            None => warn!(
                "this source offers no circuit at all; racing whatever was \
                         already selected"
            ),
        }
        // The same shape as the circuit above, and needed for the same
        // reason now that the roster is what this source offers rather
        // than a fixed list: a stored team can be one only a
        // downloadable pack carries, and a boot that did not find the
        // pack drops it. `Menu::supply` resets the row silently when
        // that happens, so without this check the menu would show one
        // team and the race would attempt another - failing at the
        // archive with a message naming a team that is not on screen.
        // `team` and `title` together, in the same call: VARIANT
        // combines with whichever title's own axis this is. Shared with the
        // campaign's own launch - see `team::apply_race_team`.
        match lead {
            Some(race) => self.apply_team_of(race, &mut race_options),
            None if self.picks_for_a_room() => {
                let race = self.room_race();
                self.apply_team_of(&race, &mut race_options);
            }
            None => {
                if let Some(shell) = self.shell.as_ref() {
                    self.settings.race.note_native(shell.title.race);
                }
                self.apply_team_of(&self.settings.race, &mut race_options);
            }
        }
        // Carried as a **name**, and checked against this page's own
        // row - see [`resolve_race_page_class`] for why: `race.class`
        // is one setting shared with a two-title race page, so a class settled
        // there (`VECTOR`, offered only in a two-title race) can sit in storage
        // while this page's row was never on it. An empty setting
        // still leaves the previous class in place, as it always did.
        // A class the profile has not opened races as the page's first.
        let title = self.shell.as_ref().map(|shell| shell.title);
        let picked = title.map_or_else(
            || self.settings.race.class.trim().to_string(),
            |title| {
                crate::unlock::open_class(title, &self.records, self.settings.race.class.trim())
            },
        );
        if let Some(class) = resolve_race_page_class(title, race_options.mode, &picked) {
            race_options.class = class;
        }
        race_options.no_driver_for_class =
            !oag_ai::coverage::project_driver_covers(&race_options.class);
        // The mode itself was already resolved above, before the
        // circuit - see the comment there.
        // Same shape again: an unrecognised level leaves the previous
        // one in place rather than substituting a default mid-session.
        if let Some(difficulty) = oag_ai::Difficulty::from_name(&self.settings.ai.difficulty) {
            race_options.difficulty = difficulty;
        }
        info!(
            "loading {}",
            race_options
                .track
                .as_deref()
                .unwrap_or("this source's own default circuit")
        );
        // The join screen's players need a grid to race against, the way
        // `--players N` forces one (`Session::prepare`): a Time Trial fields
        // nobody, and `split_screen::apply` would settle on one view.
        if self.split_lobby.is_some() {
            race_options.opponents = true;
        }
        // What the people seated after the first picked, each on their own
        // Ship Select; empty for a race of one, which clears a stale list.
        race_options.seat_picks = std::mem::take(&mut self.split_picks)
            .into_iter()
            .map(|choice| choice.pick)
            .collect();
        // Back before the load, which reads it.
        self.race_options = Some(race_options);
        self.finish_launch();
    }

    /// [`Self::launch_race`], plus the same hand-off report on success and
    /// the same non-fatal log on failure every launcher wants - the RACE
    /// page's own [`Self::launch_from_settings`] above and a campaign cell's
    /// [`Self::launch_campaign_cell`] (`crate::app::session::campaign`)
    /// alike. Neither builds `self.race_options` here: by the time either
    /// calls this, it is already exactly what should load.
    pub(crate) fn finish_launch(&mut self) {
        // CREATE GAME's RACE page: the choices become a room on the online lobby.
        if self.online_creating() {
            self.open_online_room_from_settings();
            return;
        }
        // JOIN GAME's Ship Select: the pick is made, the room list is next.
        if self.online_picking_ship() {
            self.open_online_list();
            return;
        }
        // HOST GAME's RACE page: the race is the lobby's to start.
        if self.lan_hosting_settings() {
            self.open_lan_lobby();
            return;
        }
        // JOIN GAME's Ship Select: the pick is made, the host list is next.
        if self.lan_picking_ship() {
            self.open_lan_browse();
            return;
        }
        let launched = self.launch_race();
        self.report_launch(launched);
    }

    /// The key lines on a race that started, or why one did not.
    pub(super) fn report_launch(&mut self, launched: anyhow::Result<()>) {
        match launched {
            Ok(()) => {
                let strings = strings::project_table(self.settings.language.as_deref());
                println!(
                    "\n{}{}",
                    hints::race_keys(&strings),
                    hints::esc_to_menu(&strings)
                );
            }
            // Reported rather than fatal: leaving the menus on screen
            // lets the player pick something else, where a vanished
            // window would just look like a crash.
            // The run's snapshot goes with the launch that took it, so it cannot stand in for
            // the next launch's options.
            Err(e) => {
                error!("cannot start a race: {e:#}");
                if let Some(run) = self.run.as_mut() {
                    run.options = None;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names a call to [`speed_class_choices`] actually offers, in the
    /// order they were supplied - `menu::Choice::label` is the disc's own
    /// spelling, the same string [`to_choices`] wrote in.
    fn offered(title: &'static oag_title::Title) -> Vec<String> {
        speed_class_choices(title)
            .into_iter()
            .map(|choice| choice.label)
            .collect()
    }

    /// Wipeout Pure's own ladder carries `VECTOR`, and its race page offers it
    /// (`docs/architecture/menus.md`, "SPEED CLASS"), before the profile's unlock gate
    /// cuts the row (`crate::unlock::race_page_classes`).
    #[test]
    fn a_pure_boots_race_page_offers_all_five_before_the_unlock_gate() {
        let names = offered(oag_pure::TITLE);

        assert_eq!(names.len(), 5);
        assert!(
            names
                .iter()
                .any(|name| name.eq_ignore_ascii_case(oag_title::SpeedClasses::VECTOR)),
            "VECTOR is on Pure's race page: {names:?}"
        );
    }

    /// Pulse never authored a fifth rung on its own per-team files, so this
    /// page's count is unchanged from before the confinement existed - the
    /// fix narrows Pure's page, not Pulse's.
    #[test]
    fn a_pulse_boots_race_page_still_offers_four() {
        assert_eq!(offered(oag_pulse::TITLE).len(), 4);
    }

    /// **The hazard `resolve_race_page_class` exists for.** `race.class` is
    /// shared with a two-title race page, whose own row can settle it to a rung
    /// this page does not list (2048's `superphantom`). Such a stored value
    /// must fall back to the same first entry the row itself would show, not
    /// launch a class the row never displayed.
    #[test]
    fn a_stored_class_the_page_does_not_list_clamps_to_the_race_pages_own_first_entry() {
        let resolved = resolve_race_page_class(
            Some(oag_2048::TITLE),
            oag_race::Mode::SingleRace,
            "superphantom",
        )
        .expect("a non-empty stored class always resolves to something");

        assert_eq!(resolved, "venom", "the row's own first entry");
        assert!(
            offered(oag_2048::TITLE)
                .iter()
                .any(|name| name.eq_ignore_ascii_case(&resolved)),
            "whatever this launches must be a name the row actually shows"
        );
    }

    /// A stored `vector` on a Pure boot is on the row, so it resolves to itself.
    #[test]
    fn a_stored_vector_on_a_pure_boot_resolves_unchanged() {
        assert_eq!(
            resolve_race_page_class(Some(oag_pure::TITLE), oag_race::Mode::SingleRace, "vector")
                .as_deref(),
            Some("vector")
        );
    }

    /// A stored class this page *does* offer resolves to itself, unchanged -
    /// the ordinary case, so the clamp above never fires when nothing is
    /// actually wrong.
    #[test]
    fn a_stored_class_the_page_already_offers_resolves_unchanged() {
        assert_eq!(
            resolve_race_page_class(Some(oag_pure::TITLE), oag_race::Mode::SingleRace, "phantom")
                .as_deref(),
            Some("phantom")
        );
        // Case-insensitively, the same as every other rung lookup here.
        assert_eq!(
            resolve_race_page_class(Some(oag_pure::TITLE), oag_race::Mode::SingleRace, "PHANTOM")
                .as_deref(),
            Some("phantom")
        );
    }

    /// An empty stored value means "leave the previous class in place" and
    /// must stay `None` - the pre-existing rule this check does not change.
    #[test]
    fn an_empty_stored_class_resolves_to_nothing() {
        assert_eq!(
            resolve_race_page_class(Some(oag_pure::TITLE), oag_race::Mode::SingleRace, ""),
            None
        );
    }

    /// Zone and Detonator race their own class whatever is stored, an empty store included;
    /// a mode with no class of its own leaves the pick alone.
    #[test]
    fn a_mode_with_a_class_of_its_own_races_it_whatever_is_stored() {
        use oag_race::Mode;
        for title in [
            oag_pulse::TITLE,
            oag_pure::TITLE,
            oag_hd::TITLE,
            oag_2048::TITLE,
        ] {
            for mode in [Mode::Zone, Mode::Detonator] {
                for stored in ["phantom", ""] {
                    assert_eq!(
                        resolve_race_page_class(Some(title), mode, stored).as_deref(),
                        Some("venom"),
                        "{} {} {stored:?}",
                        title.name,
                        mode.name()
                    );
                }
            }
            assert_eq!(
                resolve_race_page_class(Some(title), Mode::SingleRace, "phantom").as_deref(),
                Some("phantom"),
                "{}",
                title.name
            );
        }
    }

    /// With no shell at all (unreachable in practice - there are no menus
    /// before a disc has been chosen) the stored value is carried through
    /// unclamped, since there is no row to check it against.
    #[test]
    fn with_no_title_the_stored_class_passes_through_unclamped() {
        assert_eq!(
            resolve_race_page_class(None, oag_race::Mode::SingleRace, "vector").as_deref(),
            Some("vector")
        );
    }
}

/// `mode`, or a Single Race when more people are seated than the mode takes
/// ([`oag_race::Mode::max_people`]), logging the fall-back.
pub(crate) fn mode_for_people(mode: oag_race::Mode, seated: usize) -> oag_race::Mode {
    match mode.max_people() {
        Some(most) if seated > usize::from(most) => {
            warn!(
                "{} takes at most {most} people and {seated} are seated: racing a Single Race \
                 instead",
                mode.name()
            );
            oag_race::Mode::SingleRace
        }
        _ => mode,
    }
}

#[cfg(test)]
mod people_cap_tests {
    use super::mode_for_people;
    use oag_race::Mode;

    /// Head to Head with three people seated does not launch as Head to Head; with two or one,
    /// and every other mode at any head count, nothing changes.
    #[test]
    fn head_to_head_with_three_people_falls_back_to_a_single_race() {
        assert_eq!(mode_for_people(Mode::Head2Head, 3), Mode::SingleRace);
        assert_eq!(mode_for_people(Mode::Head2Head, 8), Mode::SingleRace);
        assert_eq!(mode_for_people(Mode::Head2Head, 2), Mode::Head2Head);
        assert_eq!(mode_for_people(Mode::Head2Head, 1), Mode::Head2Head);
        for mode in [
            Mode::TimeTrial,
            Mode::Zone,
            Mode::SingleRace,
            Mode::Eliminator,
        ] {
            assert_eq!(mode_for_people(mode, 4), mode);
        }
    }
}

impl Session {
    /// The menu model [`Self::open_menus`] opens, on `shell`'s tree: every list supplied,
    /// every setting seeded, the window sized for `skin`. A MODS page switch builds the
    /// rebuilt tree's model with it too (`super::mods_page`), so the two cannot differ.
    pub(crate) fn menu_model(&mut self, shell: &super::Shell, skin: &menu::Skin) -> menu::Menu {
        let mut definition = shell.definition.clone();
        crate::music_pool::expand(&mut definition, self.music_discs.pool(), &shell.strings);
        crate::mods::expand(
            &mut definition,
            &shell.mods,
            &shell.strings,
            crate::mods::name_room(skin),
        );
        oag_ui_screens::licences::expand(&mut definition);
        let paused = self.add_pause_screen(&mut definition);
        let mut model = menu::Menu::new(definition);
        model.set_pause_screen(paused);
        if paused {
            model.set_music_list(self.pause_music_list(shell));
        }
        // PHOTO MODE is a row of the pause menu: there while a race with one view is held
        // behind the menus, and on no other page of the front end.
        model.offer(menu::Action::PhotoMode, self.photo_available());
        model.offer(menu::Action::Benchmark, !self.race_is_parked_behind_menus());
        // EXPORT is a row of the REPLAYS page on a phone, which has a Downloads folder to give.
        model.offer(menu::Action::ExportReplay, oag_mobile::export::available());
        // Just the first frame's own value - `MenuStage::render` refreshes
        // this every frame off whichever page is actually current, since a
        // player can navigate to a page with a different reservation need
        // (AI PILOTS today) without this method running again. See
        // `menu::visible_rows`'s own doc for why the reservation has to
        // track the page rather than the frame's live row values.
        let reserve_note = crate::app::menu_stage::reserves_note(&model);
        model.set_visible_rows(menu::visible_rows(skin, &shell.frame, reserve_note));
        // And which way a page steps, for the disc that draws one of them as a
        // strip: left and right along the entries rather than up and down a
        // column. Set from the same skin the drawing side reads, so what is on
        // screen and what the buttons do cannot disagree.
        model.set_strip_layout(skin.strip().is_some());
        // And whether rows a mod attached to another are revealed under it or drawn
        // inline: the title's own answer (`oag_title::MainMenu::attached`).
        model.set_reveal_attached(shell.title.main_menu.attached == oag_title::Attached::Revealed);
        // Supplied before seeding, because a value cannot be seeded onto a list
        // that is not there yet. The race list or the Zone one, matching
        // whichever `race.mode` is already saved - so a menu reopened on a
        // saved Zone setting shows the Zone list from the first frame, not
        // just after the row is next touched. See `Self::race_mode` and
        // `Self::resupply_tracks_for_mode`, which keeps the two in step
        // whenever MODE changes while the menus stay open.
        let tracks: Vec<menu::Choice> = shell
            .tracks_for(self.race_mode())
            .iter()
            .map(|(track, name)| menu::Choice::labelled(&track.id, name))
            .collect();
        model.supply(menu::ValueSource::Tracks, &tracks);
        self.settings.race.note_native(shell.title.race);
        model.supply(menu::ValueSource::Teams, &self.room_teams());
        // Scoped to whichever team `race.team` already names, the same
        // reason the CIRCUIT row above is seeded from `race.mode`, and
        // settled against that list for the reason a two-title race page's own rows are
        // below - `race.variant` defaults to empty, which is a real value
        // only on the titles whose first variant is the unsuffixed one.
        let race_variants = gated_variant_choices(
            shell.title,
            self.settings.race.team_on(shell.title.race),
            &shell.team_details,
            &self.records,
            &shell.model_gate,
        );
        queries::settle(&mut self.settings.race.variant, &race_variants);
        model.supply(
            menu::ValueSource::RaceVariant,
            &mode_choices(
                shell.title,
                self.settings.race.team_on(shell.title.race),
                self.race_mode(),
                race_variants,
            ),
        );
        // The booted title's own ladder, filtered to the rungs this build can
        // put a ship on. `None` means the title's per-team handling files have
        // not been read - Wipeout 2048 - and the caller keeps its own list
        // rather than lending that title another's measurement.
        model.supply(
            menu::ValueSource::SpeedClasses,
            &crate::unlock::race_page_classes(shell.title, &self.records),
        );
        // Every available title's ladder, for a `speed_classes_union` row. A mod row's
        // saved class is settled against it by `Session::resolve_menu_queries`, which leaves
        // it alone while the union is empty (a machine whose only title is 2048, whose ladder
        // is unread).
        let union_classes = self.speed_classes_union();
        model.supply(menu::ValueSource::SpeedClassesUnion, &union_classes);
        model.supply(menu::ValueSource::AiDifficulties, &self.ai_difficulties());
        self.supply_ai_rows(&mut model);
        model.supply(menu::ValueSource::Languages, &shell.languages);
        model.supply(menu::ValueSource::RaceModes, &shell.modes);
        // Only a network page offers Tournament; `resupply_race_modes` fills its row there.
        model.supply(menu::ValueSource::TournamentRaces, &[]);
        let (mode, rules) = (self.race_mode(), self.rules_picked());
        model.supply(
            menu::ValueSource::KillTargets,
            &crate::rules_row::kill_targets(shell.title, mode, rules, &shell.kill_targets),
        );
        model.supply(
            menu::ValueSource::ScoreTargets,
            &crate::rules_row::score_targets(
                self.room_rules_title().unwrap_or(shell.title),
                mode,
                rules,
                &shell.score_targets,
            ),
        );
        model.supply(
            menu::ValueSource::ZoneTargets,
            &crate::rules_row::zone_targets(
                self.room_rules_title().unwrap_or(shell.title),
                mode,
                &shell.zone_targets,
            ),
        );
        model.supply(
            menu::ValueSource::EliminatorRules,
            &crate::rules_row::choices(shell.title, self.race_mode()),
        );
        model.supply(menu::ValueSource::Weapons, &shell.weapons);
        model.supply(
            menu::ValueSource::HudStyles,
            &menu::hud_style_choices(shell.title, &shell.strings, |skin| {
                crate::unlock::hud_skin_unlocked(skin, &self.records, shell.title)
            }),
        );
        model.supply(
            menu::ValueSource::SafeAreas,
            &menu::safe_area_choices(shell.title),
        );
        // Enumerated every time the menus open rather than kept from startup,
        // because a screen can be plugged in while the game is running and the
        // row should show it without a restart.
        let monitors = crate::app::window::monitor_choices(
            &monitor_names(
                &self
                    .gpu
                    .output
                    .window
                    .available_monitors()
                    .collect::<Vec<_>>(),
            ),
            crate::app::window::under_gamescope(self.gpu.output.window.current_monitor().as_ref()),
            shell
                .strings
                .get("OAG_DISPLAY_MONITOR_GAMESCOPE")
                .unwrap_or("GAMESCOPE SHOWS ONE DISPLAY"),
        );
        model.supply(menu::ValueSource::Monitors, &monitors);
        let (window_sizes, fullscreen_resolutions) = settings::platform::size_choices(
            crate::app::window::native_size(&self.gpu.output.window),
            &self.settings.display,
        );
        let plain = |texts: &[String]| texts.iter().map(menu::Choice::plain).collect::<Vec<_>>();
        model.supply(menu::ValueSource::WindowSizes, &plain(&window_sizes));
        model.supply(
            menu::ValueSource::FullscreenResolutions,
            &plain(&fullscreen_resolutions),
        );
        // Kept from startup rather than enumerated, unlike the monitors above,
        // and the difference is what a fresh answer would be worth. A screen
        // plugged in now can be used now; an adapter plugged in now cannot,
        // because the device was made at boot. Listing one would be offering a
        // row that does nothing this run.
        let renderers: Vec<menu::Choice> = display::Renderer::offered(&self.gpu.adapters)
            .into_iter()
            .map(menu::Choice::plain)
            .collect();
        model.supply(menu::ValueSource::Renderers, &renderers);
        model.supply(
            menu::ValueSource::MsaaLevels,
            &crate::settings::msaa_choices(),
        );
        // Empty unless this machine has both Pulse discs, which draws the row
        // unusable rather than offering a swap that cannot happen. Kept from
        // the boot survey rather than re-derived here: answering it means
        // opening every image on the search path, and a menu opening is not
        // the moment for that. See `oag_sound::MusicDiscs`.
        let music_sources: Vec<menu::Choice> = if self.music_discs.both() {
            oag_sound::MusicSource::ALL
                .iter()
                .map(|source| menu::Choice::plain(source.name()))
                .collect()
        } else {
            Vec::new()
        };
        model.supply(menu::ValueSource::MusicSources, &music_sources);
        // The stylings this source ships art for, off its own title package.
        // One row on every title but Wipeout HD, which ships two - and a row
        // with one value draws the setting as the fact it is. Empty on a source
        // whose title authors no loading screen at all, which greys it out.
        model.supply(menu::ValueSource::FrontEndStyles, &shell.front_end_styles);
        // Off, the built-ins, and the player's own files as of the last poll.
        model.supply(
            menu::ValueSource::ScreenFilters,
            &self.screen_filters.choices(),
        );
        // Every title this machine can open a source for (with CUSTOM when the scan found a
        // track file) and the craft titles, the lists a `titles_available` and a `craft_titles`
        // row offer, off the survey `Session::titles` already holds.
        let mut titles: Vec<menu::Choice> = self
            .titles
            .iter()
            .map(|candidate| menu::Choice::plain(candidate.title()))
            .collect();
        titles.extend(self.custom_title_choice());
        model.supply(menu::ValueSource::Titles, &titles);
        model.supply(menu::ValueSource::CraftTitles, &self.craft_title_choices());
        // Ours, and settings-backed like everything above it - except PILOT
        // and AXIS, which nothing persists, so this both supplies and seeds
        // LOW/HIGH in one call. See `super::pilot_editor`.
        self.supply_pilot_menu(&mut model);
        model.supply(
            menu::ValueSource::Mods,
            &crate::mods::choices(&shell.mods, &shell.strings, crate::mods::name_room(skin)),
        );
        crate::mods::resupply_switch(&mut model, &shell.mods, &shell.strings);
        // The files are read each time the menus open, so a race that ended a moment ago is on
        // the REPLAYS page.
        self.refresh_replay_listing(None);
        let replays = self.replay_choices(shell);
        model.supply(menu::ValueSource::Replays, &replays);
        self.seed_menu(&mut model, shell.title, shell.platform);
        self.label_rate_rows(&mut model);
        self.resolve_menu_queries(&mut model, &shell.modes);
        settings::supply_reset(&mut model, shell.title, shell.platform, &shell.strings);
        // After the seed: it reads which filter the row holds, and a parked row
        // is not seeded.
        crate::screen::offer_strength_row(&mut model, &self.screen_filters);
        crate::water_setting::offer_reflection_row(&mut model, shell.title);
        // What the row is set to comes from the settings file, above; what the
        // game is *drawing with* can only come from here, and the RENDERER row's
        // restart note is the difference between the two. Told every time the
        // menus open rather than once, because the model is new every time.
        let in_use: Vec<menu::Value> = self
            .gpu
            .in_use
            .iter()
            .map(|name| menu::Value::Text(name.clone()))
            .collect();
        if !model.in_effect("graphics.renderer", &in_use) {
            warn!("nothing in the menus defers graphics.renderer");
        }
        // What the row is set to comes from the settings file; what a race on
        // screen is actually *drawing* with can only come from its own
        // `Scene`, built once when that race started. Silent on the front end
        // and the menus, where no race exists yet to compare against - see
        // `Restart::in_effect`.
        //
        // **A single value, since [ADR-0041] split the row.** This used to
        // carry a list, because the old `anti_aliasing` row mixed MSAA - baked
        // into the scene's pipelines at `race::Scene::new` - with FXAA and SMAA,
        // which `upscale::Framebuffer::resolve_scene` reads fresh every frame;
        // every mode sharing the built scene's sample count was equally "in
        // effect". The MSAA row is now nothing but the sample count, so the
        // only thing in effect is the level the running scene was built with.
        //
        // [ADR-0041]: ../../../../../docs/architecture/adr/0041-one-row-for-what-resolves-the-frame.md
        if let Stage::Race(stage) = self.stack.top()
            && let Some(scene) = &stage.scene
        {
            let in_use = [menu::Value::Text(scene.msaa().to_string())];
            if !model.in_effect("graphics.msaa", &in_use) {
                warn!("nothing in the menus defers graphics.msaa");
            }
            // Same story as MSAA above, but a single tier baked in at
            // `Race::start` rather than a range of equivalent modes.
            let in_use = [menu::Value::Text(stage.race.boost_fov_kick().to_string())];
            if !model.in_effect("graphics.boost_fov_kick", &in_use) {
                warn!("nothing in the menus defers graphics.boost_fov_kick");
            }
        }
        model
    }
}
