//! Opens and drives the Race Campaign's two screens over the menus - the
//! same shape `session::picker` opens the race box's selection screens in.
//! See `oag_ui_screens::campaign` for the model and `crate::app::campaign_stage` for what
//! this holds open.

use crate::campaign::launch::Refusal;
use log::warn;
use oag_ui_screens::campaign::Event;

use crate::app::campaign_stage::{CampaignStage, CampaignStageArgs, Screen};
use crate::app::run_context::CampaignHome;
use crate::app::stage::Stage;

use crate::app::screen_stage::Screen as StackScreen;

use super::Session;

impl Session {
    /// `RACE CAMPAIGN`'s own action: opens `Grid Selection` over the menus.
    ///
    /// Reads the screen definition and all sixteen grid files fresh, the
    /// same way [`Self::open_track_picker`] opens the race box's archives on
    /// every press rather than keeping them from boot - see that function's
    /// own doc. A source with no campaign at all logs why and leaves the
    /// menus exactly as they were.
    pub(crate) fn open_campaign(&mut self) {
        self.open_campaign_screens(false);
    }

    /// [`Self::open_campaign`], or the campaign editor over the same screens.
    pub(super) fn open_campaign_screens(&mut self, editing: bool) {
        let Some(mut archives) = self.open_title_archives("RACE CAMPAIGN") else {
            return;
        };
        if !editing
            && self
                .shell
                .as_ref()
                .is_some_and(|shell| shell.title.campaign.list_entry.is_some())
        {
            self.open_pure_chain(archives);
            return;
        }
        let Some(shell) = self.shell.as_ref() else {
            return;
        };
        let faces = oag_ui_screens::picker::FaceScales {
            default: shell.menu_font.as_ref().map_or(
                oag_ui_screens::picker::FaceScales::default().default,
                |menu| shell.font.line_height / menu.line_height,
            ),
            small_role: shell.menu_skin.small_font,
            ..oag_ui_screens::picker::FaceScales::default()
        };
        let grid = [shell.space.size.0, shell.space.size.1];
        let mut strings = shell.strings.clone();
        // **HD/Fury only**: `Campaign Selection`'s own `ScreenTitle`/subtitle
        // idstrings (`FE_RC_SELECT`/`FE_CAMPSEL_MODES`) and its two entries'
        // own names (`FE_RC_FURY`/`FE_RC_HD`) are not in the language table
        // `shell.strings` already carries - that table is built off whichever
        // archive `Archives::read_name` resolves for `shell.entries`, and
        // (the same asymmetry `oag_ui::language::StringTable::get`'s own doc
        // records for the circuit names) only `DATA06`'s own copy of the
        // entries file carries any of the four ids at all, since all four
        // are new to the Fury-era screen. Overlaid here rather than
        // generally: merging the whole of `DATA06`'s copy into `strings`
        // risks silently changing an already-resolved id elsewhere on a
        // disagreement this pass has not audited, where this touches only
        // the four ids this screen needs. Shared with
        // `crate::capture::campaign_page`'s own `--menu-page
        // campaign-select` path through `crate::campaign::hd_selection_string_overlay`
        // so the two cannot resolve these ids differently.
        if shell.title.campaign.selection_strings
            && let Some(entries_path) = shell.entries.as_deref()
        {
            let overlay = crate::campaign::hd_selection_string_overlay(&mut archives, entries_path);
            if !overlay.is_empty() {
                strings.merge(overlay);
            }
        }
        // Read out of `shell` before the mutable borrow below - `shell`
        // itself cannot survive `self.renderer_set_sprites`, the same reason
        // `strings` above is already a clone rather than a borrow.
        let title_ref = shell.title;
        let platform = shell.platform;
        // A mod campaign (ADR-0077): the disc's screens, its grids replaced.
        let custom = self
            .custom_campaign
            .as_ref()
            .and_then(|key| shell.custom_campaigns.get(key).cloned());
        if let Some(custom) = &custom {
            crate::campaign::custom::layer_words(
                &mut strings,
                &custom.words,
                self.settings.language.as_deref(),
            );
        }
        let installed = shell.custom_campaigns.clone();
        if let Some(key) = &self.custom_campaign
            && custom.is_none()
        {
            warn!(
                "campaign {key} is not installed for {} - opening the disc's own",
                title_ref.name
            );
        }
        let circuit_names = shell.circuit_names.clone();
        let tracks: Vec<oag_raceplay::catalogue::Track> = shell
            .tracks
            .iter()
            .map(|(track, _)| track.clone())
            .collect();
        let records = self.records.clone();
        let globals: Vec<(&str, &str)> = shell
            .globals
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .collect();
        match crate::campaign::load(
            &mut archives,
            &strings,
            faces,
            grid,
            &shell.sprites,
            &globals,
            title_ref,
            &tracks,
        ) {
            Ok(mut campaign) => {
                if let Some(law) = title_ref
                    .front_end
                    .and_then(|front_end| front_end.legend_flow)
                {
                    campaign.flow_footer(
                        law,
                        &crate::boot::fonts::legend_ink(&shell.font, shell.buttons_font.as_ref()),
                    );
                }
                if let Some(flyers) = campaign.flyers.as_mut() {
                    flyers.anisotropy = self.anisotropy;
                }
                // A mod campaign has no `Campaign Selection` of its own: HD's
                // two campaigns are the disc's.
                if let Some(custom) = &custom {
                    // An event in a slot this title draws no hex at is never
                    // seen: say so rather than leave it silently missing.
                    let slots = campaign.cell_layout.hex_slots();
                    for cell in custom.grids.iter().flat_map(|grid| &grid.cells) {
                        if cell.grid_coords().is_none_or(|at| !slots.contains(&at)) {
                            log::error!(
                                "mod {} campaign {}: {} is in a slot {} draws no hex at - it cannot be reached",
                                custom.mod_id,
                                custom.id,
                                cell.name,
                                title_ref.name
                            );
                        }
                    }
                    campaign.grids.clone_from(&custom.grids);
                    campaign.selection_layout = None;
                    campaign.chooser = None;
                }
                // The editor builds its own grid, one slot at a time: the disc's tiers are
                // not its to show.
                let editor = editing
                    .then(|| self.editor_for(campaign.cell_layout.hex_slots(), &campaign.grids))
                    .flatten();
                if editing {
                    campaign.grids.clear();
                    campaign.selection_layout = None;
                    campaign.chooser = None;
                }
                // The extended sheet - `hex_filled.mip`/`hex_outline.mip`,
                // neither of which `Skin.xml`'s own sheet carries - has to
                // reach the renderer once before anything drawn from it is
                // on screen, the same upload `PickerStage::take_sheet` does
                // for a slideshow's own stills.
                let medal_art = crate::campaign::medal_art::apply(
                    &installed,
                    custom.as_ref(),
                    || crate::launcher::survey(&oag_source::source::candidates()),
                    &mut campaign.sprites,
                );
                self.renderer_set_sprites(&campaign.sprites);
                let phases = self.selector_phases;
                if self.stack.menus().is_some() {
                    let mut stage = CampaignStage::new(CampaignStageArgs {
                        grids: campaign.grids,
                        grid_layout: campaign.grid_layout,
                        cell_layout: campaign.cell_layout,
                        selection_layout: campaign.selection_layout,
                        chooser: campaign.chooser,
                        cell_help: campaign.cell_help,
                        nav_legend: super::player_name::tagged(
                            campaign.nav_legend,
                            &self.settings.player,
                            title_ref,
                        ),
                        ticker: campaign.ticker,
                        strings,
                        sprites: campaign.sprites,
                        title_ref,
                        platform,
                        circuit_names,
                        records,
                        flyers: campaign.flyers,
                        circuit_emblems: campaign.circuit_emblems,
                        custom,
                    });
                    stage.resume_selector(phases);
                    stage.set_medal_art(medal_art);
                    stage.editor = editor;
                    self.open_screen(StackScreen::Campaign(stage));
                }
            }
            Err(error) => warn!("{error:#} - RACE CAMPAIGN has nothing to show"),
        }
    }

