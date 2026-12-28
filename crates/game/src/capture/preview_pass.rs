//! The 3-D pass a selection screen's capture owes its frame once the draw
//! list is rendered: [`PreviewRequest`] says what to draw and [`draw_preview`]
//! draws it. Split out of [`super::menu_page`] under the 1,000-line rule in
//! `scripts/check-file-size.py`.

use anyhow::Result;
use oag_display::space::Space;
use oag_mesh_render::mesh_render::Anisotropy;

use crate::render::Renderer;

/// What `--menu-page track-select`/`ship-select` still owes the frame once
/// its draw list is rendered: the preview mesh, which is a 3D pass rather
/// than a draw - see [`crate::preview`].
pub(super) struct PreviewRequest {
    /// The mesh's archive entry name.
    pub entry: String,
    /// The team's default hull, drawn when a variant's own `entry` is not on
    /// the disc - see [`crate::preview::variant::model_or_default`].
    pub fallback: Option<String>,
    /// The skin `.dat` to paint it in, when the settings name one the team
    /// declares.
    pub skin: Option<String>,
    /// The livery folders the selected model paints the hull from
    /// ([`crate::preview::variant::livery_folders`]), or a Zone race's
    /// ([`crate::preview::variant::own_craft_folders`]).
    pub livery: Option<crate::preview::variant::Folders>,
    /// The race hull a front-end hull's flaps are seated from - see
    /// [`oag_raceplay::ship_select::hull::race_hull_entry`].
    pub race_hull: Option<oag_raceplay::ship_select::hull::RaceHull>,
    /// Where it goes, in the screen's grid - [`oag_ui_screens::picker::Layout::preview`].
    pub rect: [f32; 4],
    pub kind: oag_ui_screens::picker::Kind,
    /// The selected circuit's own `<Mode3D><Model>` pose, when its
    /// `screen.xml` authors one - see
    /// [`oag_raceplay::ship_select::show::mode3d_view_projection`]. `None` falls back to
    /// [`oag_game::preview::orbit_for`], same as the live screen.
    pub mode3d: Option<oag_ui::screen::Model>,
    /// The craft is the race hull of a title with no `ship_FE.vex`, drawn at
    /// the fixed [`crate::preview::hull_orbit`] - see
    /// [`oag_title::FrontEnd::ship_preview_hull`].
    pub hull_only: bool,
    /// HD's `ShipModel` widget: frames the race hull on its own authored pose,
    /// see [`crate::preview::ship_model`]. Takes the place of the fixed orbit.
    pub ship_model: Option<oag_ui_screens::picker::hd::ShipModel>,
    /// The title's own fit of the craft's depth and where it has the selected
    /// model, which frame the hull in place of `ship_model`'s authored pose - see
    /// [`crate::preview::ship_model::framed`].
    pub ship_fit: Option<(oag_title::ShipFit, crate::preview::ship_model::Framing)>,
    /// HD's `TrackModel` widget: places the circuit model on its own camera,
    /// see [`crate::preview::track_model`]. Takes the place of `mode3d` and
    /// the orbit.
    pub track_model: Option<oag_ui_screens::picker::hd::track::TrackModel>,
    /// How the screen's update poses the circuit model: the selected circuit's own pose and
    /// the turntable's angle `seconds` in, see [`crate::preview::track_model::Posing`].
    pub track_posing: crate::preview::track_model::Posing,
    /// How far into the screen the capture is, for the circuit model's
    /// turntable: `--menu-picker-seconds`, or `0.0` settled.
    pub seconds: f32,
    /// Seconds since the screen opened and since a selection step, for the
    /// race hull's swap - see [`crate::preview::hull_swap`].
    pub hull_clock: (f32, f32),
    /// Whether the served front end is the Fury style, which picks the light its models are
    /// drawn in - see [`crate::preview::model_light`].
    pub fury: bool,
    /// The adapted luma the craft's exposure is taken at, instead of the
    /// title's read - a capture's `--fury-adapted-luma`.
    pub adapted_luma: Option<f32>,
}

/// The source a capture's race options name, opened with its packs, for the
/// selection screens' own reads.
pub(super) fn open_for_previews(race: &oag_raceplay::Options) -> Result<oag_assets::Archives> {
    crate::preview::open_archives(&race.source, &race.dlc)
}

