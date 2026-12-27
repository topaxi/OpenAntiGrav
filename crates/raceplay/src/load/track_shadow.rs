//! The shadows a `.vex` circuit casts on itself: the loader's half of
//! `oag_mesh::mesh::track_shadow`.

use oag_mesh::mesh::{self, Model};
use oag_vex::track_shadow::TrackShadow;

/// Darkens `track_model` where the hulls `blob` authors stand in the light, on a title that draws
/// them (`oag_title::Looks::circuit_shadow_hulls`), and says so in the loader report.
pub(super) fn apply(
    track_model: &mut Model,
    blob: &[u8],
    (title, platform): (&oag_title::Title, oag_title::Platform),
    report: &mut Vec<String>,
) {
    if !title.looks.circuit_shadow_hulls.applies(platform) {
        return;
    }
    let Some(shadow) = TrackShadow::of_model(blob) else {
        return;
    };
    let done = mesh::track_shadow::darken(track_model, &shadow);
    report.push(format!(
        "circuit shadows: {} hull(s) at {:.2} dark over {} triangle(s) in {} draw(s), cut into \
         {}; {} moving hull(s) not drawn, {} unread",
        shadow.hulls.len(),
        shadow.light.darkness,
        done.shadowed,
        done.draws,
        done.cut_into,
        shadow.moving,
        shadow.unread,
    ));
}
