//! `--menu-page campaign-select`/`grid-select`/`cell-select`: the Race
//! Campaign's own screens, split out of `menu_page.rs` under the 1,000-line
//! rule (`scripts/check-file-size.py`) once `campaign-select`'s own arm
//! pushed that file over - a move, with `campaign_kind`/`campaign_page`
//! unchanged. See `oag_game::campaign` for the read this is a still of, and
//! `crate::campaign_stage::Screen::Selection`'s own doc for `Campaign
//! Selection` itself.

use anyhow::{Context, Result};

/// How long a still's `Cell Selection` has been open when `--menu-picker-step-seconds` stands for
/// a cell change and `--menu-entry-seconds` states no age: past the emblems' entry hold.
const STILL_PAGE_AGE_SECONDS: f32 = 10.0;

/// Which Race Campaign screen a `--menu-page` name asks for, and whose: a
/// trailing `=<mod id>/<campaign id>` draws a mod campaign (ADR-0077) found on
/// the mod search path, e.g. `cell-select@1=oag.example-campaign/night-run`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct CampaignPage {
    pub(super) kind: CampaignKind,
    /// The mod campaign's key, `None` for the disc's own.
    pub(super) custom: Option<String>,
}

/// Which Race Campaign screen a `--menu-page` name asks for, if either.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CampaignKind {
    /// `Campaign Selection`, ahead of `Grid` - see
    /// `crate::campaign_stage::Screen::Selection`'s own doc. Refused on
    /// a title whose screen file authors none, the same way [`campaign_page`]
    /// already refuses a source with no campaign at all. `selected` is the
    /// entry's position in the screen's `campaignList` (`0`, the default, is
    /// Fury on HD and 2048 on Omega), spelled `campaign-select` and
    /// `campaign-select@1`.
    Selection { selected: usize },
    /// `hd_base` picks HD's base `grid0`..`grid7` over Fury's (the default,
    /// see [`campaign_page`]), and `tier` the page within them. Spelled
    /// `grid-select`, `grid-select-hd` and `grid-select-hd@3`.
    Grid { hd_base: bool, tier: usize },
    /// `hd_base` as on `Grid`: `cell-select-hd` draws the base campaign's first
    /// grid, `cell-select` Fury's. `tier` picks another grid (`cell-select@2`).
    Cell { hd_base: bool, tier: usize },
}

#[must_use]
pub(super) fn campaign_kind(page: &str) -> Option<CampaignPage> {
    let (page, custom) = match page.split_once('=') {
        Some((page, key)) => (page, Some(key.to_string())),
        None => (page, None),
    };
    campaign_kind_of(page).map(|kind| CampaignPage { kind, custom })
}

fn campaign_kind_of(page: &str) -> Option<CampaignKind> {
    let (name, tier) = match page.split_once('@') {
        Some((name, tier)) => (name, tier.parse().ok()?),
        None => (page, 0),
    };
    match name {
        "campaign-select" | "campaign_select" => Some(CampaignKind::Selection { selected: tier }),
        "grid-select" | "grid_select" => Some(CampaignKind::Grid {
            hd_base: false,
            tier,
        }),
        "grid-select-hd" | "grid_select_hd" => Some(CampaignKind::Grid {
            hd_base: true,
            tier,
        }),
        "cell-select" | "cell_select" => Some(CampaignKind::Cell {
            hd_base: false,
            tier,
        }),
        "cell-select-hd" | "cell_select_hd" => Some(CampaignKind::Cell {
            hd_base: true,
            tier,
        }),
        _ => None,
    }
}

/// Renders a `--menu-page` frame: `list` through `renderer`, with
/// `shot`'s flyer card between its backdrop and its widgets when it has one.
/// Exactly `Renderer::render` when it has none.
#[allow(clippy::too_many_arguments)]
pub(super) fn render_frame(
    shot: Option<&FlyerShot>,
    renderer: &mut crate::render::Renderer,
    gpu: (&wgpu::Device, &wgpu::Queue, wgpu::TextureFormat),
    encoder: &mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    list: &[oag_ui::frontend::Draw],
    viewport: (f32, f32, f32, f32),
    target: ((u32, u32), oag_display::space::Space),
    clip: Option<(usize, f32, f32)>,
) {
    let (device, queue, format) = gpu;
    match shot {
        Some(shot) => shot.render(
            renderer, device, queue, format, encoder, view, list, viewport, target.0, target.1,
        ),
        None => renderer.render(device, queue, encoder, view, list, viewport, clip),
    }
}

