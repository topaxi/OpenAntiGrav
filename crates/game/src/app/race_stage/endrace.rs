//! The EndRace flow a finished race holds open: `EndRace Results` ->
//! (`EndRace Rewards`, campaign only) -> `EndRace Menu`. See
//! `oag_ui_screens::endrace` for the model and the drawing, `crate::endrace` for
//! the disc read, and `crate::app::session::endrace` for the flow that
//! drives one - the same split `crate::app::campaign_stage`/
//! `crate::app::session::campaign` make for the Race Campaign's own
//! screens.
//!
//! **Drawn inside `Stage::Race`, not `Stage::Menu`.** A finished race's own
//! scene is already left exactly as the finishing tick left it -
//! `RaceStage::draw_hud`'s own doc, unchanged by this - so the "screens over
//! a frozen race" picture the reference frames show falls out for free from
//! the world simply not being ticked any more, the same mechanism
//! `crate::scoreboard::Overlay` already draws its own table over. This
//! stays there rather than moving to `MenuStage`'s own `frozen_race`
//! compositing, which holds a *captured* backdrop texture for a race left
//! behind entirely - a different mechanism for a picture this one already
//! has. **Chosen**, not the only shape this could have taken.

use anyhow::Result;

use oag_ui_screens::endrace::{
    EliminationResults, EndRaceMenu, FieldResults, Headline, MenuOption, PeopleResults, Results,
    Rewards, TournamentResults, TournamentRow, ZoneResults,
};

use crate::render::Renderer;

mod endrace_flow;
mod event;
use endrace_flow::{Flow, Which};
mod endrace_voice;
#[cfg(test)]
mod speaker_tests;
mod tour;
pub(crate) use endrace_voice::voice_for;

/// `EndRace Results`' own model, title-dispatched: Pulse's per-lap table, or
/// Wipeout HD/Fury's whole-field standings grid
/// ([`oag_ui_screens::endrace::hd`]). Carrying both behind one enum, rather than an
/// `Option` of each, is what keeps [`EndRaceRuntime::draw`] from being able
/// to hold a Pulse model against an HD screen layout (or the reverse) -
/// exactly the mismatch `crate::endrace::load`'s own title dispatch
/// already prevents on the read side.
#[derive(Debug)]
pub(crate) enum ResultsModel {
    Pulse(Results),
    /// A Tournament leg's own results - Pulse only, off
    /// `EndRaceResults_OnEnter`'s `case 4: case 0x10:` block, cycling every
    /// three seconds between this leg's own placings and the running
    /// standings. See [`oag_ui_screens::endrace::TournamentResults`].
    PulseTournament(TournamentResults),
    /// An Eliminator race's field, ranked by kills - Pulse only, off
    /// `EndRaceResults_PopulateEliminationTable`. See
    /// [`oag_ui_screens::endrace::EliminationResults`].
    PulseElimination(EliminationResults),
    /// A Zone run's six statistics - Pulse only, off
    /// `EndRaceResults_PopulateZoneTable`. See [`oag_ui_screens::endrace::ZoneResults`].
    PulseZone(ZoneResults),
    /// A race several people flew (split screen) - Pulse's own multiplayer table,
    /// one row per craft with each person named. See
    /// [`oag_ui_screens::endrace::PeopleResults`].
    PulsePeople(PeopleResults),
    /// A race two people flew, on a pressing that authors (or borrows) `EndRace Results
    /// Split`: one lap table each, `Vec` index = seat. See [`oag_ui_screens::endrace::split`].
    PulseSplit(Vec<Results>),
    Hd(FieldResults),
}

/// The screens' own content, built once when the race finishes, and which
/// one is current. `rewards` is `None` on Wipeout HD/Fury, whose original
/// never enters its own `EndRace Rewards` (`docs/formats/hd-endrace-screens.md`)
/// even though the layout is read; [`Which::Rewards`] is then simply never
/// reached, the same way [`Which::Menu`]'s own
/// `Endrace Difficulty` list is authored but never driven.
pub(crate) struct EndRaceRuntime {
    screens: crate::endrace::EndRaceScreens,
    skin: oag_ui::menu::Skin,
    frame: oag_ui::menu::Frame,
    strings: oag_ui::language::StringTable,
    renderer: Renderer,
    results: ResultsModel,
    rewards: Option<Rewards>,
    /// `EndRace Rewards Split`'s panels, one per person, when [`ResultsModel::PulseSplit`]
    /// is the model: the screen follows `Results Split` as the file's redirect says.
    split_rewards: Vec<Rewards>,
    menu: EndRaceMenu,
    flow: Flow,
    /// `EndRace Rewards`' trophy for this race's medal, when a campaign
    /// cell awarded one and its `.vex` decoded - `crate::endrace::Trophy`,
    /// drawn over the screen's own draw list with the `Mode3D` camera the
    /// disc authors for it.
    trophy: Option<(crate::preview::Preview, oag_ui::screen::Model)>,
    /// The place and medal lines this race's screens speak; `None` on a title
    /// whose triggers were not read (Wipeout HD/Fury).
    voice: endrace_voice::Speaker,
    /// How the field table is rebuilt when the race's board is retaken (a craft crossed the line
    /// after the person did), for the two tables that list the whole field.
    field: Option<FieldFeed>,
    /// A Tournament's standings page, alternating with the leg's table.
    standings: Option<tour::Pages>,
    /// A 2048 event's own results page, over the same table.
    event: Option<event::Page>,
    /// Whether a confirm does nothing here yet, so no prompt offers one.
    pub(crate) confirm_held: bool,
}

/// What [`EndRaceRuntime::refresh_field`] needs beside the board: the grid's team column and
/// which board the table shows.
struct FieldFeed {
    /// The team ids in slot order, in the shape the table's builder takes (`team_keys` for HD's
    /// `Results`, `SimRace::slot_teams` for Pulse's people table).
    roster: Vec<String>,
    /// `SimRace::results_revision` of the board the table was built from.
    revision: u32,
}

impl std::fmt::Debug for EndRaceRuntime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EndRaceRuntime")
            .field("which", &self.flow.which())
            .finish()
    }
}

/// Everything about a race's EndRace flow that does not depend on how the race went: the
/// screens read off the disc, the renderer with its sprite sheet uploaded, and the trophy
/// previews. Built on a worker while the race runs (`Session::start_endrace_prefetch`), so the
/// frame that crosses the line only assembles it with the results.
pub(crate) struct EndRacePrep {
    screens: crate::endrace::EndRaceScreens,
    renderer: Renderer,
    /// The `FE Style` the screens were read in, which the frame's block corners follow.
    style: crate::front_end_style::ScreenStyle,
    /// One preview per decoded trophy, with the medal it stands for and its placement. Empty
    /// unless the race is a campaign cell, the only race `EndRace Rewards` shows a medal for.
    trophies: Vec<(
        oag_tables::race_campaign::Medal,
        crate::preview::Preview,
        oag_ui::screen::Model,
    )>,
}

