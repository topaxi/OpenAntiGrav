//! The `graphics.water` setting on a title's `.vex` circuit: the loader's half of
//! `oag_mesh::mesh::vex_water` and `oag_mesh::mesh::vex_sea`.

use oag_display::display::Water;
use oag_mesh::mesh::{self, Model};

/// Applies `law` to `track_model`: `off` holds an open sea still, `enhanced` draws an open sea
/// and the water surfaces `title` lists for this circuit (`oag_title::water`) as enhanced
/// water, and anything else leaves the model as built. Says what it did in the loader report.
pub(super) fn apply(
    track_model: &mut Model,
    law: Water,
    title: &oag_title::Title,
    track: &str,
    report: &mut Vec<String>,
) {
    underwater_fog(track_model, title, track, report);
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
        // `enhanced` has its own look from below, so its sea stays two-sided.
        if law != Water::Enhanced && title.water.culls_sea(track) {
            // `geometry::with_batch_cull` keeps only the sea's cull flags where the title's
            // batch rule does not ask for all of them.
            track_model.per_batch_cull = true;
            report.push(format!("{track}: open sea, back faces culled"));
        }
    }
    if law != Water::Enhanced {
        return;
    }
    if sea > 0 {
        let tagged = mesh::vex_water::enhanced_sea(track_model);
        report.push(line(track, "the open sea", &tagged));
    }
    if let Some(names) = title.water.textures_of(track) {
        let tagged = mesh::vex_water::enhanced(track_model, names);
        let what = format!("{} texture(s)", tagged.slots);
        report.push(line(track, &what, &tagged));
    }
}

/// The planar reflection `enhanced` water samples, where `track_model` has water: the
/// circuit above the water mirrored into HD's reflection target (`scene::behind_glass`,
/// [`crate::scene::behind_glass::Mirror::enhanced`]).
pub(super) fn reflection(
    track_model: &Model,
    law: Water,
    track: &str,
    resolution: oag_display::display::ReflectionResolution,
    report: &mut Vec<String>,
) -> Option<crate::BehindGlassModels> {
    if law != Water::Enhanced {
        return None;
    }
    let height = mesh::vex_water::height(track_model)?;
    let reflected = mesh::vex_water::reflected(track_model, height);
    report.push(format!(
        "{track}: enhanced water reflects the circuit about y = {height:.2}, {} draw(s)",
        reflected.draws.len()
            + reflected.alpha_tested_draws.len()
            + reflected.transparent_draws.len()
    ));
    Some(crate::BehindGlassModels {
        size: crate::scene::behind_glass::REFLECTION_SIZE,
        groups: mesh::rcs::BehindGlass {
            primary_fog: Some(reflected),
            alternate_fog: None,
        },
        alternate_fog: None,
        mirror: Some(crate::scene::behind_glass::Mirror::enhanced(height)),
        sky_floor: None,
        resolution,
    })
}

/// Hands the model the title's underwater fog where a vertex of it is flagged for one. It is
/// the circuit's own picture, so the setting does not move it.
fn underwater_fog(
    track_model: &mut Model,
    title: &oag_title::Title,
    track: &str,
    report: &mut Vec<String>,
) {
    let Some(fog) = title.water.underwater_fog else {
        return;
    };
    let flagged = track_model
        .vertices
        .iter()
        .filter(|v| v.slots & mesh::slots::SECOND_FOG != 0)
        .count();
    if flagged == 0 {
        return;
    }
    track_model.caustic.underwater_fog = Some(oag_mesh::mesh::TrackFog::linear(
        fog.colour, fog.near, fog.far,
    ));
    report.push(format!(
        "{track}: underwater fog {:.0}..{:.0} on {flagged} vertex(es)",
        fog.near, fog.far
    ));
}

/// The loader report's line for one tagging.
fn line(track: &str, what: &str, tagged: &mesh::vex_water::Report) -> String {
    format!(
        "{track}: enhanced water on {what}, {} draw(s), {} vertex(es){}",
        tagged.draws,
        tagged.vertices,
        if tagged.missing.is_empty() {
            String::new()
        } else {
            format!(" ({} not bound here)", tagged.missing.join(", "))
        }
    )
}