    /// Keeps where an open campaign screen stands, for a process that is ending
    /// with it open (a window closed on `Cell Selection`).
    pub(crate) fn keep_campaign_position(&mut self) {
        if let Some(campaign) = self.stack.campaign_mut() {
            keep_cursor(&mut self.records, &mut self.selector_phases, campaign);
        }
    }

    /// Puts back what a mod campaign event replaced in the race options (the
    /// sources a cross-disc event swapped, the AI level); a no-op when none did.
    ///
    /// The home is the run's: the one being launched, else the race on screen's.
    pub(crate) fn restore_campaign_home(&mut self) {
        let run = match (&mut self.run, self.stack.top_mut()) {
            (Some(run), _) if run.campaign_home.is_some() => Some(run),
            (_, Stage::Race(stage)) => Some(&mut stage.run),
            _ => None,
        };
        if let Some(home) = run.and_then(|run| run.campaign_home.take())
            && let Some(options) = self.race_options.as_mut()
        {
            options.source = home.source;
            options.craft_source = home.craft_source;
            options.difficulty = home.difficulty;
        }
    }

    /// The booted source's archives, opened fresh with its DLC packs, for a
    /// screen that reads the disc on every opening rather than keeping it from
    /// boot - see [`Self::open_campaign`]. `None` (logged, as `what` could not
    /// be shown) with no source chosen yet or one that will not open.
    pub(crate) fn open_title_archives(&mut self, what: &str) -> Option<oag_assets::Archives> {
        if let Some(archives) = self.take_menu_archives() {
            return Some(archives);
        }
        let options = self.race_options.as_ref()?;
        let (packs, pure_packs, problems) = oag_source::dlc::packs_from_defaults(
            &options.dlc,
            &oag_source::cache::default_dlc_cache_dir(),
        );
        for problem in problems {
            warn!("{problem}");
        }
        match oag_source::title::open_source(&options.source, packs, pure_packs) {
            Ok(opened) => Some(opened.archives),
            Err(error) => {
                warn!("cannot open {} for {what}: {error:#}", options.source);
                None
            }
        }
    }