/// The flyer card `--menu-page grid-select` owes the frame between its
/// backdrop and its widgets - see [`crate::flyer::render_list`].
pub(super) struct FlyerShot {
    flyers: crate::flyer::Flyers,
    shows: Vec<crate::flyer::Show>,
    /// How many of the list's first draws are the backdrop.
    split: usize,
}

impl FlyerShot {
    /// The shot's cards as the Fury backdrop's scene layer, for the frames a still
    /// settles over - see [`crate::flyer::Flyers::scene_layer`].
    pub(super) fn scene_layer(
        &self,
        space: oag_display::space::Space,
        inset: f32,
    ) -> impl FnMut(crate::render::SceneLayer<'_>) + '_ {
        self.flyers.scene_layer(&self.shows, space, inset)
    }

    /// Renders `list` into `view` with the card in between.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn render(
        &self,
        renderer: &mut crate::render::Renderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        list: &[oag_ui::frontend::Draw],
        viewport: (f32, f32, f32, f32),
        target_size: (u32, u32),
        space: oag_display::space::Space,
    ) {
        crate::flyer::render_list(
            renderer,
            wgpu::LoadOp::Clear(wgpu::Color::BLACK),
            (device, queue, format),
            encoder,
            view,
            (list, self.split),
            (viewport, target_size, space),
            Some((&self.flyers, &self.shows)),
            None,
            false,
        );
    }
}

use oag_raceplay::campaign::unlock::{campaign_tier, to_campaign_difficulty};

/// What the footer of a campaign still shows of the player: the tag in its box and, when the
/// original's frame is being matched, the one message its ticker had on screen.
pub(super) struct Footer<'a> {
    pub tag: &'a str,
    pub pin: Option<oag_ui_screens::campaign::footer::TickerPin>,
    /// The `Default`-role face the ticker's text is measured through.
    pub font: &'a oag_ui::font::Atlas,
    /// How the title lays its text pens out, for that measure.
    pub pens: oag_ui::font::Pens,
}

