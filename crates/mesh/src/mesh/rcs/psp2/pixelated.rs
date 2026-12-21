//! 2048's `zonefc09_Pixelated` and `_PixelatedRacification` surfaces
//! (`docs/formats/2048-material-params.md`, "The pixelated surfaces").

use oag_rcs::rcsmodel::psp2;

/// Whether `material` draws its `Zone_PixelatedTexture` over `Zone_Background`, taking
/// `Zone_Colour1` (`Pixelated`) or `Zone_Colour7` (`PixelatedRacification`).
pub(super) fn is_surface(material: Option<&psp2::material::Material>) -> bool {
    material.is_some_and(|m| m.name.to_ascii_lowercase().contains("zonefc09_pixelated"))
}