    /// Uploads `sheet` to the menu stage's own renderer - `MenuStage::render`
    /// otherwise has no chance to, since [`Self::open_campaign`] runs before
    /// the next frame's draw and a campaign screen carries no `take_sheet`
    /// dance of its own the way a picker's slideshow does.
    fn renderer_set_sprites(&mut self, sheet: &oag_hud::sprite::Sheet) {
        if let Some(stage) = self.stack.menus_mut() {
            stage
                .renderer
                .set_sprites(&self.gpu.device, &self.gpu.queue, sheet);
        }
    }

    /// One tick of an open campaign screen: its pad input, its pointer, and
    /// what came of either.
    pub(crate) fn tick_campaign(&mut self, pointer: &oag_ui::pointer::Pointer) {
        let Some(campaign) = self.stack.campaign() else {
            return;
        };
        let roles = self.roles_with_help(campaign.cell_help_button());
        let Some(campaign) = self.stack.campaign_mut() else {
            return;
        };
        if campaign.editor.is_some() {
            self.tick_campaign_editor(pointer);
            return;
        }
        let mut events = match &mut campaign.screen {
            Screen::Selection(model) => {
                model.set_roles(roles);
                model.update(self.controls.buttons_mut())
            }
            Screen::Grid(model) => {
                model.set_roles(roles);
                model.update(self.controls.buttons_mut())
            }
            Screen::Cell { model, .. } => {
                model.set_roles(roles);
                model.update(self.controls.buttons_mut())
            }
        };
        events.extend(super::pointer::campaign_pointer(campaign, pointer));
        for event in events {
            self.handle_campaign(event);
        }
    }

    /// The pad path (`GridSelection::update`/`CellSelection::update`) and
    /// the pointer path (`super::pointer::campaign_pointer`) both fold down
    /// to this one function, which is deliberate: a locked tile refuses
    /// `Confirm` on **either** input, and gating only inside `update` would
    /// leave a mouse two-tap launching a cell the pad cannot.
    pub(crate) fn handle_campaign(&mut self, event: Event) {
        if event == Event::Back
            && self
                .stack
                .campaign()
                .is_some_and(|campaign| campaign.editor.is_some())
        {
            self.editor_back();
            return;
        }
        let nav = self.campaign_nav(event);
        self.play_navs(nav);
        // Whatever cell was just confirmed, read out here and acted on
        // *after* this borrow of `self.stack` ends below - `launch_campaign_cell`
        // needs `&mut self` for `self.race_options`/`self.shell`/`self.records`,
        // which cannot start while `stage`/`campaign` still borrow `self.stack`.
        let mut confirmed_cell = None;
        let mut confirmed_difficulty = None;
        // A campaign the chooser offers whose grids this source does not carry.
        let mut campaign_unplayable = false;
        let mut open_map = false;
        // Back off the campaign's first screen pops it.
        let mut close = false;
        let has_map = self.shell.as_ref().is_some_and(|shell| shell.map.is_some());
        {
            let Some(campaign) = self.stack.campaign_mut() else {
                return;
            };
            // A refusal line lasts until the player does anything else.
            campaign.notice = None;
            match (&campaign.screen, event) {
                // `Campaign Selection` (HD and Omega) ahead of `Grid
                // Selection`. See `crate::app::campaign_stage`'s own module doc.
                (Screen::Selection(model), Event::Confirmed) => {
                    let chosen = model.selected();
                    // The 2048 campaign is the 2048 map, not HD's grids.
                    open_map = has_map && campaign.is_map_campaign(chosen);
                    campaign_unplayable = !open_map && !campaign.open_grid_selection(chosen);
                }
                (Screen::Selection(_), Event::Back) => {
                    keep_cursor(&mut self.records, &mut self.selector_phases, campaign);
                    close = true;
                }
                (Screen::Grid(model), Event::Confirmed) => {
                    // The gate itself is the recovered `Unlock_GridPointsMet`
                    // law (`CampaignStage::grid_is_unlocked`), not the
                    // display-only lock-glyph shortcut `model.selected_is_locked`
                    // still draws with. **Chosen, not measured** is narrower
                    // than it used to be: no PI001 function this project has
                    // decompiled ever refuses the transition on `PI_Grid.Locked`
                    // - a live capture measured that confirming a locked tile
                    // does nothing - so *that* refusal is still a choice, but
                    // *what it refuses on* is the disc's own law. See
                    // `docs/ghidra/functions/psp-pulse-usa/race-campaign.md`'s
                    // "Unlock rules, cell and tier".
                    let index = model.index();
                    if !campaign.grid_is_unlocked(index) {
                        log::debug!(
                            "grid {index} is locked - Confirm does nothing, chosen not measured"
                        );
                    } else if !campaign.open_cell_selection_at_grid_slot(index) {
                        warn!("grid {index} has no cells - staying on Grid Selection");
                    }
                }
                // **When `Campaign Selection` was read at all** (HD, Omega):
                // `Grid Selection`'s own `Back` returns to it rather than
                // closing the campaign outright. Every other title, and an
                // HD source missing `DATA06`'s own copy of the screen, keeps
                // the pre-this-pass behaviour.
                (Screen::Grid(_), Event::Back) if campaign.has_selection() => {
                    campaign.open_selection();
                }
                (Screen::Grid(_), Event::Back) => {
                    keep_cursor(&mut self.records, &mut self.selector_phases, campaign);
                    close = true;
                }
                (Screen::Cell { model, .. }, Event::Confirmed) => {
                    // The identical reasoning as the tier arm above, on
                    // `PI_Cell.Locked`.
                    if model.selected_is_locked() {
                        log::debug!(
                            "{} is locked - Confirm does nothing, chosen not measured",
                            model
                                .selected()
                                .map_or_else(|| "no cell".to_string(), |cell| cell.name.clone())
                        );
                    } else {
                        confirmed_cell = model.selected().cloned();
                        // Recorded for every cell, not only one whose own
                        // `difficulty_targets` vary the medal. Pulse's own
                        // `CellSelection_CommitSelection` (`0x088d6138`)
                        // unconditionally persists the screen's own browsed
                        // rung on every Confirm, on every cell - the rung
                        // played at is metadata banked alongside the medal
                        // (`Cell_SavedDifficulty`), never a gate on which
                        // medal is earned. See
                        // `docs/ghidra/functions/psp-pulse-usa/race-campaign.md`'s
                        // "The `DifficultyRC` persisted rung" section.
                        confirmed_difficulty = confirmed_cell.as_ref().map(|_| model.difficulty());
                    }
                }
                (Screen::Cell { .. }, Event::Back) if campaign.skips_grid_selection() => {
                    keep_cursor(&mut self.records, &mut self.selector_phases, campaign);
                    close = true;
                }
                (Screen::Cell { .. }, Event::Back) => campaign.back_to_grid_selection(),
                // `DifficultyChanged` is HD-only, ours, and needs nothing
                // from the composition root - `CellSelection::cycle_difficulty`
                // already moved the model's own state before this event
                // reached here. See `oag_ui_screens::campaign::Event::DifficultyChanged`'s
                // own doc.
                (_, Event::Moved | Event::Help) => {}
                // The rung is the player's, so it persists on the change
                // itself (modern saves), per title, for the next visit.
                (Screen::Cell { model, .. }, Event::DifficultyChanged) => {
                    let (title, stored) = campaign.remember_difficulty(model.difficulty());
                    self.records.set_campaign_difficulty(&title, stored);
                    crate::records::save_in_background(&self.records);
                }
                (_, Event::DifficultyChanged) => {}
            }
        }
        if close {
            self.pop_screen();
        }
        if open_map {
            self.open_hosted_map();
        }
        if campaign_unplayable {
            self.campaign_notice(
                "OAG_CAMPAIGN_NOT_PLAYABLE",
                "THIS CAMPAIGN CANNOT BE PLAYED IN THIS BUILD YET",
            );
        }
        if let Some(cell) = confirmed_cell {
            self.launch_campaign_cell(cell, confirmed_difficulty);
        }
    }

