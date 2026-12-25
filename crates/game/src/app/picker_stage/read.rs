//! A selection's read: its stills and its preview mesh, off the disc and onto the GPU, on a
//! worker. The frame thread only takes the finished [`Preview`] over
//! (`docs/rendering/frame-thread-cpu.md`, "The ship picker under quick taps").

use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{Context, Result};
use log::{debug, warn};
use oag_hud::sprite::Sheet;
use oag_mesh_render::mesh_render::{Anisotropy, KeptBuildCache};
use oag_ui_screens::picker::slideshow::Slideshow;
use oag_ui_screens::picker::{self, Picker};

use super::{
    LiveryAxis, PreviewData, PreviewSource, PreviewTarget, Previews, SharedArchives,
    finish_preview, read_preview,
};
use crate::app::gpu::Gpu;
use crate::preview::Preview;

/// The previews' pipelines, shared by every worker that builds one. The frame thread never
/// locks it: a build may hold it for as long as a pipeline takes to compile.
pub(crate) type SharedPipelines = Arc<Mutex<KeptBuildCache>>;

/// Where a worker builds a read mesh: clones of the GPU handles, so it can hold them.
#[derive(Clone)]
pub(crate) struct Builder {
    pub(crate) device: wgpu::Device,
    pub(crate) queue: wgpu::Queue,
    pub(crate) format: wgpu::TextureFormat,
    pub(crate) anisotropy: Anisotropy,
    pub(crate) pipelines: SharedPipelines,
}

impl Builder {
    /// What a screen drawn on `gpu` builds on.
    pub(crate) fn of(gpu: &Gpu, anisotropy: Anisotropy) -> Self {
        Self {
            device: gpu.device.clone(),
            queue: gpu.queue.clone(),
            format: gpu.output.config.format,
            anisotropy,
            pipelines: Arc::clone(&gpu.preview_pipelines),
        }
    }

    /// Builds `data`, waiting here for whichever worker holds the pipelines.
    pub(crate) fn build(&self, data: PreviewData) -> Result<Preview> {
        let target = PreviewTarget {
            device: &self.device,
            queue: &self.queue,
            format: self.format,
            anisotropy: self.anisotropy,
        };
        let mut pipelines = self
            .pipelines
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        finish_preview(data, &target, &mut pipelines)
    }
}

pub(super) type Key = (usize, Option<String>);

/// What decides a selection's read: two reads with equal facts on one title and language read
/// the same bytes, which is what lets a screen adopt a read started before it opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ReadFacts {
    pub(super) key: Key,
    pub(super) kind: picker::Kind,
    pub(super) axis: LiveryAxis,
    pub(super) source: Option<PreviewSource>,
    pub(super) slideshow: bool,
    pub(super) mesh: bool,
}

impl ReadFacts {
    /// The read of `key` on a screen of `model` and `layout`.
    pub(super) fn of(
        key: Key,
        model: &Picker,
        layout: &picker::Layout,
        axis: LiveryAxis,
        sources: &[PreviewSource],
        previews: &Previews,
        entry_changed: bool,
    ) -> Self {
        let kind = model.kind();
        let hull_only = kind == picker::Kind::Ship && previews.ship_hull.is_some();
        let circuit_model = crate::preview::draws_circuit_model(previews.front_end, kind);
        let source = sources.get(key.0).cloned();
        Self {
            key,
            kind,
            axis,
            source,
            // A variant step redraws the pictures where one of the variants is painted by us.
            slideshow: (entry_changed || paints_stills(previews, kind))
                && layout.hd_track.is_none(),
            mesh: previews.meshes || hull_only || circuit_model,
        }
    }
}

/// What one selection's read needs, owned.
pub(super) struct ReadJob {
    pub(super) facts: ReadFacts,
    pub(super) previews: Previews,
    pub(super) archives: SharedArchives,
    pub(super) builder: Builder,
    /// The sheet to extend with the entry's stills, when [`ReadFacts::slideshow`] asks for them.
    pub(super) base: Option<Arc<Sheet>>,
}

pub(super) enum ShowRead {
    /// The entry did not change, or the title draws no stills.
    Unchanged,
    Loaded(Box<Slideshow>, Box<Sheet>),
    Failed,
}

/// What a worker read for one selection.
pub(super) struct Read {
    pub(super) key: Key,
    pub(super) show: ShowRead,
    pub(super) preview: Option<Result<Preview>>,
}

