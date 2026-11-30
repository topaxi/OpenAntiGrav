//! The `graphics.water` setting on a title's `.vex` circuit: the loader's half of
//! `oag_mesh::mesh::vex_water` and `oag_mesh::mesh::vex_sea`.

use oag_display::display::Water;
use oag_mesh::mesh::{self, Model};

/// Applies `law` to `track_model`: `off` holds an open sea still, `enhanced` tags the water
/// surfaces `title` lists for this circuit (`oag_title::water`), and anything else leaves the
/// model as built. Says what it did in the loader report.
pub(super) fn apply(
    track_model: &mut Model,
    law: Water,
    title: &oag_title::Title,
    track: &str,
    report: &mut Vec<String>,
) {
    let sea = mesh::vex_sea::draws(track_model);
    if sea > 0 {
        let held = law == Water::Off;
        if held {
            mesh::vex_sea::still(track_model);
        }
        report.push(format!(
            "{track}: open sea, {sea} draw(s){}",
            if held { ", held still" } else { "" }
        ));
    }
    if law != Water::Enhanced {
        return;
    }
    let Some(names) = title.water.textures_of(track) else {
        return;
    };
    let tagged = mesh::vex_water::enhanced(track_model, names);
    report.push(format!(
        "{track}: enhanced water on {} texture(s), {} draw(s), {} vertex(es){}",
        tagged.slots,
        tagged.draws,
        tagged.vertices,
        if tagged.missing.is_empty() {
            String::new()
        } else {
            format!(" ({} not bound here)", tagged.missing.join(", "))
        }
    ));
}