/// Draws `Campaign Selection`, `Grid Selection` on its first tier, or `Cell
/// Selection` on that tier's own cells - the same shape
/// [`super::menu_page::picker_page`] draws the race box's two screens in,
/// minus a preview mesh: neither campaign screen authors one. See
/// `oag_game::campaign` for the read this is a still of.
/// What [`campaign_page`] draws a still from beyond the page and the archives.
pub(super) struct CampaignPageArgs<'a> {
    pub(super) strings: &'a oag_ui::language::StringTable,
    /// The boot's own circuit-name column - the one `crate::app::session::campaign::open_campaign`
    /// hands the live session - so `Track` on HD's `Cell Selection` names
    /// the circuit rather than falling back to its raw id.
    pub(super) circuit_names: &'a oag_ui::language::CircuitNames,
    /// **HD/Fury only, `None` on every other title.** The chosen language's
    /// own `entries.xml` path - resolves `Campaign Selection`'s own four
    /// idstrings off `DATA06`'s copy, the same overlay
    /// `crate::app::session::campaign::open_campaign` applies for a live
    /// session; see `oag_game::campaign::hd_selection_string_overlay`'s own
    /// doc for why this is not already in `strings`.
    pub(super) entries_path: Option<&'a str>,
    pub(super) faces: oag_ui_screens::picker::FaceScales,
    pub(super) grid: [f32; 2],
    pub(super) backdrop: Option<oag_ui::menu::Picture>,
    pub(super) skin: &'a oag_ui::menu::Skin,
    pub(super) frame: &'a oag_ui::menu::Frame,
    /// `&mut`, extended in place with the hex textures neither screen's XML
    /// shares with `Skin.xml` - the same `*sprites = sprites.extended(...)`
    /// idiom `picker_stills` already uses, so the sheet `Renderer::new` builds
    /// from further down `run` is the one these two textures actually landed
    /// on.
    pub(super) sprites: &'a mut oag_hud::sprite::Sheet,
    /// The front-end root's own `FEGlobals` - see `crate::campaign::load`'s
    /// own doc for why a still needs this too, not only the live session.
    pub(super) fallback_globals: &'a [(&'a str, &'a str)],
    pub(super) title: &'static oag_title::Title,
    pub(super) platform: oag_disc::Platform,
    pub(super) tracks: &'a [oag_raceplay::catalogue::Track],
    /// Read-only, off whatever `<config dir>/oag/records.toml` already holds -
    /// the same "read, never write" rule the `records` `--menu-page` and
    /// `crate::race_capture::CaptureOptions::previous_best` both already follow, applied
    /// here so a locked/unlocked grid or cell in this still matches what a
    /// live session (`crate::app::campaign_stage::CampaignStage`) would show
    /// for the same file, rather than always drawing the fresh-profile
    /// reading `GridSummary::from_grid`/`CellSelection::new` give on their
    /// own. A capture with no file, or a title/cell this machine has never
    /// raced under, draws exactly the fresh-profile numbers either way.
    pub(super) records: &'a oag_records::Store,
    /// `--menu-picker-seconds`: how long after the screen opened `Selector`'s
    /// pulse is drawn at (`SelectorPulse`); `None` draws it at clock 0.
    pub(super) pulse_seconds: Option<f32>,
    /// `--menu-model-seconds`: the moment of its own animation the flyer card is drawn
    /// at ([`crate::flyer::Flyers::card_seconds`]); `None` draws it at
    /// [`crate::flyer::SETTLED_SECONDS`].
    pub(super) card_seconds: Option<f32>,
    /// `--menu-entry-seconds`: how long the page's `vwipe` images have run; `None` draws them
    /// finished. `--menu-picker-step-seconds`: seconds since the cell or the rung changed on
    /// `Cell Selection`, `None` for no change.
    pub(super) entry_step: (Option<f32>, Option<f32>),
    /// `--menu-title-seconds`: where the card title's glow ladder stands; `None` follows `pulse_seconds`.
    pub(super) title_seconds: Option<f32>,
    /// Measures the footer legend's words for a title that flows it, as the live session does.
    pub(super) legend_ink: oag_ui_screens::campaign::footer::flow::Ink<'a>,
    pub(super) footer: Footer<'a>,
}

