//! The race HUD drawn under the `hud` settings page, so its rows are seen as they are
//! stepped (`docs/ui/hud.md`, "HUD WIDTH and HUD HEIGHT").
//!
//! The title's own layout files and sprites, read on a worker the first time the page is up
//! and dropped with it. A front end shows sample values; a paused race shows its own.
//! The web build has no preview: its GPU objects cannot be built on a worker.

use std::path::PathBuf;

use log::{debug, warn};
use oag_hud::Readout;
use oag_race::Mode;
use oag_ui::menu::Menu;
use oag_ui::pointer::Pointer;

use super::gpu::{Gpu, GpuContext};
use crate::hud_overlay::Overlay;
use crate::settings::Settings;

/// The page the preview belongs to.
pub(crate) const PAGE: &str = "hud";

/// Menu ticks the menu stays aside after the last step: 1.5 s.
const UP_TICKS: u32 = 90;

/// How far the change in or out goes in one menu tick: 0.15 s end to end.
const FADE_PER_TICK: f32 = 1.0 / 9.0;

/// The settings whose rows bring the preview up when stepped.
const SETTINGS: [&str; 4] = [
    "graphics.hud_safe_area",
    "graphics.hud_width",
    "graphics.hud_height",
    "display.hud_style",
];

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
    loading: Option<(Key, oag_thread::Task<Option<Box<Overlay>>>)>,
    /// A load that produced no HUD, so it is not asked for again every frame.
    failed: Option<Key>,
    readout: Readout,
    /// The page as it was at the last step, drawing that row alone.
    row: Option<Box<Menu>>,
    /// Menu ticks since that step.
    age: u32,
    /// How far the menu has stepped aside, 0 to 1.
    alpha: f32,
    /// The rect the row was last drawn in, and how far from there the page holds it.
    placed: Option<([f32; 4], [f32; 2])>,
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

    /// Called every frame the page is up: starts or takes a load, applies the rows to the
    /// overlay and keeps `readout` for [`Self::draw`].
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn update(
        &mut self,
        gpu: &Gpu,
        settings: &Settings,
        key: Key,
        request: impl FnOnce(Key) -> Request,
        readout: Readout,
        cockpit: bool,
    ) {
        self.readout = readout;
        self.load(gpu, settings, key, request);
        if let Some((_, overlay)) = &mut self.ready {
            overlay.set_safe_area(settings.graphics.hud_safe_area);
            overlay.set_span(settings.graphics.hud_span);
            overlay.set_dynamic_hud(settings.display.dynamic_hud, cockpit);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn load(
        &mut self,
        gpu: &Gpu,
        settings: &Settings,
        key: Key,
        request: impl FnOnce(Key) -> Request,
    ) {
        if let Some((_, task)) = &mut self.loading {
            if !task.is_finished() {
                return;
            }
            if let Some((key, mut task)) = self.loading.take() {
                match task.join().and_then(Result::ok).flatten() {
                    Some(overlay) => self.ready = Some((key, overlay)),
                    None => {
                        warn!("HUD preview: no HUD to show");
                        self.ready = None;
                        self.failed = Some(key);
                    }
                }
            }
        }
        if self.ready.as_ref().is_some_and(|(have, _)| have == &key)
            || self.failed.as_ref() == Some(&key)
        {
            return;
        }
        let request = request(key.clone());
        debug!("HUD preview: reading {}'s HUD", key.title);
        // The GPU half is built on the worker too: it costs tens of milliseconds on HD.
        let (device, queue) = (gpu.device.clone(), gpu.queue.clone());
        let format = gpu.format();
        let scale = settings.graphics.hud_scale;
        let guard = oag_thread::gpu_workers::Guard::enter("hud-preview");
        let task = oag_thread::Task::spawn("hud-preview", move || {
            guard.hold_to_thread_end();
            let assets = read(request)?;
            Overlay::new(&device, &queue, format, &assets, scale)
                .map_err(|error| warn!("HUD preview: {error:#}"))
                .ok()
                .flatten()
                .map(Box::new)
        });
        self.loading = Some((key, task));
    }

    /// Takes what a menu tick's presses did: `changed` the settings it moved, `menu` the
    /// page after them, `dismissed` whether a press that ends the preview was among them.
    pub(crate) fn pressed<'a>(
        &mut self,
        mut changed: impl Iterator<Item = &'a str>,
        menu: &Menu,
        dismissed: bool,
    ) {
        if dismissed {
            self.dismiss();
        } else if menu.page().id == PAGE && changed.any(|setting| SETTINGS.contains(&setting)) {
            self.row = Some(Box::new(menu.solo()));
            self.age = 0;
        }
    }

    pub(crate) fn dismiss(&mut self) {
        self.age = self.age.max(UP_TICKS);
    }

    /// Whether the menu is aside, or on its way there.
    pub(crate) fn is_up(&self) -> bool {
        self.ready.is_some() && self.row.is_some() && self.age < UP_TICKS
    }

    /// What a drive reads of the preview: see `drive::state::State::hud_preview`.
    pub(crate) fn report(&self) -> Option<&'static str> {
        self.ready
            .is_some()
            .then(|| if self.is_up() { "up" } else { "ready" })
    }

    /// One menu tick. The menu only goes once there is a HUD to show.
    pub(crate) fn tick(&mut self) {
        let up = self.is_up();
        self.age = self.age.saturating_add(1);
        let step = if up { FADE_PER_TICK } else { -FADE_PER_TICK };
        self.alpha = (self.alpha + step).clamp(0.0, 1.0);
    }

    pub(crate) fn alpha(&self) -> f32 {
        if self.ready.is_some() {
            self.alpha
        } else {
            0.0
        }
    }

    /// The row left on screen, drawing alone.
    pub(crate) fn row(&self) -> Option<&Menu> {
        self.row.as_deref()
    }

    /// Notes where the row was drawn, so a pointer on it reaches it.
    pub(crate) fn place(&mut self, drawn: [f32; 4], to_page: [f32; 2]) {
        self.placed = Some((drawn, to_page));
    }

    /// What the menu under the preview is given of `pointer`: a click on the row moved back
    /// to where the page holds it, a back or a wheel as they are, and nothing otherwise. A
    /// click off the row only brings the menu back.
    pub(crate) fn pointer(&mut self, pointer: Pointer) -> Option<Pointer> {
        if !self.is_up() {
            return Some(pointer);
        }
        if pointer.back || pointer.scroll != 0 {
            self.dismiss();
            return Some(pointer);
        }
        if !pointer.clicked {
            return None;
        }
        let (Some((drawn, [dx, dy])), Some((x, y))) = (self.placed, pointer.at) else {
            return None;
        };
        if !oag_ui::pointer::contains(drawn, (x, y)) {
            self.dismiss();
            return None;
        }
        Some(Pointer {
            at: Some((x + dx, y + dy)),
            ..pointer
        })
    }

    /// Draws the HUD over `view`.
    pub(crate) fn draw(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        viewport: (f32, f32, f32, f32),
    ) {
        let alpha = self.alpha;
        if let Some((_, overlay)) = &mut self.ready {
            overlay.set_alpha(alpha);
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

#[cfg(not(target_arch = "wasm32"))]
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
