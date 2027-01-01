//! A Pure circuit's own shadows, darkened into its vertex colours as the desktop's loader does
//! it (`oag_mesh::mesh::track_shadow`), on a title that draws them.

use anyhow::Result;
use oag_mesh::mesh::{self, Model};
use oag_vex::track_shadow::TrackShadow;

/// Darkens `model` where the hulls `blob` authors stand in the light, without reopening the disc.
pub fn apply_with(
    model: &mut Model,
    title: &'static oag_title::Title,
    platform: oag_assets::Platform,
    blob: &[u8],
) -> Result<()> {
    let casts = &title.looks.circuit_shadow_hulls;
    if !casts.applies(platform) {
        return Ok(());
    }
    let Some(shadow) = TrackShadow::of_model(blob) else {
        return Ok(());
    };
    let done = mesh::track_shadow::darken(model, &shadow);
    say!(
        "circuit shadows: {} hull(s) darkened {} triangle(s), cut into {}",
        shadow.hulls.len(),
        done.shadowed,
        done.cut_into
    );
    Ok(())
}

/// Darkens `model` where the hulls `blob` authors stand in the light. `spec` names the disc the
/// circuit came from.
pub fn apply(model: &mut Model, spec: &str, blob: &[u8]) -> Result<()> {
    let image = spec.rsplit_once(':').map_or(spec, |(image, _)| image);
    let opened = oag_source::title::open_source(image, Vec::new(), Vec::new())?;
    apply_with(model, opened.title, opened.archives.layout.platform, blob)
}