impl ReadJob {
    /// A selection's stills (on a sheet) and its mesh, parsed and built.
    fn run(self) -> Read {
        let ReadJob {
            facts,
            previews,
            archives,
            base,
            builder,
        } = self;
        let ReadFacts {
            key,
            kind,
            axis,
            source,
            mesh,
            ..
        } = facts;
        let Some(source) = source else {
            warn!("entry {} has no preview source", key.0);
            return Read {
                key,
                show: ShowRead::Unchanged,
                preview: None,
            };
        };
        let Ok(mut archives) = oag_thread::lock(&archives) else {
            warn!("the menu archives' lock is poisoned - the preview draws nothing");
            return Read {
                key,
                show: ShowRead::Failed,
                preview: None,
            };
        };
        let painted = painted_skin(&previews, &source, key.1.as_deref());
        let show = match base {
            Some(base) => {
                let device = (&builder.device, &builder.queue);
                read_slideshow(&mut archives, &previews, &source, &base, (device, painted))
            }
            None => ShowRead::Unchanged,
        };
        let data = mesh.then(|| {
            read_preview(
                &mut archives,
                &previews,
                kind,
                &source,
                key.1.as_deref(),
                axis,
            )
        });
        // Another read may want the disc while this one waits for the pipelines.
        drop(archives);
        let preview = data.map(|data| {
            data.and_then(|data| builder.build(data))
                .with_context(|| format!("entry {}", key.0))
        });
        Read { key, show, preview }
    }
}

/// Whether this title's `kind` screen draws a player's paint into the disc's pictures.
fn paints_stills(previews: &Previews, kind: picker::Kind) -> bool {
    kind == picker::Kind::Ship
        && previews
            .title
            .is_some_and(crate::livery_row::paints_by_name)
}

/// The player's picture the `variant` row holds, and the hull file under the craft's directory
/// that it paints.
struct PaintedSkin<'a> {
    skins: &'static oag_title::player_skin::PlayerSkins,
    entry: &'a str,
    hull: &'static str,
}

fn painted_skin<'a>(
    previews: &Previews,
    source: &'a PreviewSource,
    variant: Option<&str>,
) -> Option<PaintedSkin<'a>> {
    let PreviewSource::Ship { skins, .. } = source else {
        return None;
    };
    let title = previews.title?;
    if !paints_stills(previews, picker::Kind::Ship) {
        return None;
    }
    let (_, entry) = skins.iter().find(|(id, _)| Some(id.as_str()) == variant)?;
    let file = std::path::Path::new(entry.strip_prefix(oag_title::player_skin::PREFIX)?);
    let player = title.race.player_skins?;
    let folder = file.parent()?.file_name()?.to_str()?;
    let hull = player
        .hull_folders
        .iter()
        .find(|(_, own)| own.eq_ignore_ascii_case(folder))
        .map_or("Ship", |(stem, _)| *stem);
    Some(PaintedSkin {
        skins: player,
        entry,
        hull,
    })
}

/// The disc's `stills` of the craft at `location` with the player's picture drawn in their place.
fn paint_stills(
    archives: &mut oag_assets::Archives,
    device: oag_mesh_render::capture::On<'_>,
    location: &str,
    painted: &PaintedSkin<'_>,
    stills: &[crate::preview::Still],
    tint: [f32; 4],
) -> Result<Vec<oag_hud::sprite::DecodedImage>> {
    let name = format!(r"{location}\{}.vex", painted.hull);
    let blob = archives.read_name(&name)?;
    let mut hull = oag_mesh::mesh::build(&name, &blob)?;
    for line in crate::preview::paint(
        archives,
        painted.entry,
        &name,
        &mut hull,
        Some(painted.skins),
    ) {
        debug!("still {line}");
    }
    let started = web_time::Instant::now();
    let painted = crate::preview::skin_still::paint(device, &hull, stills, tint);
    debug!("still {name}: drawn in {:?}", started.elapsed());
    painted
}

/// Reads the entry's stills and puts them on a sheet of the screen's own - see
/// [`PickerStage::refresh_preview`].
///
/// **A craft entry as much as a circuit one**: Pure's craft preview is its team's own
/// `screen.xml` chain, and Pulse's and HD's craft files author no stills, so asking costs
/// an already-open archive read and returns an empty list there.
fn read_slideshow(
    archives: &mut oag_assets::Archives,
    previews: &Previews,
    source: &PreviewSource,
    base: &Sheet,
    (device, painted): (oag_mesh_render::capture::On<'_>, Option<PaintedSkin<'_>>),
) -> ShowRead {
    let (location, zone) = match source {
        PreviewSource::Track { location, zone, .. } => (location.clone(), *zone),
        PreviewSource::Ship { location, .. } => (location.clone(), false),
    };
    let mut report = Vec::new();
    let globals: Vec<(&str, &str)> = previews
        .globals
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();
    let loaded = crate::preview::slideshow(
        archives,
        &location,
        zone,
        &globals,
        &previews.strings,
        &mut report,
    );
    for line in report {
        warn!("{line}");
    }
    match loaded {
        Ok((mut show, mut blobs)) => {
            let mut report = Vec::new();
            let drawn = painted.and_then(|painted| {
                let srcs: Vec<&str> = blobs.iter().map(|(src, _)| src.as_str()).collect();
                let tint = show.tint_of(&srcs).unwrap_or([1.0; 4]);
                paint_stills(archives, device, &location, &painted, &blobs, tint)
                    .map_err(|error| warn!("{location}: the player's paint - {error:#}"))
                    .ok()
            });
            let drawn = drawn.unwrap_or_default();
            let srcs: Vec<&str> = drawn.iter().map(|image| image.src.as_str()).collect();
            show.untint(&srcs);
            blobs.retain(|(src, _)| drawn.iter().all(|image| image.src != *src));
            let sheet = base.extended_with(&blobs, drawn, &mut report);
            for line in report {
                debug!("slideshow {line}");
            }
            debug!(
                "slideshow {location}: {} state(s), {} still(s) on a {}x{} sheet",
                show.states().len(),
                blobs.len(),
                sheet.width,
                sheet.height
            );
            ShowRead::Loaded(Box::new(show), Box::new(sheet))
        }
        Err(error) => {
            warn!("{error:#} - the hexagonal window draws nothing");
            ShowRead::Failed
        }
    }
}

