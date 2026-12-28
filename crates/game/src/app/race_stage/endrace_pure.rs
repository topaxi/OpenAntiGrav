//! Wipeout Pure's `Race End *` screens held open over a finished race: the runtime behind
//! [`super::endrace_touch::EndRace::Pure`].
//!
//! The model, the flow and the drawing are `oag_ui_screens::endrace::pure`; what a finished
//! race says is `oag_raceplay::pure_pages::model`; the flow that builds and drives this is
//! `crate::app::session::endrace::pure`. Like the other dialects it draws inside `Stage::Race`
//! over the race's own last frame.

use anyhow::Result;

use crate::render::Renderer;
use oag_ui_screens::endrace::pure::{self, CONFIRM_AFTER_TICKS, Choice, Flow, Model, Press};
use oag_ui_screens::shell::endrace::pure::PureScreens;

/// What [`PureRuntime::refresh`] rebuilds the model from beside a newer board: the finished
/// race's own facts, which a late finisher does not change.
pub(crate) struct Rebuild {
    pub(crate) title: &'static oag_title::Title,
    pub(crate) roster: Vec<String>,
    pub(crate) teams: Vec<oag_raceplay::catalogue::Team>,
    pub(crate) laps: Vec<u32>,
    pub(crate) zone: Option<oag_ui_screens::endrace::ZoneResults>,
    pub(crate) tournament: Option<oag_raceplay::tournament::Progress>,
    pub(crate) medal: Option<oag_tables::race_campaign::Medal>,
    /// `SimRace::results_revision` of the board the model shows.
    pub(crate) revision: u32,
}

/// The screens, drawn over the race.
pub(crate) struct PureRuntime {
    rebuild: Rebuild,
    screens: PureScreens,
    model: Model,
    flow: Flow,
    strings: oag_ui::language::StringTable,
    renderer: Renderer,
    space: oag_display::space::Space,
    trophies: Vec<(oag_tables::race_campaign::Medal, crate::preview::Preview)>,
    since_finish: u32,
    /// Ticks the page on screen has been up, which the cup's arrival counts from.
    on_page: u32,
}

/// The part of the pages that does not depend on how the race went: the screens, the renderer
/// and the trophy previews. Built on the end-race worker while the race runs.
pub(crate) struct PurePrep {
    screens: PureScreens,
    renderer: Renderer,
    space: oag_display::space::Space,
    trophies: Vec<(oag_tables::race_campaign::Medal, crate::preview::Preview)>,
}

/// What [`PurePrep::build`] builds from.
pub(crate) struct Build<'a> {
    pub(crate) device: &'a wgpu::Device,
    pub(crate) queue: &'a wgpu::Queue,
    pub(crate) format: wgpu::TextureFormat,
    pub(crate) anisotropy: oag_mesh_render::mesh_render::Anisotropy,
    pub(crate) screens: PureScreens,
    /// The three trophies' meshes, from `Race End Results`'s `TrophyPanel`; each page places
    /// them by its own `Mode3D`.
    pub(crate) trophies: Vec<crate::endrace::Trophy>,
    pub(crate) space: oag_display::space::Space,
    pub(crate) atlas: oag_ui::font::Atlas,
    pub(crate) sprites: &'a oag_hud::sprite::Sheet,
}

impl PurePrep {
    /// # Errors
    ///
    /// Propagates the renderer's own pipeline-build errors.
    pub(crate) fn build(build: Build<'_>) -> Result<Self> {
        let Build {
            device,
            queue,
            format,
            anisotropy,
            screens,
            trophies,
            space,
            atlas,
            sprites,
        } = build;
        let mut renderer = Renderer::new(device, queue, format, None, atlas, sprites)?;
        renderer.set_space(space);
        let trophies = trophies
            .into_iter()
            .filter_map(|trophy| {
                // The cup authors the same extra pass as a craft's glass: an environment map
                // added over it, which is its bright flash face on
                // (`docs/formats/pure-campaign.md`, "The cup on the results page").
                let built =
                    crate::preview::Preview::new(device, queue, format, anisotropy, trophy.mesh)
                        .and_then(|preview| {
                            preview.with_hull_shine(device, queue, format, anisotropy, None)
                        });
                match built {
                    Ok(preview) => Some((trophy.medal, preview)),
                    Err(error) => {
                        log::warn!("{error:#} - the trophy draws nothing");
                        None
                    }
                }
            })
            .collect();
        Ok(Self {
            screens,
            renderer,
            space,
            trophies,
        })
    }
}

