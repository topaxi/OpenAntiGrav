//! Stands in for `svg.rs` on the console targets (`psp`, `horizon`), which link no SVG
//! renderer: no [`VectorIcon`] can be made, so there is never one to draw.

use std::convert::Infallible;

use crate::sprite::Sheet;

/// A vector icon, of which these targets have none.
#[derive(Debug, Clone)]
pub struct VectorIcon {
    /// The sheet key its raster would be stored under.
    pub src: String,
    never: Infallible,
}

impl VectorIcon {
    /// Refuses every document.
    ///
    /// # Errors
    ///
    /// Always.
    pub fn parse(_src: String, _bytes: &[u8]) -> Result<Self, String> {
        Err("SVG is not read by this build".into())
    }

    /// Unreachable: there is no value to ask.
    #[must_use]
    pub fn size(&self) -> [f32; 2] {
        match self.never {}
    }

    /// Unreachable: there is no value to draw.
    #[must_use]
    pub fn rasterise(&self, _width: u32, _height: u32) -> Option<Vec<u8>> {
        match self.never {}
    }
}

/// `base` as it is: there is no icon to put in it.
#[must_use]
pub fn place(
    base: &Sheet,
    _layout: &crate::Layout,
    _art: &oag_title::HudArt,
    _icons: &[VectorIcon],
    _pixels_per_unit: f32,
    _report: &mut Vec<String>,
) -> Sheet {
    base.clone()
}