impl EndRacePrep {
    /// The screens read in `screens`, with the GPU side built for `format`. `with_trophies` is
    /// whether the race can award a medal; a trophy that will not build draws nothing.
    #[allow(
        clippy::too_many_arguments,
        reason = "one build site, each a separate fact"
    )]
    pub(crate) fn build(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        anisotropy: oag_mesh_render::mesh_render::Anisotropy,
        atlas: oag_ui::font::Atlas,
        mut screens: crate::endrace::EndRaceScreens,
        style: crate::front_end_style::ScreenStyle,
        with_trophies: bool,
    ) -> Result<Self> {
        let renderer = Renderer::new(device, queue, format, None, atlas, &screens.sprites)?;
        let decoded = std::mem::take(&mut screens.trophies);
        let trophies = decoded
            .into_iter()
            .filter(|_| with_trophies)
            .filter_map(|trophy| {
                let placement = trophy.placement.model;
                match crate::preview::Preview::new(device, queue, format, anisotropy, trophy.mesh) {
                    Ok(preview) => Some((trophy.medal, preview, placement)),
                    Err(error) => {
                        log::warn!("{}: {error:#} - the trophy draws nothing", placement.src);
                        None
                    }
                }
            })
            .collect();
        Ok(Self {
            screens,
            renderer,
            style,
            trophies,
        })
    }

    /// The faces a screen's `font="Title"` and `font="buttons"` widgets draw in, beside the one
    /// atlas the renderer was built with.
    pub(crate) fn install_faces(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        skin: &oag_title::MenuSkin,
        font: &oag_ui::font::Atlas,
        title_font: Option<oag_ui::font::Atlas>,
        buttons_font: Option<oag_ui::font::Atlas>,
    ) {
        crate::boot::fonts::install_faces(
            &mut self.renderer,
            device,
            queue,
            skin,
            font,
            title_font,
            buttons_font,
        );
    }

    /// The screens, for the choices a finished race makes against what the disc authors.
    pub(crate) fn screens(&self) -> &crate::endrace::EndRaceScreens {
        &self.screens
    }
}

impl EndRaceRuntime {
    /// The hints this flow's last pass drew. See `Renderer::hints`.
    pub(crate) fn hints(&self) -> &[oag_ui::hints::Hint] {
        self.renderer.hints()
    }

    /// Sets the button-prompt substitution on this flow's own renderer. See
    /// `session::prompts`.
    pub(crate) fn set_prompt_substitution(&mut self, substitution: oag_ui::prompt::Substitution) {
        self.renderer.set_prompt_substitution(substitution);
    }

