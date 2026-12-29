//! The race HUD drawn under the `hud` settings page, so its rows are seen as they are
//! stepped (`docs/ui/hud.md`, "HUD WIDTH and HUD HEIGHT").
//!
//! The title's own layout files and sprites, read on a worker the first time the page is up
//! and dropped with it. A front end shows sample values; a paused race shows its own.

use std::path::PathBuf;

use log::{debug, warn};
use oag_hud::Readout;
use oag_race::Mode;

use super::gpu::{Gpu, GpuContext};
use crate::hud_overlay::Overlay;
use crate::settings::Settings;

/// The page the preview belongs to.
pub(crate) const PAGE: &str = "hud";

/// How long after a row is stepped the menu gets out of the HUD's way.
const STEPPED_SECONDS: f32 = 1.5;

/// What the menu does while a row was stepped a moment ago, from `OAG_HUD_PREVIEW`. Two
/// ways of keeping the rows readable over the HUD, for comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Yield {
    /// The menu stays as it is.
    Stay,
    /// The menu's page fades out.
    Fade,
    /// The menu's page shrinks towards the middle.
    Shrink,
}

impl Yield {
    fn chosen() -> Self {
        match std::env::var("OAG_HUD_PREVIEW").as_deref() {
            Ok("fade") => Self::Fade,
            Ok("shrink") => Self::Shrink,
            _ => Self::Stay,
        }
    }
}

/// What picks the files the HUD is read from. A change loads them again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Key {
    pub title: &'static str,
    pub source: String,
    pub language: Option<String>,
    pub style: Option<String>,
    pub mode: Mode,
    pub track: Option<String>,
}

/// Everything a load needs, taken off the session.
pub(crate) struct Request {
    pub key: Key,
    pub title: &'static oag_title::Title,
    pub dlc: Vec<PathBuf>,
    pub options: oag_raceplay::Options,
}

#[derive(Default)]
pub(crate) struct HudPreview {
    /// The HUD on screen, and what it was read for. Kept while another is being read, so a
    /// stepped HUD STYLE does not blink.
    ready: Option<(Key, Box<Overlay>)>,
    loading: Option<(Key, oag_thread::Task<Option<Box<oag_hud::Assets>>>)>,
    /// A load that produced no HUD, so it is not asked for again every frame.
    failed: Option<Key>,
    readout: Readout,
    /// The row values last seen, and when one of them last moved.
    rows: Option<(crate::settings::HudRows, Option<String>)>,
    stepped: Option<web_time::Instant>,
}

impl HudPreview {
    /// Drops everything: the page is not up.
    pub(crate) fn close(&mut self) {
        *self = Self::default();
    }

    /// Whether a load is on its worker.
    pub(crate) fn is_loading(&self) -> bool {
        self.loading.is_some()
    }

    /// Whether there is a HUD to draw.
    pub(crate) fn is_ready(&self) -> bool {
        self.ready.is_some()
    }

    /// Called every frame the page is up: starts or takes a load, applies the rows to the
    /// overlay and keeps `readout` for [`Self::draw`].
    pub(crate) fn update(
        &mut self,
        gpu: &Gpu,
        settings: &Settings,
        request: Request,
        readout: Readout,
        cockpit: bool,
    ) {
        self.readout = readout;
        let rows = (
            settings.graphics.hud_rows(),
            settings.display.hud_style_choice(),
        );
        if self.rows.as_ref().is_some_and(|seen| *seen != rows) {
            self.stepped = Some(web_time::Instant::now());
        }
        self.rows = Some(rows);
        self.load(gpu, settings, request);
        if let Some((_, overlay)) = &mut self.ready {
            overlay.set_safe_area(settings.graphics.hud_safe_area);
            overlay.set_span(settings.graphics.hud_span);
            overlay.set_dynamic_hud(settings.display.dynamic_hud, cockpit);
        }
    }

