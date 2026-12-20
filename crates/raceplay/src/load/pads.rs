//! A PS3 circuit's `Speedup Pad`/`Weapon Pad` geometry.
//!
//! Its own module for the reason `geometry.rs`'s own doc comment gives: a
//! circuit's pad geometry needs a node-ordered pass entirely separate from
//! `mesh::rcs::build_scene`'s world-space one, and building both models here
//! keeps that decision in one place rather than repeated at each call site.

use super::*;
use oag_mesh::mesh::rcs::psp2::circuit_pads::PadTrigger;

/// Both pad models for a PS3 source, through `mesh::rcs::build_pads`/
/// `build_weapon_pads` - see that pair's own doc comment for why a PS3
/// circuit needs a dedicated pass rather than `vex_geometry`'s ordinary one.
///
/// `geometry` is the `.rcsmodel` blob beside `track_blob`, already read by
/// the caller (it is what decided `ps3_geometry` was `Some` in the first
/// place).
pub(super) fn ps3_pad_models(
    archives: &mut oag_assets::Archives,
    track: &str,
    track_blob: &[u8],
    (geometry, store): (&[u8], oag_display::scene_store::SceneStore),
    report: &mut Vec<String>,
) -> Result<(Option<mesh::Model>, Option<mesh::Model>)> {
    let (pads, built) = mesh::rcs::build_pads(
        track,
        track_blob,
        geometry,
        &mut crate::stages::reader(archives),
        store,
    )?;
    report.push(format!("speedup pads: {}", built.describe()));
    let pad_model = (!pads.indices.is_empty()).then_some(pads);

    let (pads, built) = mesh::rcs::build_weapon_pads(
        track,
        track_blob,
        geometry,
        &mut crate::stages::reader(archives),
        store,
    )?;
    report.push(format!("weapon pads: {}", built.describe()));
    let weapon_pad_model = (!pads.indices.is_empty()).then_some(pads);

    Ok((pad_model, weapon_pad_model))
}

/// Gives each of a 2048 or Omega circuit's drawn weapon pads its place in the race's trigger
/// lists: the armed trigger whose box holds the middle of the picture. `armed` says, per
/// authored pad, whether this race keeps it.
///
/// A race pad and its elimination twin can share a spot, and there the shape's name picks. It
/// cannot pick alone: the HD-lineage circuits' shapes and nodes are numbered apart
/// (`docs/rendering/pads.md`, "2048 and Omega").
pub(super) fn match_pad_bars(
    model: &mut mesh::Model,
    track_blob: &[u8],
    armed: &[bool],
    report: &mut Vec<String>,
) {
    if model.pad_bars.is_empty() {
        return;
    }
    let nodes = oag_vex::vex::nodes(track_blob).unwrap_or_default();
    let Some(class) = oag_vex::vex::classes_of(track_blob)
        .ok()
        .and_then(|classes| classes.weapon_pad)
    else {
        return;
    };
    let mut triggers = Vec::new();
    for (authored, (name, pad)) in oag_vex::pads::named_volumes(track_blob, &nodes, class)
        .into_iter()
        .enumerate()
    {
        if armed.get(authored).copied().unwrap_or(true) {
            let trigger = PadTrigger {
                armed: u32::try_from(triggers.len()).unwrap_or(0),
                authored: u32::try_from(authored).unwrap_or(0),
            };
            triggers.push((name, pad, trigger));
        }
    }
    let (mut unmatched, mut ambiguous) = (0, 0);
    for bar in &mut model.pad_bars {
        let holding: Vec<_> = triggers
            .iter()
            .filter(|(_, pad, _)| pad.contains(bar.centre))
            .collect();
        let namesake = holding
            .iter()
            .find(|(name, _, _)| name.eq_ignore_ascii_case(&bar.shape));
        ambiguous += usize::from(holding.len() > 1 && namesake.is_none());
        bar.trigger = namesake
            .or(holding.first())
            .map(|&&(_, _, trigger)| trigger);
        unmatched += usize::from(bar.trigger.is_none());
    }
    report.push(format!(
        "weapon pad lights: {} glow entries over {} armed pad(s), {unmatched} in no pad's box, \
         {ambiguous} in several with no namesake",
        model.pad_bars.len(),
        triggers.len()
    ));
}

/// What [`ps3_pad_models`] returns.
pub(super) type PadModels = (Option<mesh::Model>, Option<mesh::Model>);

/// What [`PadsJob`]'s thread read: the models, the report lines and the layer answers of its
/// reads.
#[cfg(not(target_arch = "wasm32"))]
struct PadsRead {
    models: Result<PadModels>,
    report: Vec<String>,
    layer_hits: Vec<oag_assets::layers::Hit>,
}

/// [`ps3_pad_models`] read on a thread of its own, on a second [`oag_assets::Archives`] handle,
/// beside the track model it shares the geometry bytes with, and handed back where the serial
/// load built them. Their textures go up through a sink of the thread's own, on the device the
/// load's is open on, so a model is bound to the same device either way.
///
/// Where there is no second handle, or on the web, [`Self::finish`] builds them on the load's own.
pub(super) struct PadsJob {
    #[cfg(not(target_arch = "wasm32"))]
    task: oag_thread::Task<Option<PadsRead>>,
}