    /// # Errors
    ///
    /// Propagates [`crate::render::Renderer::new`]'s own pipeline-build
    /// errors.
    #[allow(
        clippy::too_many_arguments,
        reason = "one build site, each a separate fact"
    )]
    pub(crate) fn new(
        prep: EndRacePrep,
        skin: oag_ui::menu::Skin,
        frame: oag_ui::menu::Frame,
        strings: oag_ui::language::StringTable,
        results: ResultsModel,
        rewards: Option<Rewards>,
        split_rewards: Vec<Rewards>,
        menu: EndRaceMenu,
        runs_on_after_the_end: bool,
        voice: Option<crate::endrace_voice::Voice>,
    ) -> Self {
        let EndRacePrep {
            screens,
            mut renderer,
            style,
            trophies,
        } = prep;
        let frame = style.frame(&frame);
        let mut rewards = rewards;
        if let Some(loyalty) = rewards.as_mut().and_then(|r| r.loyalty.as_mut()) {
            let line = loyalty.line(&strings);
            loyalty.reveal.line_width = Some(oag_ui::font::measure(renderer.face(), &line));
        }
        // `Race End Photo` first after a finish by the line wherever the
        // disc's screen read (Pulse), and nowhere else: Wipeout HD/Fury's
        // equivalent was not read, so its panels come up at once as they
        // always did.
        let flow = Flow::new(endrace_flow::opens_on_photo(
            runs_on_after_the_end,
            screens.photo.is_some(),
            matches!(results, ResultsModel::Hd(_)),
        ));
        renderer.set_space(skin.space());
        // Wipeout HD/Fury steps its options in their Blocks' own on-screen
        // order - see `oag_ui_screens::endrace::hd::hd_screen_order`.
        let menu = match &results {
            ResultsModel::Hd(_) => {
                oag_ui_screens::endrace::hd::hd_screen_order(&menu, &screens.menu)
            }
            _ => menu,
        };
        let trophy = trophy_index(rewards.as_ref(), trophies.iter().map(|trophy| trophy.0))
            .and_then(|index| {
                let (_, preview, placement) = trophies.into_iter().nth(index)?;
                Some((preview, placement))
            });
        Self {
            screens,
            skin,
            frame,
            strings,
            renderer,
            results,
            rewards,
            split_rewards,
            menu,
            flow,
            trophy,
            voice: endrace_voice::Speaker::new(voice),
            field: None,
            standings: None,
            event: None,
            confirm_held: false,
        }
    }

    /// Takes off the results page what only its own race has: the button prompts, and HD's
    /// loyalty box, which watching earns nothing into (its two headers and the edges between).
    pub(crate) fn read_only(&mut self) {
        let loyalty = ["ER_LOY", "IG_HUD_TOTAL"].map(|id| self.strings.get_or_id(id).to_owned());
        for layout in
            std::iter::once(&mut self.screens.results).chain(&mut self.screens.results_split)
        {
            let screen = &mut layout.screen;
            let heads = |text: &oag_ui::screen::Text| {
                text.name.as_deref().unwrap_or_default().is_empty()
                    && text
                        .string
                        .as_ref()
                        .is_some_and(|text| loyalty.contains(text))
            };
            let mut area: Option<[f32; 4]> = None;
            for text in screen.texts.iter().filter(|text| heads(text)) {
                let right = screen
                    .blocks
                    .iter()
                    .find(|block| (block.x - text.x).abs() < 0.5 && (block.y - text.y).abs() < 0.5)
                    .map_or(text.x, |block| block.x + block.width);
                let [x0, y0, x1, y1] = area.unwrap_or([text.x, text.y, right, text.y]);
                area = Some([
                    x0.min(text.x),
                    y0.min(text.y),
                    x1.max(right),
                    y1.max(text.y),
                ]);
            }
            if let Some([x0, y0, x1, y1]) = area {
                screen.fills.retain(|fill| {
                    !(fill.x >= x0 - 2.0 && fill.x <= x1 + 2.0 && fill.y >= y0 && fill.y <= y1)
                });
            }
            screen.texts.retain(|text| {
                !heads(text)
                    && !text.name.as_deref().is_some_and(|name| {
                        name.starts_with("ControlText") || name == "ContinueButton"
                    })
            });
        }
    }

    /// Arms [`Self::refresh_field`] for a race whose field table was built from `revision` of the
    /// board with `roster` as its team column.
    pub(crate) fn follow_board(&mut self, roster: Vec<String>, revision: u32) {
        self.field = Some(FieldFeed { roster, revision });
    }

    /// Rebuilds the field table from `board` when it is a newer one than the table shows:
    /// a craft that was `RACING` gets its time and place. Only the rows are replaced - the
    /// headline, loyalty, voice, menu and flow were fixed at the finish and a screen the person
    /// is on keeps its place. A no-op for every table that does not list the field.
    pub(crate) fn refresh_field(&mut self, board: &oag_raceplay::scoreboard::Board, revision: u32) {
        let Some(feed) = &mut self.field else {
            return;
        };
        if feed.revision == revision {
            return;
        }
        feed.revision = revision;
        match &mut self.results {
            ResultsModel::Hd(results) => {
                let mut rows = crate::results_tables::field_rows(Some(board), &feed.roster);
                crate::results_tables::keep_zones(&mut rows, &results.rows);
                results.rows = rows;
            }
            ResultsModel::PulsePeople(results) => {
                if let Some(people) = crate::results_tables::people_rows(Some(board), &feed.roster)
                {
                    *results = people;
                }
            }
            _ => {}
        }
    }

    /// The voice cue that starts this tick, if the screen on top calls for one.
    pub(crate) fn voice_tick(&mut self) -> Option<oag_gameplay::cue::Cue> {
        self.voice.tick(self.flow.which(), &self.results)
    }

    /// One tick of the flow: the clock `Race End Photo`'s clean view and the
    /// legend's fade run off. Nothing on any other screen.
    pub(crate) fn tick_flow(&mut self) {
        self.flow.tick();
        if self.flow.which() == Which::Rewards
            && let Some(loyalty) = self.rewards.as_mut().and_then(|r| r.loyalty.as_mut())
        {
            loyalty.reveal.tick();
        }
        if let Some(event) = &mut self.event
            && self.flow.which() == Which::Results
        {
            event.tick();
        }
    }

    /// Where the loyalty row's reveal stands, while `EndRace Rewards` is up.
    pub(crate) fn loyalty_reveal(&self) -> Option<String> {
        use oag_ui_screens::endrace::reveal::Stage;
        let loyalty = self.rewards.as_ref()?.loyalty.as_ref()?;
        (self.flow.which() == Which::Rewards).then(|| match loyalty.reveal.stage() {
            Stage::Waiting => "waiting".to_string(),
            Stage::Reason { id, .. } => id.to_string(),
            Stage::Done => "done".to_string(),
        })
    }

    /// The results' `Line1`, where the table has one headline.
    pub(crate) fn headline(&self) -> Option<oag_ui_screens::endrace::Headline> {
        match &self.results {
            ResultsModel::Pulse(results) => Some(results.headline),
            ResultsModel::Hd(results) => Some(results.headline),
            _ => None,
        }
    }

    /// Whether `Race End Photo` is on top, in its clean second or after: the
    /// race is running behind it and `SELECT` means photo mode, which this
    /// build does not have, so nothing in the session may act on it.
    #[must_use]
    pub(crate) fn is_photo(&self) -> bool {
        self.flow.which() == Which::Photo
    }

    /// Whether `EndRace Menu` is the screen up.
    #[must_use]
    pub(crate) fn on_menu(&self) -> bool {
        self.flow.which() == Which::Menu
    }

    /// Whether a confirm press may leave the screen on top - see
    /// [`Flow::takes_confirm`].
    #[must_use]
    pub(crate) fn takes_confirm(&self) -> bool {
        self.flow.takes_confirm()
    }

    /// Advances to the next screen on a `Confirmed` event - see
    /// [`Flow::advance`]. `Menu` does not advance here - a row's own action
    /// is `crate::app::session::endrace`'s job.
    pub(crate) fn advance(&mut self) {
        let campaign = self
            .rewards
            .as_ref()
            .is_some_and(|rewards| rewards.campaign);
        self.flow
            .advance(campaign || !self.split_rewards.is_empty());
    }

    /// `VIEW RESULTS AGAIN` - back to `Results`, the identical
    /// `<Entry item="Endrace Options" equals="ER_VIEW_AGAIN" goto="EndRace Results">`
    /// redirect the disc authors.
    pub(crate) fn view_results_again(&mut self) {
        self.flow.view_results_again();
        if let Some(event) = &mut self.event {
            event.settle();
        }
    }

    #[must_use]
    pub(crate) fn menu(&self) -> &EndRaceMenu {
        &self.menu
    }

    #[must_use]
    pub(crate) fn menu_mut(&mut self) -> &mut EndRaceMenu {
        &mut self.menu
    }

    /// `EndRace Menu`'s own row targets for a pointer tick, title-dispatched
    /// the same way [`Self::draw`] is: Pulse's `<Menu>` list stride
    /// (`oag_ui_screens::endrace::pointer::menu_targets`), or Wipeout HD/Fury's own
    /// per-`<Block>` positions (`oag_ui_screens::endrace::hd::hd_menu_targets`).
    /// Kept here rather than at the call site so a caller never has to know
    /// which title it is driving - the same seam [`Self::draw`] already
    /// draws for it.
    #[must_use]
    pub(crate) fn menu_targets(&self) -> Vec<oag_ui_screens::endrace::pointer::Target> {
        match &self.results {
            ResultsModel::Pulse(_)
            | ResultsModel::PulseTournament(_)
            | ResultsModel::PulseElimination(_)
            | ResultsModel::PulseZone(_)
            | ResultsModel::PulsePeople(_)
            | ResultsModel::PulseSplit(_) => {
                oag_ui_screens::endrace::pointer::menu_targets(&self.menu, &self.screens.menu)
            }
            ResultsModel::Hd(_) => {
                oag_ui_screens::endrace::hd::hd_menu_targets(&self.menu, &self.screens.menu)
            }
        }
    }

    /// One tick of the Tournament leg/standings toggle -
    /// [`TournamentResults::tick`], a no-op unless [`Which::Results`] is
    /// current and [`ResultsModel::PulseTournament`] is the model, driven
    /// once a tick from `Session::tick_endrace` the same way
    /// `EndRaceResults_Update`'s own per-frame toggle runs only while that
    /// screen is on top.
    pub(crate) fn tick_tournament_table(&mut self) {
        if self.flow.which() != Which::Results {
            return;
        }
        if let ResultsModel::PulseTournament(results) = &mut self.results {
            results.tick(1.0 / 60.0);
        }
        if let Some(standings) = &mut self.standings {
            standings.tick(1.0 / 60.0);
        }
    }

    /// The grid these screens are authored in - what
    /// `crate::app::session::pointer::in_grid` resolves a window-pixel
    /// pointer against before `Session::tick_endrace` reads it.
    #[must_use]
    pub(crate) fn space(&self) -> oag_display::space::Space {
        self.skin.space()
    }

    #[must_use]
    pub(crate) fn is_menu(&self) -> bool {
        self.flow.which() == Which::Menu
    }

    /// Draws whichever screen is current, over the race's own already-drawn
    /// frame.
    pub(crate) fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        viewport: (f32, f32, f32, f32),
        target_size: (u32, u32),
    ) {
        // The chrome reaches the edges of a window taller than the grid (`oag_ui::bands`).
        self.skin.set_reach(oag_ui::bands::Reach::new(
            self.skin.space(),
            viewport,
            &self.frame,
        ));
        if self.flow.which() == Which::Photo {
            // Nothing but the legend, over the race; nothing at all for the
            // first second. No panel, no backdrop: the screen authors none.
            if let Some(layout) = &self.screens.photo {
                let mut list = oag_ui_screens::endrace::photo::photo_draw_list(
                    layout,
                    self.flow.photo_ticks(),
                );
                // The whole legend is the screen's footer.
                self.skin.reach().down(&mut list);
                if !list.is_empty() {
                    self.renderer
                        .overlay(device, queue, encoder, view, &list, viewport);
                }
            }
            return;
        }
        let sprites = &self.screens.sprites;
        let layers = match (self.flow.which(), &self.results) {
            (Which::Results, ResultsModel::Pulse(results)) => {
                oag_ui_screens::endrace::results_draw_list(
                    results,
                    &self.screens.results,
                    &self.skin,
                    &self.frame,
                    &self.strings,
                    None,
                    true,
                    &|src| sprites.get(src),
                )
            }
            (Which::Results, ResultsModel::PulseTournament(results)) => {
                oag_ui_screens::endrace::tournament_results_draw_list(
                    results,
                    &self.screens.results,
                    &self.skin,
                    &self.frame,
                    &self.strings,
                    None,
                    true,
                    &|src| sprites.get(src),
                )
            }
            (Which::Results, ResultsModel::PulseElimination(results)) => {
                oag_ui_screens::endrace::elimination_results_draw_list(
                    results,
                    &self.screens.results,
                    &self.skin,
                    &self.frame,
                    &self.strings,
                    None,
                    true,
                    &|src| sprites.get(src),
                )
            }
            (Which::Results, ResultsModel::PulseZone(results)) => {
                oag_ui_screens::endrace::zone_results_draw_list(
                    results,
                    &self.screens.results,
                    &self.skin,
                    &self.frame,
                    &self.strings,
                    None,
                    true,
                    &|src| sprites.get(src),
                )
            }
            (Which::Results, ResultsModel::PulsePeople(results)) => {
                oag_ui_screens::endrace::people_results_draw_list(
                    results,
                    &self.screens.results,
                    &self.skin,
                    &self.frame,
                    &self.strings,
                    None,
                    true,
                    &|src| sprites.get(src),
                )
            }
            (Which::Results, ResultsModel::PulseSplit(people)) => {
                let Some(layout) = &self.screens.results_split else {
                    return;
                };
                oag_ui_screens::endrace::split_results_draw_list(
                    people,
                    layout,
                    &self.skin,
                    &self.frame,
                    &self.strings,
                    None,
                    true,
                    &|src| sprites.get(src),
                )
            }
            (Which::Results, ResultsModel::Hd(results))
                if self.event.is_some() && self.screens.event_total.is_some() =>
            {
                let (Some(event), Some(total)) = (&self.event, &self.screens.event_total) else {
                    return;
                };
                oag_ui_screens::endrace::hd::hd_event_results_draw_list(
                    results,
                    event.page(),
                    oag_ui_screens::endrace::hd::EventLayouts {
                        race: &self.screens.results,
                        total,
                    },
                    oag_ui_screens::endrace::hd::Chrome {
                        skin: &self.skin,
                        frame: &self.frame,
                        strings: &self.strings,
                        backdrop: None,
                        race_behind: true,
                    },
                    &|src| sprites.get(src),
                )
            }
            (Which::Results, ResultsModel::Hd(results)) => {
                oag_ui_screens::endrace::hd::hd_results_draw_list(
                    tour::page(self.standings.as_ref(), results),
                    &tour::layout(&self.screens.results, self.confirm_held),
                    &self.skin,
                    &self.frame,
                    &self.strings,
                    None,
                    true,
                    &|src| sprites.get(src),
                )
            }
            // `Which::Rewards` is only ever entered from `advance` when
            // `self.rewards` is `Some` and `campaign` - see that function's
            // own doc, and `EndRaceScreens::rewards`'s for why that is
            // always true on the title this arm ever actually reaches
            // (Pulse; HD never builds a `Rewards` at all).
            (Which::Photo, _) => return,
            (Which::Rewards, _) if !self.split_rewards.is_empty() => {
                let Some(layout) = &self.screens.rewards_split else {
                    return;
                };
                oag_ui_screens::endrace::split_rewards_draw_list(
                    &self.split_rewards,
                    layout,
                    &self.skin,
                    &self.frame,
                    &self.strings,
                    None,
                    true,
                    &|src| sprites.get(src),
                )
            }
            (Which::Rewards, _) => {
                let Some(rewards) = &self.rewards else {
                    return;
                };
                let Some(layout) = &self.screens.rewards else {
                    return;
                };
                oag_ui_screens::endrace::rewards_draw_list(
                    rewards,
                    layout,
                    &self.skin,
                    &self.frame,
                    &self.strings,
                    None,
                    true,
                    &|src| sprites.get(src),
                )
            }
            (
                Which::Menu,
                ResultsModel::Pulse(_)
                | ResultsModel::PulseTournament(_)
                | ResultsModel::PulseElimination(_)
                | ResultsModel::PulseZone(_)
                | ResultsModel::PulsePeople(_)
                | ResultsModel::PulseSplit(_),
            ) => oag_ui_screens::endrace::endrace_menu_draw_list(
                &self.menu,
                &self.screens.menu,
                &self.skin,
                &self.frame,
                &self.strings,
                None,
                true,
                &|src| sprites.get(src),
            ),
            (Which::Menu, ResultsModel::Hd(_)) => oag_ui_screens::endrace::hd::hd_menu_draw_list(
                &self.menu,
                &self.screens.menu,
                &self.skin,
                &self.frame,
                &self.strings,
                None,
                true,
                &|src| sprites.get(src),
            ),
        };
        self.renderer
            .overlay(device, queue, encoder, view, &layers.flatten(), viewport);
        // The trophy after the screen's own widgets: nothing this build
        // draws on `Rewards` overlaps it (`MedalImg` hides under an earned
        // medal, `BigPos` is not drawn on Pulse). Held at its first frame -
        // every `TrophyPanel` model authors `StartPaused="yes"`, and the
        // `|= 4` `EndRaceRewards_OnEnter` sets on the chosen one reads as
        // the widget's visible bit, not an animation release.
        if self.flow.which() == Which::Rewards
            && let Some((preview, placement)) = &mut self.trophy
        {
            preview.draw_mode3d(
                device,
                queue,
                encoder,
                view,
                viewport,
                target_size,
                self.skin.space(),
                placement,
                0.0,
            );
        }
    }
}

