//! Wipeout Pure's `Race End *` screens held open over a finished race: the runtime behind
//! [`super::endrace_touch::EndRace::Pure`].
//!
//! The model, the flow and the drawing are `oag_ui_screens::endrace::pure`; what a finished
//! race says is `crate::endrace::pure::model`; the flow that builds and drives this is
//! `crate::app::session::endrace::pure`. Like the other dialects it draws inside `Stage::Race`
//! over the race's own last frame.

use anyhow::Result;

use crate::endrace::pure::PureScreens;
use crate::render::Renderer;
use oag_ui_screens::endrace::pure::reveal::{self, Reveal};
use oag_ui_screens::endrace::pure::{self, Choice, Flow, Model, Press};

/// Ticks after the finish before a confirm may turn a page. **Chosen, not measured**: a
/// throttle held across the line must not dismiss a page the player has not seen.
const CONFIRM_AFTER_TICKS: u32 = 60;

/// What [`PureRuntime::refresh`] rebuilds the model from beside a newer board: the finished
/// race's own facts, which a late finisher does not change.
pub(crate) struct Rebuild {
    pub(crate) title: &'static oag_title::Title,
    pub(crate) roster: Vec<String>,
    pub(crate) laps: Vec<u32>,
    pub(crate) zone: Option<oag_ui_screens::endrace::ZoneResults>,
    pub(crate) tournament: Option<oag_raceplay::tournament::Progress>,
    pub(crate) medal: Option<oag_tables::race_campaign::Medal>,
    /// `SimRace::results_revision` of the board the model shows.
    pub(crate) revision: u32,
}

/// What the `Show Unlocks` reveal needs once a race is left: the screen, the disc's campaign
/// the profile is read against, and the pictures.
pub(crate) struct RevealParts {
    pub(crate) layout: oag_ui_screens::endrace::Layout,
    pub(crate) campaign: crate::campaign::pure_list::PureCampaign,
    pub(crate) sprites: std::sync::Arc<oag_hud::sprite::Sheet>,
}

/// The reveal on show and the choice it was opened to leave by.
struct Showing {
    reveal: Reveal,
    leave: Choice,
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
    parts: Option<RevealParts>,
    showing: Option<Showing>,
    revealed: bool,
}

/// What [`PureRuntime::new`] builds from.
pub(crate) struct Build<'a> {
    pub(crate) device: &'a wgpu::Device,
    pub(crate) queue: &'a wgpu::Queue,
    pub(crate) format: wgpu::TextureFormat,
    pub(crate) anisotropy: oag_mesh::mesh_render::Anisotropy,
    pub(crate) screens: PureScreens,
    pub(crate) model: Model,
    pub(crate) rebuild: Rebuild,
    pub(crate) strings: oag_ui::language::StringTable,
    pub(crate) space: oag_display::space::Space,
    pub(crate) atlas: oag_ui::font::Atlas,
    pub(crate) sprites: &'a oag_hud::sprite::Sheet,
    pub(crate) reveal: Option<RevealParts>,
}

impl PureRuntime {
    /// # Errors
    ///
    /// Propagates the renderer's own pipeline-build errors.
    pub(crate) fn new(build: Build<'_>) -> Result<Self> {
        let Build {
            device,
            queue,
            format,
            anisotropy,
            mut screens,
            model,
            rebuild,
            strings,
            space,
            atlas,
            sprites,
            reveal: parts,
        } = build;
        let mut renderer = Renderer::new(device, queue, format, None, atlas, sprites)?;
        renderer.set_space(space);
        let trophies = std::mem::take(&mut screens.trophies)
            .into_iter()
            .filter_map(|trophy| {
                match crate::preview::Preview::new(device, queue, format, anisotropy, trophy.mesh) {
                    Ok(preview) => Some((trophy.medal, preview)),
                    Err(error) => {
                        log::warn!("{error:#} - the trophy draws nothing");
                        None
                    }
                }
            })
            .collect();
        Ok(Self {
            rebuild,
            flow: Flow::new(&model.plan),
            screens,
            model,
            strings,
            renderer,
            space,
            trophies,
            since_finish: 0,
            parts,
            showing: None,
            revealed: false,
        })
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
        let facts = crate::endrace::pure::Facts {
            board: Some(board),
            roster: &self.rebuild.roster,
            laps: &self.rebuild.laps,
            zone: self.rebuild.zone.clone(),
            tournament: self.rebuild.tournament.as_ref(),
            medal: self.rebuild.medal,
        };
        let fresh = crate::endrace::pure::model(&facts, self.rebuild.title, &self.strings);
        self.model.field = fresh.field;
        self.model.race_standing = fresh.race_standing;
    }