    /// What launching `cell` would race, or why it cannot; [`None`] before
    /// anything has booted. Pure over the shell and the settings, so
    /// [`Self::campaign_nav`] asks it ahead of the launch to pick the cue.
    pub(super) fn plan_cell(
        &self,
        cell: &oag_tables::race_campaign::Cell,
        // A cross-disc mod campaign event's circuits (ADR-0077), in place of
        // this source's.
        other_disc: Option<&crate::title_lists::Catalogue>,
        // A mod campaign event's own track file, which is its only circuit.
        track_file: Option<&crate::campaign::custom::TrackFile>,
    ) -> Option<Result<crate::campaign::launch::CellPlan, Refusal>> {
        let shell = self.shell.as_ref()?;
        // The pure half - mode, circuits, class, laps, kill target - is
        // `crate::campaign::launch::plan_cell`, so a disc-backed test holds
        // it to every cell a title ships. A `Zone` cell's own `class` is the
        // literal string `"Zone"`, not a speed class: it races Venom, as the
        // race box does. Any other unreadable class races the RACE page's
        // selection, chosen, not measured, and logged by the launch.
        let ladder = shell
            .title
            .race
            .speed_classes
            .map_or(&[][..], |classes| classes.names);
        Some(crate::campaign::launch::plan_cell_for(
            cell,
            &self.settings.race.class,
            ladder,
            |mode, id| match (track_file, other_disc) {
                (Some(file), _) => Some(file.path.display().to_string()),
                (None, Some(catalogue)) => catalogue
                    .campaign_track(id)
                    .map(oag_raceplay::catalogue::Track::entry_name),
                (None, None) => shell
                    .track(mode, id)
                    .map(oag_raceplay::catalogue::Track::entry_name)
                    // A Pure campaign's Classic circuits are not in the
                    // shell's catalogue, which lists the ordinary ones.
                    .or_else(|| self.pure_classic_entries.get(id).cloned()),
            },
        ))
    }