/// The trophy a race shows, as an index into the medals the disc places: the one whose
/// medal a campaign cell awarded, `None` on a race with no cell or no medal, as
/// `EndRaceRewards_OnEnter`'s own two branches have it
/// (`docs/ghidra/functions/psp-pulse-usa/endrace-screens.md`). Over the medals alone so it
/// tests without a decoded mesh.
fn trophy_index(
    rewards: Option<&Rewards>,
    medals: impl IntoIterator<Item = oag_tables::race_campaign::Medal>,
) -> Option<usize> {
    let rewards = rewards.filter(|rewards| rewards.campaign)?;
    let medal = rewards.medal?;
    medals.into_iter().position(|candidate| candidate == medal)
}

/// `Line1`'s own headline, off this run's outcome - see
/// `docs/formats/endrace-screens.md`'s "Line1's headline text is
/// mode-driven".
#[must_use]
pub(crate) fn headline(mode: oag_race::Mode, place: Option<u8>) -> Headline {
    match mode {
        oag_race::Mode::TimeTrial => Headline::TimeTrial,
        oag_race::Mode::SpeedLap => Headline::SpeedLap,
        // A leg's own headline is its own finishing place - the final
        // standings rank is a `Rewards`/medal fact, not this screen's, per
        // `tournament.md`'s own "the medal-eligible value is the final
        // standings rank... not the last leg's own finishing position"
        // distinction: that distinction is about what earns the medal, not
        // about what this headline reports.
        // `Head2Head` groups with `Race`/`Tournament` here too -
        // `EndRaceResults_OnEnter`'s own mode-shaped switch puts mode `9` in
        // the same `{3,4,9,0x10}`-adjacent family this project's
        // `campaign_medal` already reads a finishing position for, and
        // `docs/ghidra/functions/psp-pulse-usa/endrace-screens.md`'s
        // `lapTerm`/`difficultyMult` grouping names `Race,Tournament,Head2Head`
        // outright.
        // A Zone Battle's place is its zone standing, which the original's board heads
        // (`data/reference/hd-zone-battle/19-final-standings.png`, "8TH PLACE").
        oag_race::Mode::SingleRace
        | oag_race::Mode::Tournament
        | oag_race::Mode::Head2Head
        | oag_race::Mode::ZoneBattle => match place {
            Some(place) => Headline::Position(place),
            None => Headline::NoPosition,
        },
        // Pulse's `Zone`/`Eliminator` never ask for this: each has a table of its
        // own with its own `Line1` (`ZoneResults`, `EliminationResults`).
        oag_race::Mode::Zone => Headline::Zone,
        oag_race::Mode::Eliminator => Headline::Unresolved,
        // HD's results grid writes `ER_ZDETONATOR_COM` into `Line1` for mode `0xe`
        // (`docs/ghidra/functions/ps3-hdfury-eu/endrace-results-grid.md`); the rows beneath
        // it are `FieldResults::detonator` (`crate::results_tables::detonator_results`).
        oag_race::Mode::Detonator => Headline::Detonator,
    }
}

