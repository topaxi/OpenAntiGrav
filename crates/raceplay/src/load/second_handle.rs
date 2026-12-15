//! A second [`oag_assets::Archives`] for a read that runs beside the load.
//!
//! The load's own handle is one `&mut`, so two reads cannot overlap on it. A thread that reads
//! beside it opens the same source, packs and layers on a disc image of its own (a CHD's lock
//! covers its hunk decode, so a shared image would only take turns) and hands back what its reads
//! put in the load report and the layer answers. Not on the web, where the load's worker
//! spawns none.

#[cfg(not(target_arch = "wasm32"))]
use super::Options;

/// The same source, packs and layers [`super::sim`] opened the load's own handle on, or `None`
/// where there is no second one to open (a server extraction has its own opener).
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn open(options: &Options) -> Option<oag_assets::Archives> {
    open_plain(options).map(oag_assets::Archives::memoising_reads)
}

/// [`open`] without the read memo: for a reader that hands each entry on instead of keeping it.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn open_plain(options: &Options) -> Option<oag_assets::Archives> {
    open_of(options, &options.source)
}

#[cfg(not(target_arch = "wasm32"))]
fn open_of(options: &Options, source: &str) -> Option<oag_assets::Archives> {
    if options.server_source {
        return None;
    }
    let oag_source::dlc::Scan {
        pulse: packs,
        pure: pure_packs,
        ..
    } = oag_source::dlc::packs_from_defaults(
        &options.dlc,
        &oag_source::cache::default_dlc_cache_dir(),
    );
    match oag_source::title::open_source_in(source, packs, pure_packs, &options.layering()) {
        Ok(opened) => Some(opened.archives),
        Err(why) => {
            log::debug!("no second archive handle, reading on the load's own: {why:#}");
            None
        }
    }
}

/// [`open`] on `options.craft_source`, with the packs that source takes ([`super::sim`]).
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn open_craft(options: &Options) -> Option<oag_assets::Archives> {
    let source = options.craft_source.as_deref()?;
    open_of(options, source).map(oag_assets::Archives::memoising_reads)
}

/// `hits` the second handle recorded, in the load's own list, once each as a read there would
/// have recorded them.
pub(super) fn take_layer_hits(
    archives: &mut oag_assets::Archives,
    hits: Vec<oag_assets::layers::Hit>,
) {
    for hit in hits {
        if !archives.layer_hits.contains(&hit) {
            archives.layer_hits.push(hit);
        }
    }
}