/// The selection screen's preview mesh, over the finished draw list - the
/// same pass `MenuStage::render` runs live, at the screen's first tick.
///
/// A mesh that will not read or build is logged and draws nothing, per the
/// rule for an asset that will not play; the rest of the capture stands.
#[allow(
    clippy::too_many_arguments,
    reason = "one call site, each a separate fact of the frame"
)]
pub(super) fn draw_preview(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    encoder: &mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    viewport: (f32, f32, f32, f32),
    target_size: (u32, u32),
    space: oag_display::space::Space,
    title: &oag_title::Title,
    race: &oag_raceplay::Options,
    request: &PreviewRequest,
    anisotropy: Anisotropy,
    safe_area: f32,
) {
    let swap = crate::preview::hull_swap::phase(request.hull_clock.0, request.hull_clock.1);
    if request.hull_only && !swap.visible {
        return;
    }
    let tone = crate::preview::Tone::Page(request.adapted_luma);
    let target = (device, queue, wgpu::TextureFormat::Rgba8Unorm);
    match build(target, title, race, request, anisotropy, tone) {
        Ok(mut preview) => draw_built(
            &mut preview,
            (device, queue, encoder, view),
            (viewport, target_size, space, safe_area),
            request,
        ),
        Err(error) => log::warn!("{}: {error:#} - the preview draws nothing", request.entry),
    }
}

/// Ship Select's craft where the page's backdrop is the Fury style's: built once, and drawn
/// into the scene the backdrop's bloom chain reads on every frame the still settles over and on
/// its own, as the original draws it before its ladder
/// (`docs/ghidra/functions/ps3-hdfury-eu/front-end-model-lighting.md`, "The craft is in the
/// scene the ladder reads"). The chain's adapted exposure is then the craft's.
pub(super) struct SceneCraft {
    preview: crate::preview::Preview,
    request: PreviewRequest,
    space: Space,
    safe_area: f32,
}

impl SceneCraft {
    /// Takes the craft out of `request` where it goes into the scene `list`'s Fury backdrop draws
    /// (`renderer` has that backdrop installed, with the block a model screen loads). Anywhere
    /// else `request` stays for [`draw_preview`] over the page. A craft that will not build is
    /// logged and taken, so the page draws nothing in its place.
    pub(super) fn take(
        request: &mut Option<PreviewRequest>,
        (renderer, list, space): (&Renderer, &[oag_ui::frontend::Draw], Space),
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        title: &oag_title::Title,
        options: &super::Options,
    ) -> Option<Self> {
        let craft = request.as_ref().is_some_and(|request| {
            request.hull_only && request.ship_model.is_some() && request.fury
        });
        let race = options.race.as_ref()?;
        if !craft || renderer.fury_scene_frame(list).is_none() {
            return None;
        }
        let request = request.take()?;
        let swap = crate::preview::hull_swap::phase(request.hull_clock.0, request.hull_clock.1);
        if !swap.visible {
            return None;
        }
        let target = (device, queue, crate::render::SCENE_LAYER_FORMAT);
        let tone = crate::preview::Tone::Scene;
        match build(target, title, race, &request, options.anisotropy, tone) {
            Ok(preview) => Some(Self {
                preview,
                request,
                space,
                safe_area: renderer.inset(),
            }),
            Err(error) => {
                log::warn!("{}: {error:#} - the preview draws nothing", request.entry);
                None
            }
        }
    }

    /// The captured frame's own backdrop passes, with the craft in them, ahead of the page's
    /// pass (which then finds the frame prepared), as `crate::flyer::render_list` runs a card's.
    pub(super) fn prepare(
        &mut self,
        renderer: &mut Renderer,
        gpu: (&wgpu::Device, &wgpu::Queue, &mut wgpu::CommandEncoder),
        list: &[oag_ui::frontend::Draw],
        viewport: (f32, f32, f32, f32),
    ) {
        if let Some(frame) = renderer.fury_scene_frame(list) {
            let size = (viewport.2 as u32, viewport.3 as u32);
            renderer.prepare_fury_scene(gpu, frame, size, &mut self.layer(), false);
        }
    }

