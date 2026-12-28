//! This project's own circuits, listed after the disc's in a title's Track Creation
//! (`docs/architecture/menus.md`, "Own circuits in Pulse's Track Creation"): the rows, the
//! outline built from the track's spline and the stills cut to the disc's card.

use std::path::PathBuf;

use oag_ui_screens::picker::{Details, Entry};

use crate::app::picker_stage::PreviewSource;
use crate::custom_tracks::Scan;
use oag_raceplay::foreign::survey::Listing;

pub(crate) mod outline;
pub(crate) mod stills;
#[cfg(test)]
mod tests;

/// One own circuit as Track Creation lists it.
pub(crate) struct Row {
    pub(crate) entry: Entry,
    /// Why it cannot be raced, shown while it is selected.
    pub(crate) reason: Option<String>,
    pub(crate) source: PreviewSource,
}

/// What [`rows`] reads about the screen it lists for.
pub(crate) struct Listed<'a> {
    pub(crate) title: &'a oag_title::Title,
    /// The disc circuit whose screen file and outline camera every own circuit borrows: the
    /// screen's first.
    pub(crate) donor: &'a str,
    pub(crate) zone: bool,
    /// The panel's three rows for a circuit's records key.
    pub(crate) info: &'a dyn Fn(&str) -> [String; 3],
}

/// Whether `front_end`'s track screen can show an own circuit: one that draws a circuit's
/// outline mesh over its stills, which Pulse's does.
pub(crate) fn screen_takes_own(
    front_end: Option<&oag_title::FrontEnd>,
    layout: &oag_ui_screens::picker::Layout,
) -> bool {
    title_takes_own(front_end) && layout.hd_track.is_none()
}

fn title_takes_own(front_end: Option<&oag_title::FrontEnd>) -> bool {
    front_end.is_some_and(|f| f.preview_meshes && f.circuit_models.is_empty())
}

/// Whether `listing` is one of the rows `title`'s Track Creation lists.
fn hosted_by(listing: &Listing, title: &oag_title::Title) -> bool {
    listing.kind == oag_raceplay::foreign::survey::Kind::Own
        && listing.host.as_deref() == Some(oag_source::layers::slug(title).as_str())
}

/// Whether a launch off `title`'s Track Creation may race `listing`: a row it lists that is not
/// dimmed. A stored pick from another title's list races nothing.
pub(crate) fn raceable(listing: &Listing, title: &oag_title::Title) -> bool {
    title_takes_own(title.front_end)
        && hosted_by(listing, title)
        && listing.problem.is_none()
        && crate::custom_tracks::not_offered(listing, Some(title)).is_none()
}

/// The files Track Creation lists for `title`, in the scan's order: its own-format files hosted
/// by it, one per id. A later file with an id already listed is left out: a pick, and a record,
/// name a circuit by its id.
fn listed_for<'a>(scan: &'a Scan, title: &oag_title::Title) -> Vec<&'a Listing> {
    let mut out: Vec<&Listing> = Vec::new();
    for listing in scan.listed().iter().filter(|l| hosted_by(l, title)) {
        match out.iter().find(|first| first.id == listing.id) {
            Some(first) => log::debug!(
                "{}: not listed, {} has the same id",
                listing.path.display(),
                first.path.display()
            ),
            None => out.push(listing),
        }
    }
    out
}

/// The name of the own circuit a recording or a record keeps under `key`, once the scan has
/// finished. Any title's: a file that is not raceable now still has its name.
pub(crate) fn title_of(scan: &Scan, key: &str) -> Option<String> {
    scan.by_key(key).map(|listing| listing.title.clone())
}

/// The file a launch off `title`'s Track Creation races for the pick `key`: the listed row's.
pub(crate) fn file_for(scan: &Scan, key: &str, title: &oag_title::Title) -> Option<PathBuf> {
    listed_for(scan, title)
        .into_iter()
        .find(|listing| listing.id == key)
        .filter(|listing| raceable(listing, title))
        .map(|listing| listing.path.clone())
}

/// The finished scan's own-format files whose host is the screen's title, in the scan's order.
/// Nothing until the scan has finished.
pub(crate) fn rows(scan: &Scan, listed: &Listed<'_>) -> Vec<Row> {
    listed_for(scan, listed.title)
        .into_iter()
        .map(|listing| {
            let reason = listing
                .problem
                .clone()
                .or_else(|| crate::custom_tracks::not_offered(listing, Some(listed.title)));
            let source = if listing.problem.is_some() {
                PreviewSource::Nothing
            } else {
                PreviewSource::TrackFile {
                    file: listing.path.clone(),
                    donor: listed.donor.to_string(),
                    pictures: listing.previews.clone(),
                    zone: listed.zone,
                }
            };
            Row {
                entry: Entry {
                    id: listing.id.clone(),
                    label: listing.title.clone(),
                    details: Details::Track {
                        info: (listed.info)(&listing.id),
                        emblem: None,
                        icon: None,
                        reversed: false,
                        model_pose: None,
                    },
                },
                reason,
                source,
            }
        })
        .collect()
}