impl PureRuntime {
    /// The pages of one finished race over what [`PurePrep`] built.
    pub(crate) fn new(
        prep: PurePrep,
        model: Model,
        rebuild: Rebuild,
        strings: oag_ui::language::StringTable,
    ) -> Self {
        let PurePrep {
            screens,
            renderer,
            space,
            trophies,
        } = prep;
        Self {
            rebuild,
            flow: Flow::new(&model.plan),
            screens,
            model,
            strings,
            renderer,
            space,
            trophies,
            since_finish: 0,
            on_page: 0,
        }
    }

    pub(crate) fn space(&self) -> oag_display::space::Space {
        self.space
    }

    /// The page and the menu row the flow is on, for the drive socket.
    pub(crate) fn flow(&self) -> &Flow {
        &self.flow
    }

    /// Retakes the tables that list the field when `board` is a newer one than they show: a
    /// craft that crossed after the person now has its time. The page and the cursor stay.
    pub(crate) fn refresh(&mut self, board: &oag_raceplay::scoreboard::Board, revision: u32) {
        if self.rebuild.revision == revision {
            return;
        }
        self.rebuild.revision = revision;
        let facts = oag_raceplay::pure_pages::Facts {
            board: Some(board),
            roster: &self.rebuild.roster,
            teams: &self.rebuild.teams,
            laps: &self.rebuild.laps,
            zone: self.rebuild.zone.clone(),
            tournament: self.rebuild.tournament.as_ref(),
            medal: self.rebuild.medal,
        };
        let fresh = oag_raceplay::pure_pages::model(&facts, self.rebuild.title, &self.strings);
        self.model.take_field(fresh);
    }

    /// Takes the "press to continue" line off every page: a replay's page takes no press.
    pub(crate) fn read_only(&mut self) {
        for (_, layout) in &mut self.screens.pages {
            layout
                .screen
                .texts
                .retain(|text| text.name.as_deref() != Some("ProceedMessage"));
        }
    }

    /// One tick: the clock a confirm is held back by.
    pub(crate) fn tick(&mut self) {
        self.since_finish = self.since_finish.saturating_add(1);
        self.on_page = self.on_page.saturating_add(1);
    }

    fn takes_confirm(&self) -> bool {
        self.since_finish >= CONFIRM_AFTER_TICKS
    }

    /// Applies one press; only a confirm on the menu answers with a [`Choice`].
    pub(crate) fn press(&mut self, press: Press) -> Option<Choice> {
        if press == Press::Confirm && !self.takes_confirm() {
            return None;
        }
        let page = self.flow.page();
        let choice = self.flow.press(press);
        self.restart_page_clock(page);
        choice
    }

    fn restart_page_clock(&mut self, was: pure::Page) {
        if self.flow.page() != was {
            self.on_page = 0;
        }
    }

    /// A tick of pointer input: a hover or a click on a menu row, a click on a page with none.
    pub(crate) fn pointer(&mut self, pointer: &oag_ui::pointer::Pointer) -> Option<Choice> {
        if pointer.clicked && !self.takes_confirm() {
            return None;
        }
        let layout = self.screens.layout(self.flow.page());
        let targets = pure::targets(&self.flow, layout);
        let page = self.flow.page();
        let choice = pure::pointer(&mut self.flow, pointer, &targets);
        self.restart_page_clock(page);
        choice
    }

    pub(crate) fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        viewport: (f32, f32, f32, f32),
        target_size: (u32, u32),
    ) {
        let page = self.flow.page();
        let layout = self.screens.layout(page);
        let list = pure::draw_list(
            &self.model,
            &self.flow,
            &self.screens.box_area,
            layout,
            &self.strings,
        );
        self.renderer
            .overlay(device, queue, encoder, view, &list, viewport);
        let Some(medal) = self.model.medal else {
            return;
        };
        let Some(pose) = pure::trophy_pose(page, medal, self.on_page, layout) else {
            return;
        };
        let Some((_, preview)) = self.trophies.iter_mut().find(|(held, _)| *held == medal) else {
            return;
        };
        let Some((view_projection, place)) =
            oag_raceplay::ship_select::show::mode3d_view_projection_fov(
                &pose.model,
                self.space,
                pose.fov_y,
            )
        else {
            return;
        };
        preview.draw_matrices(
            device,
            queue,
            encoder,
            view,
            viewport,
            target_size,
            self.space,
            view_projection,
            place,
            pose.seconds,
        );
    }
}