/// `EndRace Menu`'s own option list for this run - see
/// `docs/formats/endrace-screens.md`'s numbered populate list.
/// `ER_SAVE_QUIT` (mid-Tournament save-and-quit) never appears: this engine
/// implements no `Tournament_SaveProgress`/`_LoadProgress` -
/// `RunContext::tournament`'s own doc says why. `ER_SAVE_GHOST`/`MSC_DEL_DATA`
/// never appear either - see `oag_ui_screens::endrace`'s own module doc for why.
///
/// **`tournament_next_leg`**: `true` on every leg but a Tournament cell's
/// own last one, offering `ER_NEXT_RACE` first and no `RACE AGAIN` - the
/// last leg "instead resolves to the ordinary `EndRace Menu` options",
/// per `docs/gameplay/race-modes.md#tournament`. `false` for every
/// non-Tournament race, and for a Tournament's own last leg.
#[must_use]
///
/// **`watch_replay`** adds WATCH REPLAY after VIEW RESULTS AGAIN: [`WatchReplayOffer`].
pub(crate) fn menu_options(
    campaign: bool,
    tournament_next_leg: bool,
    watch_replay: bool,
) -> Vec<MenuOption> {
    let leave = if campaign {
        MenuOption::ReturnToGrid
    } else {
        MenuOption::ReturnToMenu
    };
    let mut options = if tournament_next_leg {
        // `EndRaceMenu_PopulateOptions` adds `ER_NEXT_RACE` first and has no
        // `ER_RACE_AGAIN` mid-Tournament, so the cursor starts on the next
        // leg; a leave row first would end the tournament on a plain confirm.
        vec![MenuOption::NextRace, leave, MenuOption::ViewResultsAgain]
    } else {
        vec![leave, MenuOption::RaceAgain, MenuOption::ViewResultsAgain]
    };
    if watch_replay {
        options.push(MenuOption::WatchReplay);
    }
    options
}