/// A selection's read, on a worker where there is one.
pub(super) enum Pending {
    #[cfg(not(target_arch = "wasm32"))]
    Task(oag_thread::Task<Read>),
    #[cfg(target_arch = "wasm32")]
    Done(Box<Read>),
}

impl Pending {
    pub(super) fn start(job: ReadJob) -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let guard = oag_thread::gpu_workers::Guard::enter("preview-read");
            Self::Task(oag_thread::Task::spawn("preview-read", move || {
                guard.hold_to_thread_end();
                job.run()
            }))
        }
        #[cfg(target_arch = "wasm32")]
        {
            Self::Done(Box::new(job.run()))
        }
    }

    /// Waits at most `most` for the worker, and says whether it has finished.
    pub(super) fn finished_within(&self, most: Duration) -> bool {
        let started = web_time::Instant::now();
        while !self.finished() {
            if started.elapsed() >= most {
                return false;
            }
            std::thread::sleep(Duration::from_micros(250));
        }
        true
    }

    pub(super) fn finished(&self) -> bool {
        match self {
            #[cfg(not(target_arch = "wasm32"))]
            Self::Task(task) => task.is_finished(),
            #[cfg(target_arch = "wasm32")]
            Self::Done(_) => true,
        }
    }

    pub(super) fn join(self) -> Option<Read> {
        match self {
            #[cfg(not(target_arch = "wasm32"))]
            Self::Task(mut task) => task.join().and_then(Result::ok),
            #[cfg(target_arch = "wasm32")]
            Self::Done(read) => Some(*read),
        }
    }
}

/// A screen's opening read, started on a worker before the screen opens, so that the frame that
/// opens the screen has nothing to wait for - see `session::opening_reads`. The screen adopts it
/// when it asks for the same read ([`ReadFacts`]) and reads for itself otherwise.
pub(crate) struct OpeningRead {
    facts: ReadFacts,
    archives: SharedArchives,
    built_with: (wgpu::TextureFormat, Anisotropy),
    pending: Pending,
}

/// What [`OpeningRead::start`] reads: a screen as it would open, and where to read and build it.
pub(crate) struct Opening<'a> {
    pub(crate) model: &'a Picker,
    pub(crate) layout: &'a picker::Layout,
    pub(crate) axis: LiveryAxis,
    pub(crate) sources: &'a [PreviewSource],
    pub(crate) previews: &'a Previews,
    pub(crate) archives: &'a SharedArchives,
    pub(crate) base: &'a Arc<Sheet>,
    pub(crate) builder: Builder,
}

impl OpeningRead {
    /// Starts the read of what the screen opens on.
    pub(crate) fn start(opening: Opening<'_>) -> Self {
        let Opening {
            model,
            layout,
            axis,
            sources,
            previews,
            archives,
            base,
            builder,
        } = opening;
        let key = (model.index(), model.variant().map(|(id, _)| id.clone()));
        let facts = ReadFacts::of(key, model, layout, axis, sources, previews, true);
        let job = ReadJob {
            base: facts.slideshow.then(|| Arc::clone(base)),
            facts: facts.clone(),
            previews: previews.clone(),
            archives: Arc::clone(archives),
            builder: builder.clone(),
        };
        Self {
            facts,
            archives: Arc::clone(archives),
            built_with: (builder.format, builder.anisotropy),
            pending: Pending::start(job),
        }
    }

    /// The read, if it is the one a screen of these facts, archives and builder would start.
    pub(super) fn adopt(
        self,
        facts: &ReadFacts,
        archives: &SharedArchives,
        builder: &Builder,
    ) -> Option<Pending> {
        (self.facts == *facts
            && Arc::ptr_eq(&self.archives, archives)
            && self.built_with == (builder.format, builder.anisotropy))
            .then_some(self.pending)
    }

    /// Whether the worker has finished.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn landed(&self) -> bool {
        self.pending.finished()
    }
}
