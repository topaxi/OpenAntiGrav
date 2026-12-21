//! 2048's `zonefc09_Pixelated` and `_PixelatedRacification` surfaces
//! (`docs/formats/2048-material-params.md`, "The pixelated surfaces").

use oag_rcs::rcsmodel::psp2;

use super::zone_tags::{ZONE_COLOUR_ALPHA, ZONE_PIXEL_ALPHA};

/// The submesh material's `Zone_Colour<k>` slot and authored colour, and the `colour.a` base
/// its vertices take with `k` added. A pixelated surface draws its `Zone_PixelatedTexture`
/// over `Zone_Background`; any other Zone material is its flat colour.
pub(super) fn zone_slot(
    decoded: &psp2::Model,
    submesh: &psp2::SubMesh,
) -> (Option<(u8, [f32; 3])>, f32) {
    let material = submesh.material.and_then(|m| decoded.materials.get(m));
    let tag =
        if material.is_some_and(|m| m.name.to_ascii_lowercase().contains("zonefc09_pixelated")) {
            ZONE_PIXEL_ALPHA
        } else {
            ZONE_COLOUR_ALPHA
        };
    (material.and_then(|m| m.zone_colour_slot()), tag)
}