/// What decides whether `EndRace Menu` offers WATCH REPLAY, this build's own row
/// (`docs/ui/replays.md`, "The end-of-race row").
#[derive(Debug, Clone, Copy)]
pub(crate) struct WatchReplayOffer {
    /// The race was recorded.
    pub(crate) recorded: bool,
    /// The run is held to the disc's own screens (`--original-menu`).
    pub(crate) original_menu: bool,
    /// A network link is up: the loader would join the room with the recording's race.
    pub(crate) networked: bool,
}

impl WatchReplayOffer {
    /// On Pulse's list and HD's blocks; 2048's tile strip draws no such row.
    #[must_use]
    pub(crate) fn on(self, dialect: Option<oag_title::EndRaceDialect>) -> bool {
        use oag_title::EndRaceDialect::{Field, Pulse};
        self.recorded
            && !self.original_menu
            && !self.networked
            && matches!(dialect, Some(Pulse | Field))
    }
}

/// Pulse's own Tournament standings, off this project's `oag_race::tournament`
/// law: [`Board`](oag_raceplay::scoreboard::Board) for this leg's own finish
/// order and leg points (`oag_race::tournament::points_for_place`, the same
/// law already folded into the running totals a moment earlier -
/// `crate::app::session::tournament::record_finished_leg` runs before
/// `Session::build_endrace` in the same frame), and
/// `oag_raceplay::tournament::Progress` for the cumulative totals and rank.
/// `slot_teams` is this leg's own grid roster, in slot order -
/// `crate::app::session::endrace::build_endrace` reads it off the race
/// (`SimRace::slot_teams`), since which team flew which slot is not carried on
/// `Board`/`Progress` themselves. `None` team entries draw the
/// name absent rather than a placeholder - see
/// [`oag_ui_screens::endrace::TournamentRow::team_name`]'s own doc.
#[must_use]
pub(crate) fn tournament_results(
    board: Option<&oag_raceplay::scoreboard::Board>,
    progress: &oag_raceplay::tournament::Progress,
    slot_teams: Option<&[String]>,
    last_leg: bool,
    own: usize,
) -> Option<TournamentResults> {
    let board = board?;
    let team_name = |slot: u8| slot_teams.and_then(|teams| teams.get(usize::from(slot)).cloned());
    let leg: Vec<TournamentRow> = board
        .rows
        .iter()
        .map(|row| TournamentRow {
            team_name: team_name(row.slot),
            points: oag_race::tournament::points_for_place(row.place, row.in_the_race()),
            player: row.player,
        })
        .collect();

    let mut slots: Vec<u8> = board.rows.iter().map(|row| row.slot).collect();
    slots.sort_by_key(|&slot| progress.rank(usize::from(slot)));
    let standings: Vec<TournamentRow> = slots
        .into_iter()
        .map(|slot| TournamentRow {
            team_name: team_name(slot),
            points: progress.points(usize::from(slot)),
            player: usize::from(slot) == own,
        })
        .collect();

    Some(TournamentResults::new(
        last_leg,
        progress.leg_number(),
        progress.leg_count(),
        leg,
        standings,
    ))
}

/// Pulse's Eliminator table: one row per craft in the field, in slot order - the
/// ranking is [`EliminationResults::new`]'s. `slot_teams` is the grid roster's team
/// ids in slot order, `None` when the launch named no team (the cells then draw
/// absent); `own` is this machine's slot.
#[must_use]
pub(crate) fn elimination_results(
    ships: &[oag_gameplay::Ship],
    slot_teams: Option<&[String]>,
    own: usize,
) -> EliminationResults {
    EliminationResults::new(
        ships
            .iter()
            .enumerate()
            .map(|(slot, ship)| oag_ui_screens::endrace::EliminationRow {
                team_name: slot_teams.and_then(|teams| teams.get(slot).cloned()),
                kills: ship.standing.kills,
                deaths: ship.standing.deaths,
                player: slot == own,
            })
            .collect(),
    )
}

/// Pulse's Zone table: the four numbers the world keeps (`zone`, `laps_cleared`,
/// `perfect_laps` and `score`) and the two the race view tallies.
#[must_use]
pub(crate) fn zone_results(
    state: &oag_race::RaceState,
    stats: oag_raceplay::RunStats,
) -> ZoneResults {
    ZoneResults {
        zones_cleared: u32::from(state.zone),
        perfect_zones: Some(stats.perfect_zones),
        laps_cleared: Some(u32::from(state.laps_cleared)),
        perfect_laps: Some(u32::from(state.perfect_laps)),
        top_speed_kmh: Some(stats.top_speed_kmh()),
        score: state.score,
    }
}

pub(crate) use crate::unlock::to_campaign_medal;

/// The lap, perfect-lap and perfect-zone terms of [`LoyaltyInputs`] for one craft's race: a
/// Zone run's own tallies (the results block `Race_ComputeLoyaltyAward` reads at `+0x1140`,
/// `+0x1144` and `+0x1138` is copied from `Zone_Update`'s `+0x1a14`, `+0x1a16` and `+0x1a12`,
/// `docs/ghidra/functions/psp-pulse-usa/endrace-screens.md`); any other mode pays `laps_flown`
/// and no perfect-lap or perfect-zone tally, which this build keeps for Zone only.
#[must_use]
pub(crate) fn loyalty_lap_terms(
    state: &oag_race::RaceState,
    laps_flown: u32,
    perfect_zones: u32,
) -> (u32, u32, u32) {
    if state.mode == oag_race::Mode::Zone {
        (
            u32::from(state.laps_cleared),
            u32::from(state.perfect_laps),
            perfect_zones,
        )
    } else {
        (laps_flown, 0, 0)
    }
}

/// The bonus reasons `EndRace Rewards` shows in turn, one per unit earned, in
/// `EndRaceRewards_Update`'s order (`0x088dd2b8`). The multiplier and suggested
/// ship reasons are not listed: [`loyalty_award`] applies neither here.
#[must_use]
pub(crate) fn loyalty_reasons(inputs: LoyaltyInputs) -> Vec<&'static str> {
    use oag_race::Mode;
    let (lap, perfect_lap) = match inputs.mode {
        Mode::SingleRace | Mode::Tournament | Mode::Head2Head => {
            ("MSC_LOY_LAP15", "MSC_LOY_PLAP25")
        }
        Mode::TimeTrial | Mode::SpeedLap => ("MSC_LOY_LAP30", "MSC_LOY_PLAP50"),
        Mode::Zone | Mode::Eliminator | Mode::Detonator | Mode::ZoneBattle => {
            ("MSC_LOY_LAP10", "MSC_LOY_PLAP20")
        }
    };
    let kill = if inputs.mode == Mode::Eliminator {
        "MSC_LOY_ELIM30"
    } else {
        "MSC_LOY_ELIM15"
    };
    [
        (lap, inputs.laps),
        (perfect_lap, inputs.perfect_laps),
        (kill, inputs.kills),
        ("MSC_LOY_ZONE10", inputs.zones),
        ("MSC_LOY_PZONE20", inputs.perfect_zones),
    ]
    .into_iter()
    .flat_map(|(id, count)| std::iter::repeat_n(id, count as usize))
    .collect()
}