    /// Launches the race `cell` describes, the same way `LAUNCH RACE`
    /// launches the RACE page's own settings - see
    /// `docs/ghidra/functions/psp-pulse-usa/race-campaign.md`'s "how a
    /// campaign event launches": the cell's own track/mode/class/laps/kill
    /// target replace whatever the RACE page had selected, `Team Selection`
    /// (`Self::open_ship_picker`) follows because every authored cell
    /// carries `ShipChoice="Yes"`, and the run's campaign cell carries the cell
    /// itself through to `RaceStage::observation` for the medal.
    /// `difficulty` rides alongside it the same way, `None` on every cell
    /// with no rung to be run at - see the caller's own doc for when that
    /// is.
    ///
    /// A cell whose mode this engine cannot run, or whose track this source
    /// does not offer, logs why and leaves `Cell Selection` on screen -
    /// never substitutes an implemented mode or a different circuit for an
    /// unimplemented or missing one.
    ///
    /// **A Tournament cell names its legs through
    /// [`oag_tables::race_campaign::Cell::tournament_tracks`] rather than
    /// [`oag_tables::race_campaign::Cell::track`]** - see that field's own
    /// doc. Every leg's own track is resolved up front here, before
    /// anything launches: a tournament that started on a shorter leg list
    /// than the cell authors, because a later leg's own track turned out
    /// missing, would be a silent truncation rather than an honest refusal.
    pub(super) fn launch_campaign_cell(
        &mut self,
        cell: oag_tables::race_campaign::Cell,
        difficulty: Option<oag_tables::race_campaign::Difficulty>,
    ) {
        self.restore_campaign_home();
        // A mod campaign event's extras (ADR-0077), resolved before anything
        // changes so a refusal leaves the screen as it was.
        let custom = self
            .custom_campaign
            .as_ref()
            .zip(self.shell.as_ref())
            .and_then(|(key, shell)| shell.custom_campaigns.get(key))
            .and_then(|custom| {
                Some((
                    custom.records_title.clone(),
                    custom.tiers.clone(),
                    custom.words.clone(),
                    custom.event(&cell.name)?.clone(),
                ))
            });
        let extras = match custom
            .as_ref()
            .map(|(_, _, _, event)| self.resolve_custom_event(event))
            .transpose()
        {
            Ok(extras) => extras,
            Err(why) => {
                warn!("{}: {why}", cell.name);
                self.campaign_notice(
                    "OAG_CAMPAIGN_EVENT_UNAVAILABLE",
                    "THIS EVENT CANNOT BE RACED WITH WHAT THIS MACHINE HAS",
                );
                return;
            }
        };
        let other_disc = extras
            .as_ref()
            .and_then(|e| e.other_disc.as_ref())
            .map(|(_, catalogue)| catalogue);
        let track_file = custom
            .as_ref()
            .and_then(|(_, _, _, event)| event.track_file.clone());
        let Some(plan) = self.plan_cell(&cell, other_disc, track_file.as_ref()) else {
            return;
        };
        let plan = match plan {
            Ok(plan) => plan,
            Err(refusal) => {
                warn!("{}: {refusal}", cell.name);
                let (id, literal) = match refusal {
                    Refusal::Mode(_) => (
                        "OAG_CAMPAIGN_MODE_UNSUPPORTED",
                        "THIS EVENT'S MODE CANNOT BE RACED IN THIS BUILD YET",
                    ),
                    Refusal::NoTrack | Refusal::MissingTrack(_) => (
                        "OAG_CAMPAIGN_TRACK_UNAVAILABLE",
                        "THIS EVENT'S CIRCUIT IS NOT ON THIS DISC",
                    ),
                };
                self.campaign_notice(id, literal);
                return;
            }
        };
        // Opened on the menus' worker, read before `shell` is borrowed.
        let (fedata, shared) = self.menu_campaign_reads();
        let Some(shell) = self.shell.as_ref() else {
            return;
        };
        if plan.class_is_fallback {
            warn!(
                "{}'s own class {:?} is not a speed class - racing at {:?} instead, \
                 chosen not measured",
                cell.name, cell.class, plan.class
            );
        }
        let mode = plan.mode;
        let is_tournament = mode == oag_race::Mode::Tournament;
        let grid_rule = if is_tournament {
            crate::mods::tournament_grid::rule_or_original(
                &self.settings.mods,
                shell.title,
                &self.settings.mod_settings,
            )
        } else {
            Default::default()
        };
        let first_track = if is_tournament {
            cell.tournament_tracks.first()
        } else {
            cell.track.as_ref()
        }
        .cloned()
        .unwrap_or_default();
        let Some(mut race_options) = self.race_options.take() else {
            warn!("no disc image has been chosen yet, so there is nothing to race");
            return;
        };
        self.inherit_cli_foreign_track(&mut race_options);
        race_options.track = Some(plan.leg_entries[0].clone());
        race_options.mode = mode;
        race_options.class = plan.class;
        race_options.no_driver_for_class = false;
        race_options.weapons_override = None;
        race_options.grid_teams = Vec::new();
        let preset_team = extras.as_ref().and_then(|e| e.team.clone());
        let mut home = None;
        if let Some(extras) = &extras {
            // What the event replaces, put back when the menus return.
            home = Some(CampaignHome {
                source: race_options.source.clone(),
                craft_source: race_options.craft_source.clone(),
                difficulty: race_options.difficulty,
            });
            race_options.weapons_override = extras.weapons;
            race_options.grid_teams = extras.grid_teams.iter().cloned().map(Some).collect();
            if let Some(difficulty) = extras.difficulty {
                race_options.difficulty = difficulty;
            }
            if let Some((source, _)) = &extras.other_disc {
                // The craft stay this disc's; the circuit is the other's.
                race_options.craft_source = Some(
                    race_options
                        .craft_source
                        .clone()
                        .unwrap_or_else(|| race_options.source.clone()),
                );
                race_options.source.clone_from(source);
            }
            // The mod's own circuit, raced the way `--track-file` races one.
            if let Some(file) = &track_file {
                crate::custom_tracks::apply(&mut race_options, &file.path);
            }
            if let Some(team) = &preset_team {
                race_options.team = Some(team.clone());
                race_options.hull_variant = None;
                race_options.skin = None;
            }
        }
        race_options.eliminator_kill_target = plan.eliminator_kill_target;
        // A disc cell, and a mod event that names none, race the title's own rules.
        race_options.eliminator_rules = extras
            .as_ref()
            .and_then(|extras| extras.eliminator_rules)
            .unwrap_or_default();
        // A score Eliminator's cell authors its target per rung, `SPElimination_UpdateTarget`'s
        // `cell+0xd4 + difficulty * 4` (`docs/ghidra/functions/ps3-hdfury-eu/eliminator-score.md`).
        race_options.eliminator_score_target = cell
            .nitro_elimination_target_for_difficulty(
                difficulty.unwrap_or(oag_tables::race_campaign::Difficulty::Easy),
            )
            .and_then(|target| u32::try_from(target).ok());
        // A FURY event of a mod ends on its gold target in points, as a kill event ends on its
        // gold count; with no gold target the rule's own stands.
        if race_options.eliminator_rules == oag_title::eliminator::RuleSet::Fury {
            race_options.eliminator_score_target = u32::try_from(cell.gold)
                .ok()
                .filter(|target| *target > 0)
                .or(race_options.eliminator_score_target);
        }
        race_options.laps_override = plan.laps_override;
        let leg_entries = plan.leg_entries;
        // `AI_ResolveSkillScale`'s campaign-cell branch
        // (`docs/ghidra/functions/psp-pulse-usa/race-campaign.md`,
        // `0x08834df4`) - resolved once here, against the first leg's own
        // track, rather than per tournament leg: this engine does not
        // re-run AI setup between legs today, so a multi-track cell races
        // every leg at the position its first track's own curve gives -
        // chosen, not measured, on the multi-leg case only.
        // `race_options` is out of `self` until just below, so the source is
        // handed over rather than read back off `self` (which reads `None`
        // here and so would never resolve a cell's skill).
        let ours = extras
            .as_ref()
            .is_some_and(|e| e.ai == crate::campaign::custom::Ai::Ours);
        let ai_skill_scale = difficulty
            .filter(|_| !ours && other_disc.is_none() && track_file.is_none())
            .and_then(|rung| {
                let location = shell.track(mode, &first_track)?.location.clone();
                self.resolve_campaign_ai_skill_scale(
                    &cell,
                    rung,
                    &location,
                    &race_options.source,
                    fedata.as_ref(),
                    shared.as_ref(),
                )
            });
        // A mod event flown by the original driver races the load's ambient skill when its cell
        // resolves none (it authors no `skill`, or its circuit is on another disc), and that
        // reads `race_options.difficulty`: the event's rung, not `[ai] difficulty`. A cell that
        // resolves its skill keeps the launch untouched
        // (`docs/gameplay/ai.md`, "A mod campaign's rung reaches the original driver's skill").
        if let Some(rung) = custom
            .as_ref()
            .filter(|_| ai_skill_scale.is_none())
            .and_then(|(_, _, _, event)| super::load::mod_event_difficulty(event, difficulty))
        {
            race_options.difficulty = rung;
        }
        self.race_options = Some(race_options);
        // A fresh run: whatever an abandoned launch left is dropped, the add-on a 2048 tier
        // launch set kept.
        let add_on = self.run.take().and_then(|run| run.campaign_add_on);
        let run = self.run_mut();
        run.campaign_add_on = add_on;
        run.campaign_home = home;
        run.campaign_cell = Some(cell);
        run.campaign_custom =
            custom
                .zip(extras)
                .map(|((records_title, tiers, words, event), extras)| {
                    crate::campaign::custom::Launch {
                        records_title,
                        tiers,
                        words,
                        tier_targets: event.tier_targets.clone(),
                        ai: event.ai,
                        level: event.level,
                        pilot: extras.pilot,
                    }
                });
        run.campaign_difficulty = difficulty;
        run.campaign_ai_skill_scale = ai_skill_scale;
        run.tournament = is_tournament
            .then(|| oag_raceplay::tournament::Progress::new(leg_entries).with_rule(grid_rule));
        if matches!(
            self.stack.screen(),
            Some(crate::app::screen_stage::Screen::PureChain(_))
        ) {
            self.pop_screen();
        }
        if let Some(campaign) = self.stack.campaign_mut() {
            keep_cursor(&mut self.records, &mut self.selector_phases, campaign);
            self.pop_screen();
        }
        // A title whose own chain has no team step in Zone launches without the screen, as the
        // RACE page's own launch does (`Session::handle_picker`). So does a campaign that flies
        // its own craft: the screen lists the native roster, which that craft is not on.
        let skipped = self
            .run
            .as_ref()
            .is_some_and(|run| run.campaign_add_on.is_some())
            || self
                .shell
                .as_ref()
                .is_some_and(|shell| super::picker::skips_team_step(shell.title, mode));
        // A preset craft: no Team Selection, and nothing of its pick copied in.
        if preset_team.is_some() {
            self.finish_launch();
        } else if skipped || !self.open_ship_picker() {
            self.launch_campaign_race();
        }
    }

