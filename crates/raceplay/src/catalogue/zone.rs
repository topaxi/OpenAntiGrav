//! The circuits a Zone race can be picked from.

use super::{Track, all_tracks, all_tracks_named};

/// The Zone circuits `documents` declares for a title that keeps them as `zone` says
/// ([`oag_title::ZoneCircuit::menu_tracks`]), with how many of them have no geometry, so that
/// `holds` says no to their entry, and are left out. The desktop's CIRCUIT row and the ports'
/// list are this one.
#[must_use]
pub fn tracks(
    mut holds: impl FnMut(&str) -> bool,
    zone: oag_title::ZoneCircuit,
    documents: &[String],
) -> (Vec<Track>, usize) {
    let race_tracks = all_tracks(documents);
    let declared = zone.menu_tracks(
        &race_tracks,
        |track| track.available_in_zone,
        |names| all_tracks_named(documents, names),
    );
    let declared_count = declared.len();
    let tracks: Vec<_> = declared
        .into_iter()
        .filter(|track| holds(&track.entry_name()))
        .collect();
    let missing = declared_count - tracks.len();
    (tracks, missing)
}