    /// One tick: the clock a confirm is held back by.
    pub(crate) fn tick(&mut self) {
        self.since_finish = self.since_finish.saturating_add(1);
    }

    fn takes_confirm(&self) -> bool {
        self.since_finish >= CONFIRM_AFTER_TICKS
    }

    /// What the reveal reads, for the caller that words the entries.
    pub(crate) fn reveal_parts(&self) -> Option<&RevealParts> {
        self.parts.as_ref()
    }

    /// Whether the reveal was already shown (or declined) for this race.
    pub(crate) fn revealed(&self) -> bool {
        self.revealed
    }

    /// Shows `pages` in place of the pages, to answer with `leave` once the last is left.
    /// `false` when there is nothing to show or the disc authors no screen for it.
    pub(crate) fn open_reveal(&mut self, pages: Vec<String>, leave: Choice) -> bool {
        self.revealed = true;
        let Some(reveal) = self.parts.as_ref().and(Reveal::new(pages)) else {
            return false;
        };
        self.showing = Some(Showing { reveal, leave });
        true
    }

    /// Applies one press; only a confirm on the menu answers with a [`Choice`]. While the
    /// reveal is up a confirm turns its page and answers with the choice it was opened for
    /// once the last is left.
    pub(crate) fn press(&mut self, press: Press) -> Option<Choice> {
        if let Some(showing) = self.showing.as_mut() {
            return match press {
                Press::Confirm if showing.reveal.confirm() => {
                    let leave = showing.leave;
                    self.showing = None;
                    Some(leave)
                }
                _ => None,
            };
        }
        if press == Press::Confirm && !self.takes_confirm() {
            return None;
        }
        self.flow.press(press)
    }

    /// A tick of pointer input: a hover or a click on a menu row, a click on a page with none.
    pub(crate) fn pointer(&mut self, pointer: &oag_ui::pointer::Pointer) -> Option<Choice> {
        if let Some(showing) = self.showing.as_mut() {
            if !showing.reveal.click(pointer) {
                return None;
            }
            let leave = showing.leave;
            self.showing = None;
            return Some(leave);
        }
        if pointer.clicked && !self.takes_confirm() {
            return None;
        }
        let layout = self.screens.layout(self.flow.page());
        let targets = pure::targets(&self.flow, layout);
        pure::pointer(&mut self.flow, pointer, &targets)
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
        if let (Some(showing), Some(parts)) = (self.showing.as_ref(), self.parts.as_ref()) {
            let list = reveal::draw_list(&showing.reveal, &parts.layout, &|src| {
                parts.sprites.get(src)
            });
            self.renderer
                .overlay(device, queue, encoder, view, &list, viewport);
            return;
        }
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
        if !pure::shows_trophy(page) {
            return;
        }
        let Some(medal) = self.model.medal else {
            return;
        };
        let Some((_, preview)) = self.trophies.iter_mut().find(|(held, _)| *held == medal) else {
            return;
        };
        let name = match medal {
            oag_tables::race_campaign::Medal::Gold => "gold_trophy",
            oag_tables::race_campaign::Medal::Silver => "silver_trophy",
            _ => "bronze_trophy",
        };
        if let Some(placement) = layout
            .screen
            .models
            .iter()
            .find(|placed| placed.name.as_deref() == Some(name))
        {
            preview.draw_mode3d(
                device,
                queue,
                encoder,
                view,
                viewport,
                target_size,
                self.space,
                &placement.model,
                0.0,
            );
        }
    }
}
