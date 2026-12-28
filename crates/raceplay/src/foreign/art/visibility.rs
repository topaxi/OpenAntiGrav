//! A track file's visibility table (`[[art.section]]`) as the section partition a disc
//! circuit's `section` nodes become.

use oag_trackfile::art::Art;
use oag_vex::pvs::{Aabb, Section, TrackPvs};

/// The table, `None` where the file has none.
pub(super) fn table(art: &Art) -> Option<TrackPvs> {
    (!art.sections.is_empty()).then(|| {
        TrackPvs::from_sections(art.sections.iter().map(|section| {
            Section {
                index: section.id,
                visible: section
                    .sees
                    .iter()
                    .fold(1 << section.id, |mask, &id| mask | 1u64 << id),
                bounds: Some(Aabb {
                    min: section.min,
                    max: section.max,
                }),
            }
        }))
    })
}
