//! `[launcher] style = "proto-b"`: a placeholder until it is designed.

use oag_hud::sprite::{DecodedImage, Sheet};
use oag_ui::frontend::Draw;

use super::{Layout, View, stub};

pub(super) fn layout(view: &View) -> Layout {
    stub::layout(view)
}

pub(super) fn draw(view: &View, layout: &Layout, sheet: &Sheet) -> Vec<Draw> {
    stub::draw("PROTO-B", view, layout, sheet)
}

pub(super) fn artwork() -> Vec<DecodedImage> {
    Vec::new()
}