/// What this race's own outcome feeds `loyalty_award` - one field per term
/// `Race_ComputeLoyaltyAward` reads. `perfect_laps` and `perfect_zones` are
/// filled for a Zone run only, from `RaceState::perfect_laps` and
/// `RunStats::perfect_zones`; outside Zone no per-lap "was this one perfect"
/// accumulator feeds them yet (`docs/formats/endrace-screens.md`), so they are
/// `0`. `suggested_ship` is always `false` - `docs/ui/campaign-screens.md`'s
/// own "Not launched from a cell: the AI difficulty curve" already records
/// that this project implements no per-cell suggested-ship mechanism at all.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LoyaltyInputs {
    pub(crate) mode: oag_race::Mode,
    pub(crate) laps: u32,
    pub(crate) perfect_laps: u32,
    pub(crate) kills: u32,
    pub(crate) zones: u32,
    pub(crate) perfect_zones: u32,
    /// `0`/`1`/`2` (easy/medium/hard) - `None` when this project has no
    /// honest mapping to offer. See [`loyalty_award`]'s own doc on why this
    /// is `None` for every race today.
    pub(crate) difficulty: Option<u8>,
    pub(crate) suggested_ship: bool,
}

/// `Race_ComputeLoyaltyAward` (`0x0880ac50`), confidence 95, confirmed on
/// two independent live `Time Trial` races -
/// `docs/ghidra/functions/psp-pulse-usa/endrace-screens.md`. The
/// `SingleRace`/Tournament/Head2Head branch (the only one with a difficulty
/// multiplier) and the `Zone`/`Eliminator` branch are decompiled under the
/// same page but not independently live-verified - `oag_ui_screens::endrace::Loyalty`
/// carries no flag for this, so `docs/ui/endrace-screens.md` states the
/// caveat in prose rather than on screen, the same way this project already
/// treats every other confidence gap that does not change what draws.
///
/// **`inputs.difficulty` is always `None` in this build**: the original's
/// own `easy`/`medium`/`hard` three-tier scale is a campaign cell's own
/// `skill`/`skillEasy`/`skillHard` (`AI_ResolveSkillScale`, not implemented -
/// see `docs/ui/campaign-screens.md`), not this project's four-tier
/// `[ai] difficulty` (`novice`/`skilled`/`elite`/`ace`) - the two scales do
/// not correspond, so mapping one onto the other would be inventing a
/// correspondence the disc does not author. `None` reads as `SingleRace`'s
/// own multiplier defaulting to `1` (no multiplier) - a real absence, not a
/// guessed "medium".
#[must_use]
pub(crate) fn loyalty_award(inputs: LoyaltyInputs) -> u32 {
    let (lap_rate, perfect_lap_rate) = match inputs.mode {
        // The same branch the original's own decompile puts Head2Head in
        // too - see this function's own doc comment.
        oag_race::Mode::SingleRace | oag_race::Mode::Tournament | oag_race::Mode::Head2Head => {
            (15, 25)
        }
        oag_race::Mode::TimeTrial | oag_race::Mode::SpeedLap => (30, 50),
        // Pulse has no Detonator; a title that offers it pays HD's law instead.
        // Zone Battle: HD's own law, through `hd_loyalty`; this Pulse table is not read for it.
        oag_race::Mode::Zone
        | oag_race::Mode::Eliminator
        | oag_race::Mode::Detonator
        | oag_race::Mode::ZoneBattle => (10, 20),
    };
    let lap_term = inputs.laps * lap_rate + inputs.perfect_laps * perfect_lap_rate;
    let kill_rate = if inputs.mode == oag_race::Mode::Eliminator {
        30
    } else {
        15
    };
    let kill_term = inputs.kills * kill_rate;
    let zone_term = inputs.zones * 10 + inputs.perfect_zones * 20;

    let mut multiplier = 1;
    if matches!(
        inputs.mode,
        oag_race::Mode::SingleRace | oag_race::Mode::Tournament | oag_race::Mode::Head2Head
    ) {
        multiplier = match inputs.difficulty {
            Some(0) => 2,
            Some(1) => 3,
            Some(2) => 4,
            // No honest mapping - see this function's own doc.
            _ => 1,
        };
    }
    if inputs.suggested_ship {
        multiplier *= 2;
    }

    multiplier * (lap_term + kill_term + zone_term)
}

/// Whether a Cross/Start press on a finished race belongs to the built-in
/// results table (`crate::scoreboard`), whose only answer is to leave the
/// race - `Session::escape`, straight to `Main Menu`.
///
/// **`false` once the EndRace flow is built**, because that flow owns the
/// same two buttons (`Session::tick_endrace`: a confirm advances `Results`
/// to `Rewards` to `Menu`). `Session::frame` checks this *before* its
/// finished-race arm reaches `tick_endrace`, so without this guard the table
/// swallowed the press first and one confirm at `EndRace Results` left a
/// campaign race for `Main Menu`, skipping `Rewards` and `RETURN TO GRID`
/// entirely - on every race with a built flow, campaign or not. The pointer
/// path already had this guard (`pointer::press_for_click` is skipped when
/// `endrace` is `Some`); only the pad path lacked it.
///
/// Not gated on `RaceStage::endrace_unavailable`: `Session::build_endrace`
/// returns before setting it on a run with no shell or no race options (a
/// `--race` run), and such a run still needs the table's own way out.
pub(crate) fn results_table_takes_confirm(finished: bool, endrace_built: bool) -> bool {
    finished && !endrace_built
}

