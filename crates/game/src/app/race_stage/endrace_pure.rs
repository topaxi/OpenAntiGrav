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
use oag_ui_screens::endrace::pure::{self, Choice, Flow, Model, Press};

/// Ticks after the finish before a confirm may turn a page. **Chosen, not measured**: a
/// throttle held across the line must not dismiss a page the player has not seen.
const CONFIRM_AFTER_TICKS: u32 = 60;

/// The screens, drawn over the race.
pub(crate) struct PureRuntime {
    screens: PureScreens,
    model: Model,
    flow: Flow,
    strings: oag_ui::language::StringTable,
    renderer: Renderer,
    space: oag_display::space::Space,
    trophies: Vec<(oag_tables::race_campaign::Medal, crate::preview::Preview)>,
    since_finish: u32,
}

impl PureRuntime {
    /// # Errors
    ///
    /// Propagates the renderer's own pipeline-build errors.
    #[allow(
        clippy::too_many_arguments,
        reason = "one build site, each a separate fact"
    )]
    pub(crate) fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        anisotropy: oag_mesh::mesh_render::Anisotropy,
        mut screens: PureScreens,
        model: Model,
        strings: oag_ui::language::StringTable,
        space: oag_display::space::Space,
        atlas: oag_ui::font::Atlas,
        sprites: &oag_hud::sprite::Sheet,
    ) -> Result<Self> {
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
            flow: Flow::new(&model.plan),
            screens,
            model,
            strings,
            renderer,
            space,
            trophies,
            since_finish: 0,
        })
    }

    pub(crate) fn space(&self) -> oag_display::space::Space {
        self.space
    }

    /// The page and the menu row the flow is on, for the drive socket.
    pub(crate) fn flow(&self) -> &Flow {
        &self.flow
    }

    /// One tick: the clock a confirm is held back by.
    pub(crate) fn tick(&mut self) {
        self.since_finish = self.since_finish.saturating_add(1);
    }

    fn takes_confirm(&self) -> bool {
        self.since_finish >= CONFIRM_AFTER_TICKS
    }

    /// Applies one press; only a confirm on the menu answers with a [`Choice`].
    pub(crate) fn press(&mut self, press: Press) -> Option<Choice> {
        if press == Press::Confirm && !self.takes_confirm() {
            return None;
        }
        self.flow.press(press)
    }

    /// A tick of pointer input: a hover or a click on a menu row, a click on a page with none.
    pub(crate) fn pointer(&mut self, pointer: &oag_ui::pointer::Pointer) -> Option<Choice> {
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
