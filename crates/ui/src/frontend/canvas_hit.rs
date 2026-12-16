//! Where a button's cells are on screen: the point test, the box and the
//! outline. The original picks a cell by unprojecting the touch onto the plane
//! [`PICK_HEIGHT`] up (`Canvas3D_PickCellAtTouch` `0x810715d2`) and asks each
//! button whether it owns it (`CanvasButton_OwnsCell` `0x813c5134`).

use std::collections::BTreeSet;

use oag_title::canvas_shape::CanvasShape;

use super::canvas_camera::{Camera, TILE_HEIGHT};
use super::canvas_cells;
use super::canvas_lattice::{CELL_DX, CELL_DY, CORNERS_DOWN, CORNERS_UP};

/// The height of the plane a touch is read on.
const PICK_HEIGHT: f32 = 0.5;
/// How thick the outline cursor's edges are, in viewport pixels.
const EDGE: f32 = 3.0;

/// The corners of `cell`'s triangle, on screen, at height `z`.
fn corners(camera: &Camera, cell: (i32, i32), z: f32) -> [(f32, f32); 3] {
    let corners = if canvas_cells::is_up(cell) {
        &CORNERS_UP
    } else {
        &CORNERS_DOWN
    };
    let centre = (cell.0 as f32 * CELL_DX, cell.1 as f32 * CELL_DY);
    corners.map(|corner| camera.project([centre.0 + corner[0], centre.1 + corner[1], z]))
}

/// Whether `at` (viewport pixels) is on one of `cells`.
pub(super) fn holds(
    camera: &Camera,
    cells: impl Iterator<Item = (i32, i32)>,
    at: (f32, f32),
) -> bool {
    let mut cells = cells;
    cells.any(|cell| {
        let p = corners(camera, cell, PICK_HEIGHT);
        let side =
            |a: (f32, f32), b: (f32, f32)| (b.0 - a.0) * (at.1 - a.1) - (b.1 - a.1) * (at.0 - a.0);
        let signs = [side(p[0], p[1]), side(p[1], p[2]), side(p[2], p[0])];
        signs.iter().all(|&s| s >= 0.0) || signs.iter().all(|&s| s <= 0.0)
    })
}

/// The box of a button's top face, `[x, y, width, height]` in viewport pixels.
pub(super) fn face(camera: &Camera, shape: &CanvasShape, first: (i32, i32)) -> [f32; 4] {
    let (mut low, mut high) = (
        (f32::INFINITY, f32::INFINITY),
        (f32::NEG_INFINITY, f32::NEG_INFINITY),
    );
    for cell in shape.cells_at(first) {
        for at in corners(camera, cell, TILE_HEIGHT) {
            low = (low.0.min(at.0), low.1.min(at.1));
            high = (high.0.max(at.0), high.1.max(at.1));
        }
    }
    [low.0, low.1, high.0 - low.0, high.1 - low.1]
}

/// The lattice point at a button's centre ([`CanvasShape::centre`]), at the
/// tile's height.
pub(super) fn centre(shape: &CanvasShape, first: (i32, i32)) -> [f32; 3] {
    [
        (first.0 as f32 + shape.centre.0) * CELL_DX,
        (first.1 as f32 + shape.centre.1) * CELL_DY,
        TILE_HEIGHT,
    ]
}

/// The outline of a button's top face as a band of triangles: the edges only
/// one of its cells has. Positions are scaled by `scale`.
pub(super) fn outline(
    camera: &Camera,
    shape: &CanvasShape,
    first: (i32, i32),
    scale: (f32, f32),
) -> Vec<[[f32; 2]; 3]> {
    // An edge by its two ends in half columns and half rows, so two cells
    // that share it name it alike.
    let key = |cell: (i32, i32), corner: [f32; 2]| {
        (
            cell.0 + (corner[0] * 2.0).round() as i32,
            cell.1 * 2 + (corner[1] / (CELL_DY / 2.0)).round() as i32,
        )
    };
    let mut edges = BTreeSet::new();
    let mut shared = BTreeSet::new();
    for cell in shape.cells_at(first) {
        let lattice = if canvas_cells::is_up(cell) {
            &CORNERS_UP
        } else {
            &CORNERS_DOWN
        };
        for side in 0..3 {
            let (a, b) = (key(cell, lattice[side]), key(cell, lattice[(side + 1) % 3]));
            let edge = (a.min(b), a.max(b));
            if !edges.insert(edge) {
                shared.insert(edge);
            }
        }
    }
    let point = |end: (i32, i32)| {
        camera.project([
            end.0 as f32 * CELL_DX,
            end.1 as f32 * CELL_DY / 2.0,
            TILE_HEIGHT,
        ])
    };
    let mut out = Vec::new();
    for &(a, b) in edges.difference(&shared) {
        let (a, b) = (point(a), point(b));
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let length = (dx * dx + dy * dy).sqrt().max(1e-3);
        let (nx, ny) = (-dy / length * EDGE / 2.0, dx / length * EDGE / 2.0);
        let quad = [
            (a.0 + nx, a.1 + ny),
            (b.0 + nx, b.1 + ny),
            (b.0 - nx, b.1 - ny),
            (a.0 - nx, a.1 - ny),
        ];
        let quad = quad.map(|(x, y)| [x * scale.0, y * scale.1]);
        out.push([quad[0], quad[1], quad[2]]);
        out.push([quad[0], quad[2], quad[3]]);
    }
    out
}