pub(super) fn campaign_page(
    page: CampaignPage,
    archives: &mut oag_assets::Archives,
    args: CampaignPageArgs<'_>,
) -> Result<(
    Vec<oag_ui::frontend::Draw>,
    Option<FlyerShot>,
    super::menu_page::TickerClip,
)> {
    let CampaignPageArgs {
        strings,
        circuit_names,
        entries_path,
        faces,
        grid,
        backdrop,
        skin,
        frame,
        sprites,
        fallback_globals,
        title,
        platform,
        tracks,
        records,
        pulse_seconds,
        card_seconds,
        entry_step,
        title_seconds,
        legend_ink,
        footer,
    } = args;
    let (entry_seconds, step_seconds) = entry_step;

    let mut campaign = crate::campaign::load(
        archives,
        strings,
        faces,
        grid,
        sprites,
        fallback_globals,
        title,
        tracks,
    )
    .context("this source has no Race Campaign to show")?;
    if let Some(law) = title.front_end.and_then(|front_end| front_end.legend_flow) {
        campaign.flow_footer(law, legend_ink);
    }
    let kind = page.kind;
    // A mod campaign: the disc's screens, its grids replaced, as
    // `Session::open_campaign` does live.
    let custom = match &page.custom {
        Some(key) => {
            let mods = crate::mods::Mods::load_for_profile()?;
            let installed = mods.installed_for(title, platform, &|_| true);
            for (mod_id, reason) in &installed.failed {
                log::error!("mod {mod_id}: campaign left out: {reason}");
            }
            Some(
                installed
                    .get(key)
                    .cloned()
                    .with_context(|| format!("no mod campaign {key} for {}", title.name))?,
            )
        }
        None => None,
    };
    let with_words;
    let strings = match custom.as_ref().map(|custom| &custom.words) {
        Some(words) => {
            let mut table = strings.clone();
            crate::campaign::custom::layer_words(&mut table, words, None);
            with_words = table;
            &with_words
        }
        None => strings,
    };
    let mut campaign = campaign;
    if let Some(custom) = &custom {
        campaign.grids.clone_from(&custom.grids);
        campaign.selection_layout = None;
        campaign.chooser = None;
    }
    // The player's tag and the pinned ticker message (`--menu-ticker`), as `capture` gives
    // the picker pages' footer. Read before `campaign.sprites` moves out below.
    if let Some(legend) = campaign.nav_legend.as_mut() {
        legend.set_tag(footer.tag);
    }
    if let (Some(layout), Some(pin)) = (campaign.ticker.as_mut(), footer.pin) {
        layout.pin = Some(pin);
    }
    // The picker pages' rule (`menu_page::picker_footer`): the pinned message, else the capture
    // seed's rotation frozen at its start.
    let tips = crate::records::ticker_tips(
        campaign.ticker.as_ref(),
        strings,
        records,
        crate::records::TICKER_CAPTURE_SEED,
    );
    let measure = oag_ui_screens::shell::fonts::text_ink(footer.font, footer.pens);
    let footer_overlay = crate::campaign::static_footer_overlay(&campaign, &faces, &tips, &measure);
    let ticker_draw = campaign.ticker.as_ref().and_then(|layout| {
        oag_ui_screens::campaign::footer::ticker_draw(layout, 0.0, &tips, &faces, &measure)
            .map(|draw| (draw, layout.viewport))
    });
    let tiers = custom.as_ref().map_or_else(
        || oag_tables::race_campaign::MedalTiers::standard().clone(),
        |custom| custom.tiers.clone(),
    );
    // The medal art a mod asks for, as `Session::open_campaign` resolves it live.
    let medal_art = crate::campaign::medal_art::apply(
        &crate::mods::Mods::load_for_profile()?.installed_for(title, platform, &|_| true),
        custom.as_ref(),
        || crate::launcher::survey(&oag_source::source::candidates()),
        &mut campaign.sprites,
    );
    *sprites = campaign.sprites;
    let page_clock = entry_seconds.map_or(oag_ui::screen::EntryClock::finished(), |seconds| {
        oag_ui::screen::EntryClock::at(seconds)
    });
    let is_hd = crate::campaign::draws_hd_campaign(title);
    // A cell's own best saved medal, by `name` - see `records`' own doc
    // above for why this reads the real file rather than always `None`.
    let campaign_title = custom.as_ref().map_or_else(
        || oag_records::campaign_title(title, platform),
        |custom| custom.records_title.clone(),
    );
    // A mod campaign's `open`/`requires` locks and hidden cells, as
    // `CampaignStage::open_cell_selection` applies them.
    let folders = crate::class_names::folders(tracks);
    let cell_model = |cells: Vec<oag_tables::race_campaign::Cell>, which: usize| {
        let build = |cells: Vec<oag_tables::race_campaign::Cell>| {
            let model = oag_ui_screens::campaign::CellSelection::with_medals(cells, &|name| {
                campaign_tier(records.campaign_medal(&campaign_title, name)?, &tiers)
            })
            .with_medal_art(medal_art.clone())
            .with_tiers(tiers.clone())
            .with_class_words(&|cell| {
                crate::class_names::event_word(title, &folders, cell, strings)
            });
            // The earned rung picks the atlas block; the swatch ignores it, and a still of the
            // swatch keeps drawing the row text it always did.
            let model = if medal_art == oag_ui_screens::campaign::MedalArt::Swatch {
                model
            } else {
                model.with_difficulty(&|name| {
                    records
                        .campaign_medal(&campaign_title, name)?
                        .best_difficulty
                        .map(to_campaign_difficulty)
                })
            };
            match &custom {
                Some(custom) => model
                    .with_fixed_locks(&|name| {
                        custom.fixed_lock(
                            name,
                            &oag_raceplay::campaign::unlock::campaign_medal_of(
                                records,
                                &campaign_title,
                                &tiers,
                            ),
                        )
                    })
                    .with_tier_targets(&|name| {
                        Some(custom.event(name)?.tier_targets.flat().to_vec())
                    }),
                None => model,
            }
        };
        let mut model = build(cells.clone());
        if let Some(custom) = &custom
            && custom.reveal(which) == oag_mod::campaign::Reveal::Hidden
        {
            let locked = model.locked_names();
            if !locked.is_empty() && locked.len() < cells.len() {
                model = build(
                    cells
                        .into_iter()
                        .filter(|c| !locked.contains(&c.name))
                        .collect(),
                );
            }
        }
        model
    };
    let medal_of = |cell_name: &str| {
        campaign_tier(records.campaign_medal(&campaign_title, cell_name)?, &tiers)
    };
    // A mod campaign's grid asks for what its events can award, not the best tier everywhere.
    let summarise = |grid: &oag_tables::race_campaign::Grid| {
        let mut summary =
            oag_ui_screens::campaign::GridSummary::from_grid_with_medals(grid, &tiers, &medal_of);
        if let Some(custom) = &custom {
            summary.max_points = custom.max_points(grid);
        }
        summary
    };
    // [`medal_of`]'s own sibling for `oag_ui_screens::campaign::CellSelection::with_difficulty`
    // - **HD only**, per that method's own doc; read unconditionally here
    // the same way `medal_of` is, since it answers `None` on every non-HD
    // row regardless.
    let difficulty_of = |cell_name: &str| {
        records
            .campaign_medal(&campaign_title, cell_name)?
            .best_difficulty
            .map(to_campaign_difficulty)
    };
    // See `entries_path`'s own doc: HD only, and only when the chosen
    // language actually has an `entries.xml` to overlay `DATA06`'s copy of
    // `Campaign Selection`'s own four idstrings onto.
    let overlaid_strings = is_hd.then_some(entries_path).flatten().map(|path| {
        let overlay = crate::campaign::hd_selection_string_overlay(archives, path);
        let mut merged = strings.clone();
        merged.merge(overlay);
        merged
    });
    let strings = overlaid_strings.as_ref().unwrap_or(strings);
    // **HD/Fury only.** A still has no `Campaign Selection` step to narrow
    // `campaign.grids` the way `CampaignStage::open_grid_selection` always
    // does before a live session ever draws `Grid Selection`/`Cell
    // Selection` - undoing that narrowing here (`Grid`/`Cell` below used to
    // read `campaign.grids` whole, all sixteen) drew a page counter no real
    // screen ever shows: `Event 01/16` where RPCS3's own frame reads `Event
    // 01/08` (`docs/ui/campaign-screens.md`'s "measured on RPCS3" section).
    // Defaults to `Fury` - the measured default `CampaignSelection::new`
    // itself starts on and the campaign every RPCS3 reference frame this
    // pass found is actually of (a scratch directory, not kept,
    // `lane-hd-sel/rpcs3-campaign-selection`) - so a `--menu-page`
    // `grid-select`/`cell-select` still is directly comparable to those
    // frames rather than to a base-campaign state nothing on disk shows.
    // `campaign.grid_layout_fury` is `Fury`'s own screen (a `pub` field,
    // already loaded by `crate::campaign::load_hd`); falls back to the base
    // `Wipeout HD` campaign only when a source's `DATA06` copy is missing or
    // incomplete and `grid_layout_fury` is `None` (`Campaign::selection_layout`'s
    // own doc: the two are `Some`/`None` together).
    let base_hd = matches!(
        kind,
        CampaignKind::Grid { hd_base: true, .. } | CampaignKind::Cell { hd_base: true, .. }
    );
    let wanted = if base_hd { "HD" } else { "Fury" };
    let entry = campaign.chooser.as_ref().and_then(|chooser| {
        chooser
            .entries()
            .iter()
            .find(|entry| entry.tag() == Some(wanted))
    });
    let (hd_grids, hd_grid_layout) = match entry {
        // A mod campaign pages all of its own grids on the base layout.
        _ if custom.is_some() => (&campaign.grids[..], &campaign.grid_layout),
        Some(entry) => (
            campaign.grids.get(entry.grids.clone()).unwrap_or(&[]),
            &entry.layout,
        ),
        None => (
            campaign
                .grids
                .get(oag_hd::campaign::HD_GRID_RANGE)
                .unwrap_or(&[]),
            &campaign.grid_layout,
        ),
    };
    let mut flyer_name = None;
    let mut cell_page = false;
    let mut selected_campaign = None;
    let layers = if is_hd {
        match kind {
            CampaignKind::Selection { selected } => {
                let Some(layout) = campaign.selection_layout.as_ref() else {
                    anyhow::bail!(
                        "this source has no Campaign Selection screen - DATA06's own copy of \
                         {} is missing or incomplete, see oag_hd::campaign::SCREEN_ENTRY's own doc",
                        oag_hd::campaign::SCREEN_ENTRY
                    );
                };
                let chooser = campaign.chooser.clone().with_context(|| {
                    "this source has no Campaign Selection screen to read".to_string()
                })?;
                let model = oag_ui_screens::campaign::selection::CampaignSelection::at(
                    chooser,
                    oag_ui_screens::campaign::selection::Campaign::new(selected),
                );
                selected_campaign = Some(model.selected());
                // No progress source in a still - `0` earned, the same
                // fresh-profile reading `GridSelection::new`'s own bare
                // `from_grid` call gives every other number below. The
                // denominator is not progress, though - a campaign's own
                // total cell count never depends on a save file - so it is
                // summed here the same way `CampaignStage::campaign_gold_medals`
                // does live.
                let gold: Vec<(u32, u32)> = model
                    .chooser()
                    .entries()
                    .iter()
                    .map(|entry| {
                        let total = campaign
                            .grids
                            .get(entry.grids.clone())
                            .unwrap_or(&[])
                            .iter()
                            .map(|grid| u32::try_from(grid.cells.len()).unwrap_or(u32::MAX))
                            .sum::<u32>();
                        (0, total)
                    })
                    .collect();
                oag_ui_screens::campaign::selection::draw_list(
                    &model,
                    layout,
                    skin,
                    frame,
                    strings,
                    &gold,
                    0,
                    backdrop,
                    false,
                    &|src| sprites.get(src),
                    &footer_overlay,
                    match &campaign.flyers {
                        Some(flyers) if !flyers.selection_shows(model.selected()).is_empty() => {
                            oag_ui_screens::campaign::selection::Cards::Settled(f32::INFINITY)
                        }
                        _ => oag_ui_screens::campaign::selection::Cards::Missing,
                    },
                )
            }
            CampaignKind::Grid { tier, .. } => {
                let mut model = oag_ui_screens::campaign::GridSelection::new(
                    hd_grids.iter().map(&summarise).collect(),
                );
                model.set_index(tier);
                *model.entry_mut() = page_clock;
                flyer_name = model.selected().and_then(|grid| grid.flyer_name.clone());
                oag_ui_screens::campaign::hd::hd_grid_draw_list(
                    &model,
                    hd_grid_layout,
                    skin,
                    frame,
                    strings,
                    backdrop,
                    false,
                    &|src| sprites.get(src),
                    &footer_overlay,
                )
            }
            CampaignKind::Cell { tier, .. } => {
                // `crate::campaign::load` already refuses an empty grid
                // list (`"no grid in ... parsed"`), so `get` is `None`
                // only on a tier past the end; the fallback below is a zeroed
                // summary rather than a panic, on the same "a still draws
                // something honest rather than crashing" terms the rest of
                // this module follows.
                let grid = hd_grids.get(tier);
                flyer_name = grid.and_then(|grid| grid.flyer_name.clone());
                cell_page = true;
                let cells = grid.map(|grid| grid.cells.clone()).unwrap_or_default();
                // HD/Fury's own fresh-profile default rung is `Easy`, not
                // Pulse's `Medium` - see
                // `oag_ui_screens::campaign::CellSelection::difficulty`'s own doc for
                // the RPCS3 measurement. Already inside `is_hd` here, so
                // unconditional.
                let mut model = oag_raceplay::campaign::screens::with_opening_difficulty(
                    cell_model(cells, tier).with_difficulty(&difficulty_of),
                    records,
                    &campaign_title,
                    true,
                );
                *model.entry_mut() = page_clock;
                if let Some(since) = step_seconds {
                    // A page already open for `entry_seconds`, or for [`STILL_PAGE_AGE_SECONDS`]
                    // with none stated, whose cell changed `since` seconds ago.
                    let entry = entry_seconds.unwrap_or(STILL_PAGE_AGE_SECONDS);
                    *model.entry_mut() = oag_ui::screen::EntryClock::at(entry);
                    model.set_refreshed_at(Some((entry - since).max(0.0)));
                }
                let grid_summary = grid
                    .map_or(oag_ui_screens::campaign::GridSummary::empty(), |grid| {
                        summarise(grid)
                    });
                oag_ui_screens::campaign::hd::hd_cell_draw_list(
                    &model,
                    &campaign.cell_layout,
                    skin,
                    frame,
                    strings,
                    circuit_names,
                    tier,
                    hd_grids.len().max(1),
                    &grid_summary,
                    &oag_ui_screens::campaign::hd::CellArt {
                        next_flyer: hd_grids
                            .get(tier + 1)
                            .and_then(|grid| grid.flyer_name.as_deref()),
                        fury: !base_hd && campaign.chooser.is_some(),
                        track_emblems: &campaign.circuit_emblems,
                        medal_tier_rows: title.campaign.medal_rows(),
                    },
                    backdrop,
                    false,
                    &|src| sprites.get(src),
                    &footer_overlay,
                )
            }
        }
    } else {
        match kind {
            CampaignKind::Selection { .. } => {
                anyhow::bail!(
                    "Campaign Selection is the screen of a title whose CellMode_Definition.xml authors one - this source has none"
                );
            }
            CampaignKind::Grid { .. } => {
                let model = oag_ui_screens::campaign::GridSelection::new(
                    campaign.grids.iter().map(&summarise).collect(),
                )
                .with_medal_art(medal_art.clone())
                .with_tiers(tiers.clone());
                let mut model = model;
                model.pulse_mut().set_seconds(pulse_seconds.unwrap_or(0.0));
                model.pulse_mut().set_text_seconds(title_seconds);
                oag_ui_screens::campaign::grid_draw_list(
                    &model,
                    &campaign.grid_layout,
                    skin,
                    frame,
                    strings,
                    backdrop,
                    false,
                    &|src| sprites.get(src),
                    &footer_overlay,
                )
            }
            CampaignKind::Cell { tier, .. } => {
                // The grid `@N` names, the first by default.
                let cells = campaign
                    .grids
                    .get(tier)
                    .map(|grid| grid.cells.clone())
                    .unwrap_or_default();
                let model = oag_raceplay::campaign::screens::with_opening_difficulty(
                    cell_model(cells, tier),
                    records,
                    &campaign_title,
                    false,
                );
                let mut model = model;
                model.pulse_mut().set_seconds(pulse_seconds.unwrap_or(0.0));
                model.pulse_mut().set_text_seconds(title_seconds);
                oag_ui_screens::campaign::cell_draw_list(
                    &model,
                    &campaign.cell_layout,
                    skin,
                    frame,
                    strings,
                    backdrop,
                    false,
                    &|src| sprites.get(src),
                    &footer_overlay,
                )
            }
        }
    };
    let layers = crate::campaign::gate_glow(campaign.frontend_glow, skin, layers);
    let split = layers.backdrop.len();
    let shot = campaign.flyers.and_then(|mut flyers| {
        if let Some(seconds) = card_seconds {
            flyers.card_seconds = seconds;
        }
        let shows = match (flyer_name, selected_campaign) {
            (Some(name), _) if cell_page => vec![crate::flyer::Flyers::cell_show(&name)],
            (Some(name), _) => vec![flyers.grid_show(&name)],
            (None, Some(selected)) => flyers.selection_shows(selected),
            (None, None) => return None,
        };
        Some(FlyerShot {
            flyers,
            shows,
            split,
        })
    });
    let list = layers.flatten();
    // The pinned message is clipped to the ticker's viewport: its index in the flattened list
    // is found by equality, as `menu_page` does.
    let clip = ticker_draw.and_then(|(mut draw, [x, _, width, _])| {
        skin.reach().chrome(&mut draw);
        let at = list.iter().position(|d| *d == draw)?;
        Some((at, x, x + width))
    });
    Ok((list, shot, clip))
}