    fn load(&mut self, gpu: &Gpu, settings: &Settings, request: Request) {
        if let Some((key, task)) = &mut self.loading {
            if !task.is_finished() {
                return;
            }
            let key = key.clone();
            let assets = self.loading.take().and_then(|(_, mut task)| task.join());
            self.take(gpu, settings, key, assets.and_then(Result::ok).flatten());
        }
        let key = &request.key;
        if self.ready.as_ref().is_some_and(|(have, _)| have == key)
            || self.failed.as_ref() == Some(key)
        {
            return;
        }
        let key = request.key.clone();
        debug!("HUD preview: reading {}'s HUD", key.title);
        let task = oag_thread::Task::spawn("hud-preview", move || read(request));
        self.loading = Some((key, task));
    }

    fn take(
        &mut self,
        gpu: &Gpu,
        settings: &Settings,
        key: Key,
        assets: Option<Box<oag_hud::Assets>>,
    ) {
        let started = web_time::Instant::now();
        let built = assets.and_then(|assets| {
            Overlay::new(
                gpu.device(),
                gpu.queue(),
                gpu.format(),
                &assets,
                settings.graphics.hud_scale,
            )
            .map_err(|error| warn!("HUD preview: {error:#}"))
            .ok()
            .flatten()
        });
        debug!(
            "HUD preview: overlay built in {:.1} ms",
            started.elapsed().as_secs_f64() * 1e3
        );
        match built {
            Some(overlay) => self.ready = Some((key, Box::new(overlay))),
            None => {
                warn!("HUD preview: no HUD to show");
                self.ready = None;
                self.failed = Some(key);
            }
        }
    }

    /// What the menu does this frame.
    pub(crate) fn yields(&self) -> Yield {
        let recent = self
            .stepped
            .is_some_and(|at| at.elapsed().as_secs_f32() < STEPPED_SECONDS);
        if recent && self.is_ready() {
            Yield::chosen()
        } else {
            Yield::Stay
        }
    }

    /// Draws the HUD over `view`.
    pub(crate) fn draw(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        viewport: (f32, f32, f32, f32),
    ) {
        if let Some((_, overlay)) = &mut self.ready {
            overlay.draw(
                gpu.device(),
                gpu.queue(),
                encoder,
                view,
                &self.readout,
                None,
                viewport,
            );
        }
    }
}

fn read(request: Request) -> Option<Box<oag_hud::Assets>> {
    let Request {
        key,
        title,
        dlc,
        options,
    } = request;
    let mut archives = crate::preview::open_archives(&key.source, &dlc)
        .map_err(|error| warn!("HUD preview: {error:#}"))
        .ok()?;
    let mut report = Vec::new();
    let assets = oag_raceplay::race_hud(&mut archives, title, &options, &mut report);
    for line in report {
        debug!("HUD preview: {line}");
    }
    Some(Box::new(assets))
}

/// The values a front end's preview shows.
pub(crate) fn sample() -> Readout {
    let ticks = |seconds: u64| seconds * 60;
    let mut lap_splits = [None; oag_race::MAX_RECORDED_LAPS];
    lap_splits[0] = Some(ticks(41) as u32);
    Readout {
        mode: Mode::SingleRace,
        speed_kmh: 428.0,
        shield: 100.0,
        shield_max: 100.0,
        lap: 2,
        laps: 3,
        place: 3,
        ships: 8,
        race_ticks: ticks(63),
        lap_ticks: ticks(22),
        best_lap_ticks: Some(ticks(41) as u32),
        lap_splits,
        pickup: Some(oag_tables::weapons::Weapon::Rocket),
        ..Readout::default()
    }
}

/// A menu page's rows moved out of the HUD's way.
pub(crate) trait MakeWay {
    /// `self` on a grid of `size`, yielding as `how` says.
    fn make_way(self, size: (f32, f32), how: Yield) -> Self;
}

impl MakeWay for oag_ui::menu::Layers {
    fn make_way(self, size: (f32, f32), how: Yield) -> Self {
        let centre = (size.0 * 0.5, size.1 * 0.5);
        match how {
            Yield::Stay => self,
            Yield::Fade => self.zoomed(centre, 1.0, 0.12),
            Yield::Shrink => self.zoomed(centre, 0.55, 1.0),
        }
    }
}