    /// The craft into a [`crate::render::SceneLayer`], at the layer's own size.
    pub(super) fn layer(&mut self) -> impl FnMut(crate::render::SceneLayer<'_>) + '_ {
        move |layer| {
            let (width, height) = layer.viewport;
            draw_built(
                &mut self.preview,
                (layer.device, layer.queue, layer.encoder, layer.view),
                (
                    (0.0, 0.0, width as f32, height as f32),
                    layer.size,
                    self.space,
                    self.safe_area,
                ),
                &self.request,
            );
        }
    }
}

/// Reads and builds `request`'s mesh for `format`, lit for where it goes (`tone`).
fn build(
    (device, queue, format): (&wgpu::Device, &wgpu::Queue, wgpu::TextureFormat),
    title: &oag_title::Title,
    race: &oag_raceplay::Options,
    request: &PreviewRequest,
    anisotropy: Anisotropy,
    tone: crate::preview::Tone,
) -> Result<crate::preview::Preview> {
    let mut archives = open_for_previews(race)?;
    let light = if request.hull_only {
        let mut report = Vec::new();
        let light =
            crate::preview::model_light(&mut archives, title, request.fury, tone, &mut report);
        for line in report {
            log::debug!("preview {}: {line}", request.entry);
        }
        light
    } else {
        None
    };
    let mut model = if request.track_model.is_some() {
        crate::preview::psp2_scene::model(&mut archives, &request.entry)?
    } else {
        crate::preview::variant::model_or_default(
            &mut archives,
            &request.entry,
            request.fallback.as_deref(),
            request.race_hull.as_ref(),
            request
                .livery
                .as_ref()
                .map(crate::preview::variant::Folders::folder),
        )?
        .0
    };
    // The chosen paint, the same swap the live screen and a race make;
    // a skin that will not read leaves the hull's own and says so.
    if let Some(entry) = &request.skin {
        for line in crate::preview::paint(
            &mut archives,
            entry,
            &request.entry,
            &mut model,
            title.race.player_skins,
        ) {
            log::debug!("preview {}: {line}", request.entry);
        }
    }
    if request.hull_only {
        crate::preview::frame_hull(&mut model);
    }
    if request.kind == oag_ui_screens::picker::Kind::Ship && request.track_model.is_none() {
        model.per_batch_cull = title.looks.culls_batch_back_faces(archives.layout.platform);
    }
    let ramp = if request.track_model.is_some() {
        Some(crate::preview::track_model::Ramp::of(
            &mut archives,
            &request.entry,
            &mut model,
        )?)
    } else {
        None
    };
    let shine = race.hull_shine
        && request.kind == oag_ui_screens::picker::Kind::Ship
        && request.track_model.is_none()
        && title
            .looks
            .menu_hull_shine
            .applies(archives.layout.platform);
    let preview = crate::preview::Preview::new(device, queue, format, anisotropy, model)?;
    let preview = if shine {
        let steps = crate::preview::stepped_hull::steps(
            &title.looks.menu_hull_depth,
            archives.layout.platform,
        );
        preview.with_hull_shine(device, queue, format, anisotropy, steps)?
    } else {
        preview
    };
    let preview = match light {
        Some(light) => preview.lit_by(queue, light),
        None => preview,
    };
    Ok(match ramp {
        Some(ramp) => preview.with_ramp(ramp),
        None => preview,
    })
}

/// Where a preview is drawn: the viewport, the target's full size, the grid and the safe area.
type Placing = ((f32, f32, f32, f32), (u32, u32), Space, f32);

/// A page's models drawn into the Fury backdrop's scene, whichever page they are.
pub(super) type BoxedLayer<'a> = Box<dyn FnMut(crate::render::SceneLayer<'_>) + 'a>;

/// Draws a built preview into `view`, placed as `request` says.
fn draw_built(
    preview: &mut crate::preview::Preview,
    (device, queue, encoder, view): (
        &wgpu::Device,
        &wgpu::Queue,
        &mut wgpu::CommandEncoder,
        &wgpu::TextureView,
    ),
    (viewport, target_size, space, safe_area): Placing,
    request: &PreviewRequest,
) {
    if let Some(widget) = &request.track_model {
        preview.draw_track_model(
            device,
            queue,
            encoder,
            view,
            viewport,
            target_size,
            space,
            widget,
            request.track_posing,
            request.seconds,
        );
    } else if let (true, Some(widget)) = (request.hull_only, &request.ship_model) {
        let fit = request
            .ship_fit
            .as_ref()
            .map(|(fit, framing)| (fit, *framing));
        let (view_projection, model) = crate::preview::ship_model::framed(
            widget,
            fit,
            &crate::preview::ship_model::control::Craft::default(),
            space,
            safe_area,
        );
        preview.draw_matrices(
            device,
            queue,
            encoder,
            view,
            viewport,
            target_size,
            space,
            view_projection,
            model,
            0.0,
        );
    } else {
        preview.draw_auto(
            device,
            queue,
            encoder,
            view,
            viewport,
            target_size,
            space,
            request.mode3d.as_ref(),
            request.rect,
            crate::preview::capture_orbit(request.hull_only, request.kind),
            request.seconds,
        );
    }
}

/// Logs the Fury backdrop chain's adapted luma after the captured frame, where one is installed
/// and the debug level is on (the readback waits on the device).
pub(super) fn report_adapted(renderer: &Renderer, device: &wgpu::Device, queue: &wgpu::Queue) {
    if log::log_enabled!(log::Level::Debug)
        && let Some(luma) = renderer.fury_adapted_luma(device, queue)
    {
        log::debug!("menu backdrop: adapted luma {luma:.5} on the captured frame");
    }
}