    /// The campaign's own launch tail, once `Team Selection` is settled (or
    /// skipped, on a source with no ship picker): the cell already built
    /// `self.race_options` in full, so only the team, variant and livery
    /// that screen picked are copied in before the load. Both campaign exits
    /// come through here - `Session::handle_picker`'s `Kind::Ship` Confirm
    /// and [`Self::launch_campaign_cell`]'s own no-picker fallback - so
    /// neither can race without the team the player picked, which is what
    /// the EndRace loyalty row is keyed on. See
    /// `docs/ui/endrace-screens.md`.
    pub(crate) fn launch_campaign_race(&mut self) {
        if let Some(mut race_options) = self.race_options.take() {
            self.apply_race_team(&mut race_options);
            // A downloadable campaign flies its own roster's craft: the team
            // the player picked is a native one, which is not on it.
            if let Some(add_on) = self.run.as_mut().and_then(|run| run.campaign_add_on.take()) {
                race_options.team = Some(add_on.default_team.to_string());
                race_options.add_on_campaign = Some(add_on.campaign.to_string());
                race_options.hull_variant = None;
                race_options.skin = None;
            }
            self.race_options = Some(race_options);
        }
        self.finish_launch();
    }

    /// `AI_ResolveSkillScale`'s campaign-cell branch
    /// (`docs/ghidra/functions/psp-pulse-usa/race-campaign.md`,
    /// `0x08834df4`, confidence 85): `cell`'s own position on `location`'s
    /// track carries a `stats.xml` in `FEData.wad` reads as, at `rung`.
    ///
    /// `None` on any failure to open or read that file - a title with no
    /// `FEData.wad` at this path (PSP Pulse reads it there; HD/Fury reads the
    /// same file out of its own archives, below; PS2 Pulse ships the same
    /// per-track data under a different archive root this project has not
    /// measured), a track missing its
    /// own record, or `cell` carrying no [`oag_tables::race_campaign::Cell::skill`]
    /// at all (a solo-mode cell has no AI to scale). Every one of those
    /// falls back to [`oag_tables::track_stats::resolve_skill_scale`]'s own
    /// documented default curve rather than refusing the launch - the
    /// original substitutes the same default when its own track table has
    /// not loaded.
    fn resolve_campaign_ai_skill_scale(
        &self,
        cell: &oag_tables::race_campaign::Cell,
        rung: oag_tables::race_campaign::Difficulty,
        location: &str,
        source: &str,
        fedata: Option<&std::sync::Arc<std::sync::Mutex<oag_assets::Archive>>>,
        shared: Option<&crate::app::picker_stage::SharedArchives>,
    ) -> Option<f32> {
        let entry = format!(r"{location}\stats.xml");
        let spec = fedata_spec(source);
        // The menus' worker opened `FEData.wad` ahead (about 30 ms on the Deck, on the frame
        // that launches a cell otherwise); the open here is for where it did not.
        let opened = match fedata {
            Some(archive) => Ok(oag_thread::lock(archive)
                .ok()
                .and_then(|mut archive| archive.read_name(&entry).ok())),
            None => oag_assets::Archive::open(&spec)
                .map(|mut archive| archive.read_name(&entry).ok())
                .map_err(|_| ()),
        };
        let blob = match opened {
            Ok(blob) => blob,
            // HD keeps each circuit's `stats.xml` in its own archives
            // (`/data/environments/<dir>/stats.xml`, seventeen of them) and
            // reads it through the same `%s\stats.xml` format string; its
            // cell branch is Pulse's (`AI_ResolveSkillScale`, `0x000babf8`),
            // measured on RPCS3: the Fury cell `grid8_3_1` gave `-0.07` at
            // Easy and `3.48` at Hard, which this reproduces
            // (`docs/ghidra/functions/ps3-hdfury-eu/ai-controls.md`). Read
            // there only for a title whose campaign flies the original's own
            // opponent, so no other title's campaign tuning moves. Through the
            // menus' archives where the worker opened them.
            Err(()) if self.shell.as_ref()?.title.race.original_opponent => match shared {
                Some(archives) => oag_thread::lock(archives).ok()?.read_name(&entry).ok(),
                None => oag_assets::Archives::open(source, self.shell.as_ref()?.title)
                    .ok()?
                    .read_name(&entry)
                    .ok(),
            },
            Err(()) => return None,
        };
        let stats = blob.and_then(|blob| oag_tables::track_stats::from_blob(&blob).ok());
        oag_tables::track_stats::resolve_skill_scale(cell, rung, stats.as_ref())
    }
}