/// Whether this frame belongs to the end screens. A network race can be unfinished again under
/// them, when a person whose link dropped takes their seat back: the screens stay this
/// machine's (`docs/networking/online-lobby.md`, part 24).
pub(crate) fn on_end_screens(finished: bool, networked: bool, endrace_built: bool) -> bool {
    finished || (networked && endrace_built)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_bonus_reasons_are_one_per_unit_at_the_modes_own_rate() {
        let inputs = LoyaltyInputs {
            mode: oag_race::Mode::Eliminator,
            laps: 2,
            perfect_laps: 1,
            kills: 1,
            zones: 0,
            perfect_zones: 0,
            difficulty: None,
            suggested_ship: false,
        };
        assert_eq!(
            loyalty_reasons(inputs),
            [
                "MSC_LOY_LAP10",
                "MSC_LOY_LAP10",
                "MSC_LOY_PLAP20",
                "MSC_LOY_ELIM30"
            ]
        );
        let trial = LoyaltyInputs {
            mode: oag_race::Mode::TimeTrial,
            laps: 1,
            perfect_laps: 0,
            kills: 0,
            ..inputs
        };
        assert_eq!(loyalty_reasons(trial), ["MSC_LOY_LAP30"]);
    }

    #[test]
    fn a_network_races_end_screens_outlast_a_person_coming_back() {
        assert!(super::on_end_screens(false, true, true));
        assert!(!super::on_end_screens(false, true, false));
        assert!(
            !super::on_end_screens(false, false, true),
            "a rewound replay is live"
        );
        assert!(super::on_end_screens(true, false, false));
    }

    use super::{LoyaltyInputs, headline, loyalty_award, loyalty_reasons, trophy_index};
    use oag_tables::race_campaign::Medal;
    use oag_ui_screens::endrace::Headline;

    /// Detonator and Zone close on headlines of their own; an Eliminator's table heads itself.
    #[test]
    fn detonator_and_zone_have_their_own_headlines() {
        assert_eq!(
            headline(oag_race::Mode::Detonator, None),
            Headline::Detonator
        );
        assert_eq!(headline(oag_race::Mode::Zone, None), Headline::Zone);
        assert_eq!(
            headline(oag_race::Mode::Eliminator, None),
            Headline::Unresolved
        );
        assert_eq!(
            headline(oag_race::Mode::ZoneBattle, Some(8)),
            Headline::Position(8)
        );
    }

    /// A campaign medal picks its own trophy; no cell, or no medal, picks
    /// none - `EndRaceRewards_OnEnter`'s two branches.
    #[test]
    fn a_campaign_medal_picks_its_own_trophy_and_nothing_else_picks_one() {
        let rewards = |medal, campaign| oag_ui_screens::endrace::Rewards {
            tier: None,
            medal,
            campaign,
            loyalty: None,
        };
        let loaded = [Medal::Gold, Medal::Silver, Medal::Bronze];
        let pick = |r: &oag_ui_screens::endrace::Rewards| trophy_index(Some(r), loaded);
        assert_eq!(pick(&rewards(Some(Medal::Bronze), true)), Some(2));
        assert_eq!(pick(&rewards(Some(Medal::Gold), true)), Some(0));
        assert_eq!(pick(&rewards(Some(Medal::Gold), false)), None);
        assert_eq!(pick(&rewards(None, true)), None);
        assert_eq!(trophy_index(None, loaded), None);
        let missing = [Medal::Gold];
        let silver = rewards(Some(Medal::Silver), true);
        assert_eq!(trophy_index(Some(&silver), missing), None);
    }

    /// The two live races
    /// (`docs/ghidra/functions/psp-pulse-usa/endrace-screens.md`'s
    /// "Runtime-confirmed 2026-09-14"): a 3-lap Time Trial, zero of
    /// everything else, is `90` both times, independent of pace.
    #[test]
    fn a_three_lap_time_trial_with_nothing_else_reproduces_ninety() {
        let award = loyalty_award(LoyaltyInputs {
            mode: oag_race::Mode::TimeTrial,
            laps: 3,
            perfect_laps: 0,
            kills: 0,
            zones: 0,
            perfect_zones: 0,
            difficulty: None,
            suggested_ship: false,
        });
        assert_eq!(award, 90);
    }

    /// `SingleRace`'s own difficulty multiplier - decompiled, not
    /// independently live-verified (see the module's own doc on
    /// `loyalty_award`) - doubles/triples/quadruples the lap term, and a
    /// suggested-ship race doubles whatever that already is.
    #[test]
    fn single_race_carries_a_difficulty_multiplier_the_other_modes_do_not() {
        let base = |difficulty| {
            loyalty_award(LoyaltyInputs {
                mode: oag_race::Mode::SingleRace,
                laps: 3,
                perfect_laps: 0,
                kills: 0,
                zones: 0,
                perfect_zones: 0,
                difficulty,
                suggested_ship: false,
            })
        };
        // 3 laps * 15 = 45, times the multiplier.
        assert_eq!(base(None), 45, "no honest mapping - defaults to x1");
        assert_eq!(base(Some(0)), 90, "easy - x2");
        assert_eq!(base(Some(1)), 135, "medium - x3");
        assert_eq!(base(Some(2)), 180, "hard - x4");

        let suggested = loyalty_award(LoyaltyInputs {
            mode: oag_race::Mode::SingleRace,
            laps: 3,
            perfect_laps: 0,
            kills: 0,
            zones: 0,
            perfect_zones: 0,
            difficulty: Some(0),
            suggested_ship: true,
        });
        assert_eq!(
            suggested, 180,
            "easy x2, doubled again for a suggested ship"
        );
    }

    /// `Zone`/`Eliminator` take the fixed `10`/`20` lap rate and their own
    /// kill/zone terms, and carry no difficulty multiplier at all.
    #[test]
    fn zone_and_eliminator_use_the_low_rate_and_their_own_terms() {
        let zone = loyalty_award(LoyaltyInputs {
            mode: oag_race::Mode::Zone,
            laps: 0,
            perfect_laps: 0,
            kills: 0,
            zones: 5,
            perfect_zones: 1,
            difficulty: Some(2), // ignored outside SingleRace
            suggested_ship: false,
        });
        assert_eq!(zone, 5 * 10 + 20);

        let eliminator = loyalty_award(LoyaltyInputs {
            mode: oag_race::Mode::Eliminator,
            laps: 2,
            perfect_laps: 0,
            kills: 3,
            zones: 0,
            perfect_zones: 0,
            difficulty: None,
            suggested_ship: false,
        });
        assert_eq!(eliminator, 2 * 10 + 3 * 30);
    }

    /// **The regression this pins**: a confirm on a finished race with a
    /// built EndRace flow must reach `Session::tick_endrace`, not the
    /// built-in table's escape to `Main Menu`. See
    /// `results_table_takes_confirm`'s own doc.
    #[test]
    fn a_built_endrace_flow_keeps_the_confirm_from_the_results_table() {
        use super::results_table_takes_confirm;
        assert!(!results_table_takes_confirm(true, true));
        // No flow (a `--race` run, or a title whose screens do not read):
        // the table still answers, or the run has no way off it.
        assert!(results_table_takes_confirm(true, false));
        // A race still running is never the table's.
        assert!(!results_table_takes_confirm(false, false));
    }
}

#[cfg(test)]
mod modes_tests;
