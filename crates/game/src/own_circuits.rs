//! This project's own circuits, listed after the disc's in a title's Track Creation
//! (`docs/architecture/menus.md`, "Own circuits in Pulse's Track Creation"): the rows, the
//! outline built from the track's spline and the stills cut to the disc's card.

use oag_ui_screens::picker::{Details, Entry};

use crate::app::picker_stage::PreviewSource;
use crate::custom_tracks::Scan;

pub(crate) mod outline;
pub(crate) mod stills;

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
    front_end.is_some_and(|f| f.preview_meshes && f.circuit_models.is_empty())
        && layout.hd_track.is_none()
}

/// The finished scan's own-format files whose host is the screen's title, in the scan's order.
/// Nothing until the scan has finished.
pub(crate) fn rows(scan: &Scan, listed: &Listed<'_>) -> Vec<Row> {
    let slug = oag_source::layers::slug(listed.title);
    scan.listed()
        .iter()
        .filter(|l| l.kind == oag_raceplay::foreign::survey::Kind::Own)
        .filter(|l| l.host.as_deref() == Some(slug.as_str()))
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