/// The PSP titles' `FEData.wad` on `source`: where a circuit's `stats.xml` is read from.
pub(super) fn fedata_spec(source: &str) -> String {
    oag_assets::source::archive_spec(source, oag_pulse::archives::FEDATA)
}

/// A mod campaign event's extras, checked against what this machine has.
pub(super) struct Extras {
    /// The other disc's source and circuits, for a cross-disc event.
    other_disc: Option<(String, crate::title_lists::Catalogue)>,
    /// The preset team, by the id this source spells it with.
    team: Option<String>,
    /// The opponents' teams, grid slot 1 first.
    grid_teams: Vec<String>,
    weapons: Option<bool>,
    /// The Eliminator rule set the event asks for.
    eliminator_rules: Option<oag_title::eliminator::RuleSet>,
    difficulty: Option<oag_ai::Difficulty>,
    ai: crate::campaign::custom::Ai,
    pilot: Option<oag_raceplay::pilots::Entry>,
}

impl Session {
    /// Shows `literal` (or the string `id` names) a row above the campaign
    /// screen's footer until the player does anything else.
    fn campaign_notice(&mut self, id: &str, literal: &str) {
        if let Some(campaign) = self.stack.campaign_mut() {
            campaign.notice = Some(campaign.strings.get_or_fallback(id, literal).to_string());
        }
    }

