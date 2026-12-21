//! The glyph a raised tile's cells carry: the icon writer (`0x81072702`)
//! shifts each of the button's cells onto a crop of `canvasTexture.gxt`, so the
//! mode's mark, the season emblem or nothing lies on the face. It is
//! [`super::canvas_cells::card_shifts`]'s writer kept to the shape's cells
//! (`docs/ghidra/functions/vita-2048-eu-v104/campaign-map-projection.md`, "The
//! button's shape").

use oag_title::canvas_shape::{CanvasArt, CanvasIcon, CanvasShape, HEXAGON, TierGlyph, TierMedal};

use super::campaign_map::EventIcon;
use super::canvas_camera::{Camera, TILE_HEIGHT};
use super::canvas_cells::{self, Card, Picture};

/// How many crops a shape can show.
#[must_use]
pub fn arts(shape: &CanvasShape) -> usize {
    match shape.icon.map(|icon| icon.art) {
        None => 0,
        Some(CanvasArt::Fixed(_)) => 1,
        Some(CanvasArt::ByKind(crops)) => crops.len(),
    }
}

/// Which of a shape's crops an event of `kind` shows.
#[must_use]
pub fn art_of(shape: &CanvasShape, kind: EventIcon) -> Option<usize> {
    Some(match shape.icon?.art {
        CanvasArt::Fixed(_) => 0,
        CanvasArt::ByKind(_) => match kind {
            EventIcon::Race => 0,
            EventIcon::SpeedLap => 1,
            EventIcon::Zone => 2,
            EventIcon::Elimination => 3,
        },
    })
}

/// The shape's cells at `first` the writer shifts for crop `art`, each with its
/// shift.
fn shifts(shape: &CanvasShape, art: usize, first: (i32, i32)) -> Vec<((i32, i32), [f32; 2])> {
    let Some(icon) = shape.icon else {
        return Vec::new();
    };
    let origin = match icon.art {
        CanvasArt::Fixed(origin) => origin,
        CanvasArt::ByKind(crops) => crops[art.min(crops.len() - 1)],
    };
    let block = Card {
        name: String::new(),
        cell: (first.0 + i32::from(icon.first_column), first.1),
        size: (u32::from(icon.size.0), u32::from(icon.size.1)),
        origin: (origin[0], origin[1]),
        linked_event: None,
    };
    let owned: Vec<(i32, i32)> = shape.cells_at(first).collect();
    canvas_cells::card_shifts(&block)
        .into_iter()
        .filter(|(cell, _)| owned.contains(cell))
        .collect()
}

/// The sheet key of a shape's glyph. Not a path: nothing on a disc has it.
#[must_use]
pub fn name(shape: &CanvasShape, art: usize) -> String {
    format!("oag:2048-canvas-glyph-{}-{art}", shape.name)
}

/// The glyph's picture, or `None` when the crop is clear or outside the atlas.
#[must_use]
pub fn bake(
    atlas: &[u8],
    width: u32,
    height: u32,
    shape: &CanvasShape,
    art: usize,
) -> Option<Picture> {
    let cell = canvas_cells::block_cell();
    let (size, rgba) =
        canvas_cells::bake_glyph_block(atlas, width, height, cell, &shifts(shape, art, cell))?;
    rgba.as_chunks::<4>()
        .0
        .iter()
        .any(|pixel| pixel[3] > 0)
        .then(|| Picture {
            name: name(shape, art),
            size,
            rgba,
        })
}

/// The hexagon whose block shows the fixed crop at `origin`: a tier node's button.
#[must_use]
pub fn tier_shape(origin: [f32; 2]) -> CanvasShape {
    CanvasShape {
        name: "tier",
        cells: HEXAGON.cells,
        ring: HEXAGON.ring,
        centre: HEXAGON.centre,
        wave_radius: HEXAGON.wave_radius,
        icon: HEXAGON.icon.map(|icon| CanvasIcon {
            art: CanvasArt::Fixed(origin),
            ..icon
        }),
    }
}

/// The sheet key of a tier node's glyph.
#[must_use]
pub fn tier_name(glyph: TierGlyph) -> String {
    format!("oag:2048-canvas-glyph-tier-{}", glyph as u8)
}

/// The sheet key of a medalled node's hexagon.
#[must_use]
pub fn medal_name(medal: TierMedal) -> String {
    format!("oag:2048-canvas-glyph-medal-{}-{}", medal.grade, medal.rung)
}

/// Where the glyph of the event at `first` goes, on its raised face: the top
/// left corner in the camera's pixels and the picture's size.
#[must_use]
pub fn place(
    camera: &Camera,
    shape: &CanvasShape,
    art: usize,
    first: (i32, i32),
) -> Option<((f32, f32), (u32, u32))> {
    let cells = shifts(shape, art, first);
    if cells.is_empty() {
        return None;
    }
    let (at, size) = canvas_cells::block_place(camera, first, &cells);
    // The camera is orthographic, so raising a ground picture is a shift.
    let ground = camera.project([0.0, 0.0, 0.0]);
    let raised = camera.project([0.0, 0.0, TILE_HEIGHT]);
    Some((
        (at.0 + raised.0 - ground.0, at.1 + raised.1 - ground.1),
        size,
    ))
}