impl PadsJob {
    /// Starts reading the pads of the circuit whose `.rcsmodel` is `geometry`.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn start(
        options: &Options,
        track: &str,
        track_blob: &[u8],
        geometry: &[u8],
        store: oag_display::scene_store::SceneStore,
        pictures: &mesh::rcs::shared_pictures::SharedPictures,
    ) -> Self {
        let options = options.clone();
        let pictures = pictures.clone();
        let (track, track_blob, geometry) =
            (track.to_string(), track_blob.to_vec(), geometry.to_vec());
        // The sink's uploads reach the driver from this thread: it is a GPU worker until it ends
        // (`oag_thread::gpu_workers`).
        let sink = oag_mesh_render::mesh_render::current_texture_sink();
        let guard = sink
            .as_ref()
            .map(|_| oag_thread::gpu_workers::Guard::enter("race-pads"));
        let task = oag_thread::Task::spawn("race-pads", move || {
            if let Some(guard) = guard {
                guard.hold_to_thread_end();
            }
            let _trace = oag_assets::load_trace::join();
            oag_assets::load_trace::phase("pad models: open handle");
            let mut archives = super::second_handle::open(&options)?;
            oag_assets::load_trace::phase("pad models: read");
            let _scope = sink.as_ref().map(|(device, queue)| {
                oag_mesh_render::mesh_render::TextureSinkScope::open(device, queue)
            });
            let mut report = Vec::new();
            let models = pictures.scoped(|| {
                ps3_pad_models(
                    &mut archives,
                    &track,
                    &track_blob,
                    (&geometry, store),
                    &mut report,
                )
            });
            Some(PadsRead {
                models,
                report,
                layer_hits: std::mem::take(&mut archives.layer_hits),
            })
        });
        Self { task }
    }

    #[cfg(target_arch = "wasm32")]
    pub(super) fn start(
        _options: &Options,
        _track: &str,
        _track_blob: &[u8],
        _geometry: &[u8],
        _store: oag_display::scene_store::SceneStore,
        _pictures: &mesh::rcs::shared_pictures::SharedPictures,
    ) -> Self {
        Self {}
    }

    /// The pad models, waiting for the thread if it is still reading; `archives`, `track`,
    /// `track_blob`, `geometry` and `store` are the load's own, for the serial read.
    pub(super) fn finish(
        #[cfg_attr(target_arch = "wasm32", allow(unused_mut))] mut self,
        archives: &mut oag_assets::Archives,
        track: &str,
        track_blob: &[u8],
        geometry: (&[u8], oag_display::scene_store::SceneStore),
        report: &mut Vec<String>,
    ) -> Result<PadModels> {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(read) = self.task.join().and_then(Result::ok).flatten() {
            super::second_handle::take_layer_hits(archives, read.layer_hits);
            report.extend(read.report);
            return read.models;
        }
        ps3_pad_models(archives, track, track_blob, geometry, report)
    }
}

/// A Detonator race's pads on a title that ships no Detonator pad model
/// (`oag_title::DetonatorPads::circuit_weapon_pad_key`): the race circuit's own first
/// `Weapon Pad`, drawn once at each of `places` and held at key `key` of the weapon pad's
/// ready cycle (`oag_render::weapon_pad::READY_KEYFRAMES`). The race circuit is `track`'s
/// race twin where the title derives one (a Zone circuit authors speed pads alone), else
/// `track` itself. `None`, with a report line, where nothing is placed or nothing builds.
pub(super) fn circuit_weapon_pads(
    archives: &mut oag_assets::Archives,
    title: &oag_title::Title,
    track: &str,
    places: &[[f32; 16]],
    key: usize,
    report: &mut Vec<String>,
) -> Option<mesh::Model> {
    let donor = title
        .race
        .zone
        .race_of(track)
        .unwrap_or_else(|| track.to_string());
    let Some(colour) = oag_render::weapon_pad::READY_KEYFRAMES.get(key) else {
        report.push(format!(
            "Detonator pads: the weapon pad's ready cycle has no key {key}; no pad is drawn"
        ));
        return None;
    };
    let blob = match archives.read_name(&donor) {
        Ok(blob) => blob,
        Err(e) => {
            report.push(format!("Detonator pads: {donor}: {e}; no pad is drawn"));
            return None;
        }
    };
    let mut build = |external| match mesh::build_weapon_pads_placed(&donor, &blob, external, places)
    {
        Ok(model) => Some(model),
        Err(e) => {
            report.push(format!("Detonator pads: {donor}: {e}; no pad is drawn"));
            None
        }
    };
    let mut model = build(None)?;
    if !model.textures.is_empty()
        && model.textures.iter().all(Option::is_none)
        && let Some(external) = ps2_texture_set(archives, &donor)
    {
        model = build(Some(&external))?;
    }
    if model.indices.is_empty() {
        report.push(format!(
            "Detonator pads: {donor} authors no Weapon Pad; no pad is drawn"
        ));
        return None;
    }
    for vertex in &mut model.vertices {
        vertex.colour = [
            colour[0] / 255.0,
            colour[1] / 255.0,
            colour[2] / 255.0,
            vertex.colour[3],
        ];
    }
    report.push(format!(
        "Detonator pads: {} pad(s) carry {donor}'s weapon pad, held at its ready cycle's key {key}",
        model.node_vertex_ranges.len()
    ));
    Some(model)
}