    /// Resolves an event's names against this source, the roster and the discs
    /// this machine can open; an unknown one is refused by name, never swapped.
    fn resolve_custom_event(
        &mut self,
        event: &crate::campaign::custom::Event,
    ) -> Result<Extras, String> {
        let shell = self.shell.as_ref().ok_or("no menus are loaded")?;
        let team_id = |team: &str| {
            shell
                .teams
                .iter()
                .find(|choice| choice.value.eq_ignore_ascii_case(team))
                .map(|choice| choice.value.clone())
                .ok_or_else(|| format!("this source has no team {team:?}"))
        };
        let team = event.team.as_deref().map(team_id).transpose()?;
        let grid_teams = event
            .teams
            .iter()
            .map(|team| team_id(team))
            .collect::<Result<Vec<_>, _>>()?;
        let pilot = match &event.pilot {
            None => None,
            Some(crate::campaign::custom::Pilot::Built(entry)) => Some(entry.clone()),
            Some(crate::campaign::custom::Pilot::Named(name)) => Some(
                self.pilot_roster
                    .find(name)
                    .cloned()
                    .ok_or_else(|| format!("no pilot {name:?} in the mod or the roster"))?,
            ),
        };
        let other_disc = match &event.track_title {
            Some(slug) if *slug != shell.title.slug() => {
                let candidate = self
                    .titles
                    .iter()
                    .find(|candidate| {
                        matches!(
                            &candidate.state,
                            crate::launcher::State::Playable(title) if title.slug() == *slug
                        )
                    })
                    .ok_or_else(|| {
                        format!("the circuit is on {slug}, and no disc of it is here")
                    })?;
                let source = candidate.source.clone();
                let catalogue = self
                    .disc_data
                    .catalogue_now(&source)
                    .map_err(|e| format!("{slug}: {e}"))?
                    .clone();
                Some((source, catalogue))
            }
            _ => None,
        };
        if event.eliminator_rules == Some(oag_title::eliminator::RuleSet::Fury)
            && shell.title.eliminator_fury.is_none()
        {
            return Err(format!("{} offers no FURY Eliminator", shell.title.name));
        }
        Ok(Extras {
            other_disc,
            team,
            grid_teams,
            weapons: event.weapons,
            eliminator_rules: event.eliminator_rules,
            difficulty: event.difficulty,
            ai: event.ai,
            pilot,
        })
    }
}

impl Session {
    /// Files the event just started as its campaign's position, off the render thread (modern
    /// saves: no prompt): 2048's event map, which has no `CampaignStage`, keeps the event's name
    /// in the cursor row's `grid`. The next launch opens on it.
    pub(super) fn keep_event_cursor(&mut self, name: &str) {
        let Some(title) = self.campaign_title() else {
            return;
        };
        let kept = crate::records::CampaignCursor {
            grid: Some(name.to_string()),
            slot: None,
        };
        self.records.set_campaign_cursor(&title, &kept);
        crate::records::save_in_background(&self.records);
    }
}

/// Keeps where `campaign`'s screens stand as that campaign's position and
/// writes the store off the render thread, as the campaign closes or a race
/// launches from it.
fn keep_cursor(
    records: &mut crate::records::Store,
    phases: &mut oag_ui_screens::campaign::pulse::SelectorPhases,
    campaign: &mut CampaignStage,
) {
    *phases = campaign.selector_phases();
    let (title, kept) = campaign.cursor_on_close();
    records.set_campaign_cursor(&title, &kept);
    crate::records::save_in_background(records);
}
