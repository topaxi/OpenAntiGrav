//! The track-description panel over the pre-race flyby: read off the disc at race load, drawn by
//! [`Overlay`] over the picture while the flyby plays and fades out behind the chase view.
//!
//! The layout is `InGameTrackDescriptionScreen` in `InGame_Definition.xml`, the two strings are
//! the circuit's name and `MSC_TRACK_<nn>` paragraph in the language's string table, and the
//! timing is [`oag_ui_screens::track_panel`]'s. What reads and what does not:
//!
//! - **Pulse off a PSP disc only**, the one executable the screen was read off.
//! - A string, the screen or a texture that will not read leaves the panel out, and the load
//!   report says which. Nothing stands in for it.
//!
//! See `docs/gameplay/race-intro.md`.

use oag_raceplay::track_panel::Assets;
use oag_ui_screens::track_panel::Progress;

/// Draws the panel: three renderers. A renderer binds one face (the name is `Menu`, the paragraph
/// `Default`), and its quad buffer is written once per frame before any pass runs, so each draw
/// call of the frame needs a renderer of its own: the top half, the bottom bar and the paragraph.
pub struct Overlay {
    assets: Assets,
    frame: crate::render::Renderer,
    bottom: crate::render::Renderer,
    body: crate::render::Renderer,
}

impl std::fmt::Debug for Overlay {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Overlay")
            .field("name", &self.assets.name())
            .finish()
    }
}

impl Overlay {
    /// Builds the two renderers.
    ///
    /// # Errors
    ///
    /// Propagates pipeline creation.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        assets: Assets,
    ) -> anyhow::Result<Self> {
        let frame = crate::render::Renderer::new(
            device,
            queue,
            format,
            None,
            assets.menu_font.clone(),
            &assets.sheet,
        )?;
        let bottom = crate::render::Renderer::new(
            device,
            queue,
            format,
            None,
            assets.menu_font.clone(),
            &assets.sheet,
        )?;
        let body = crate::render::Renderer::new(
            device,
            queue,
            format,
            None,
            assets.default_font.clone(),
            &assets.sheet,
        )?;
        Ok(Self {
            assets,
            frame,
            bottom,
            body,
        })
    }

    /// Draws the panel over what is in `view`, or nothing once it has faded out.
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        progress: Progress,
        viewport: (f32, f32, f32, f32),
    ) {
        if !progress.visible() {
            return;
        }
        let mut lists = self.assets.draw_lists(progress);
        // **Chosen, not measured** (the original ran at one aspect): on a window taller than the
        // authored shape the top bar is flush to the top edge and the bottom bar to the bottom
        // edge, each moved by the rows the window shows beyond the grid, as the front end's
        // chrome is (`oag_ui::bands`). Wider, or equal, nothing moves.
        let (_, _, w, h) = viewport;
        let extra = oag_ui::bands::extra_rows(oag_display::space::Space::PSP, viewport);
        // Wider than authored: the bars repeat outward to the window's edges instead.
        let visible_width = oag_ui_screens::track_panel::SCREEN_HEIGHT * w / h.max(1.0);
        lists.extend_width((visible_width - 480.0) * 0.5);
        let split = |keep: bool| -> Vec<oag_ui::frontend::Draw> {
            let by = if keep { extra } else { -extra };
            lists
                .frame
                .iter()
                .zip(&lists.frame_bottom)
                .filter(|(_, bottom)| **bottom == keep)
                .map(|(d, _)| {
                    let mut d = d.clone();
                    d.shift_y(by);
                    d
                })
                .collect()
        };
        // The name is the top list's last draw; both texts are clipped to the wipe.
        let top = split(false);
        let lower = split(true);
        let name = top.len().saturating_sub(1);
        let mut body = lists.body.clone();
        for draw in &mut body {
            draw.shift_y(extra);
        }
        self.frame.render_with(
            wgpu::LoadOp::Load,
            device,
            queue,
            encoder,
            view,
            &top,
            viewport,
            Some((name, 0.0, lists.right)),
        );
        self.bottom.render_with(
            wgpu::LoadOp::Load,
            device,
            queue,
            encoder,
            view,
            &lower,
            viewport,
            None,
        );
        self.body.render_with(
            wgpu::LoadOp::Load,
            device,
            queue,
            encoder,
            view,
            &body,
            viewport,
            Some((0, 0.0, lists.right)),
        );
    }
}

/// Builds an overlay for `assets` and draws it once - what a headless capture does, with no
/// stage to keep one in. A panel that will not build is skipped with a warning.
#[expect(
    clippy::too_many_arguments,
    reason = "a draw call's own device, target and pose, each a separate fact"
)]
pub fn draw_once(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    format: wgpu::TextureFormat,
    assets: Assets,
    encoder: &mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    progress: Progress,
    viewport: (f32, f32, f32, f32),
) {
    match Overlay::new(device, queue, format, assets) {
        Ok(mut panel) => panel.draw(device, queue, encoder, view, progress, viewport),
        Err(why) => log::warn!("the track panel did not build ({why}); capturing without it"),
    }
}

/// The panel of a headless capture: the same overlay `RaceStage::draw_hud` draws, laid out
/// against `window`'s own views on a multi-window race (`None` is the single window).
pub fn draw_captured(
    (device, queue, format): (&wgpu::Device, &wgpu::Queue, wgpu::TextureFormat),
    assets: Option<Assets>,
    (race, window): (&oag_raceplay::Race, Option<usize>),
    (encoder, view, viewport): (
        &mut wgpu::CommandEncoder,
        &wgpu::TextureView,
        (f32, f32, f32, f32),
    ),
) {
    let (views, cut) = match window {
        Some(index) => (race.window_drawn(index).len(), race.window_cut(index)),
        None => (race.views_drawn(), race.cut()),
    };
    if let (Some(assets), Some(progress), true) = (assets, race.track_panel_progress(), views > 0) {
        draw_once(
            device,
            queue,
            format,
            assets,
            encoder,
            view,
            progress,
            crate::hud_views::panel_viewport(views, cut, viewport),
        );
    }
}
