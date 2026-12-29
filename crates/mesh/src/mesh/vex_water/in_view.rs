//! Whether any pixel of `enhanced` water can show in a view, so the planar mirror is drawn only
//! then (`docs/rendering/water.md`, "The mirror is drawn only where water shows").
//!
//! A water draw passes the main view's own test ([`visible`]: visibility sections, chunks and
//! the draw's sphere), and one of its boxes must then reach the view. The boxes are the
//! water triangles' own, grouped on a grid, so a sea sheet across a kilometre is not one sphere
//! that holds the whole circuit. A draw whose vertices move after load (animated node, the
//! Quake's lift) has no box and is judged by the main view's test alone. No distance and no
//! occlusion is tested, so the answer is never "no" for a pixel that shows.

use super::{Model, is_water_vertex};
use crate::mesh::{DrawCall, unpack_quake};
use crate::pvs::{ChunkSet, DrawSections, VisibleSet, box_outside_view, visible};
use oag_core::math::frustum::Frustum;
use oag_core::math::{Mat4, Vec3};

/// The side of the grid cell a box covers, in units, on `x` and `z`.
const CELL: f32 = 128.0;

/// How much wider than the view the boxes are tested: a jittered frame samples up to half a
/// pixel outside the unjittered frustum, and this is more than a pixel at any window width.
const MARGIN: f32 = 0.99;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Aabb {
    min: [f32; 3],
    max: [f32; 3],
}

impl Aabb {
    const EMPTY: Self = Self {
        min: [f32::INFINITY; 3],
        max: [f32::NEG_INFINITY; 3],
    };

    fn add(&mut self, p: [f32; 3]) {
        for (k, v) in p.into_iter().enumerate() {
            self.min[k] = self.min[k].min(v);
            self.max[k] = self.max[k].max(v);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum List {
    Opaque,
    AlphaTested,
    Transparent,
}

#[derive(Debug, Clone)]
struct WaterDraw {
    list: List,
    index: usize,
    /// Empty where the draw moves after load, so no load-time box holds it.
    boxes: Vec<Aabb>,
}

/// A model's water draws and where their triangles lie, made once at load.
#[derive(Debug, Clone, Default)]
pub struct WaterBounds {
    draws: Vec<WaterDraw>,
}

fn list_of(model: &Model, list: List) -> &[DrawCall] {
    match list {
        List::Opaque => &model.draws,
        List::AlphaTested => &model.alpha_tested_draws,
        List::Transparent => &model.transparent_draws,
    }
}

fn boxes_of(model: &Model, draw: &DrawCall) -> Option<Vec<Aabb>> {
    let indices = &model.indices[draw.range.start as usize..draw.range.end as usize];
    let mut cells = std::collections::BTreeMap::<(i32, i32), Aabb>::new();
    let mut wet = false;
    let mut moves = draw.moving;
    for tri in indices.as_chunks::<3>().0 {
        let v = tri.map(|i| &model.vertices[i as usize]);
        if !v.iter().any(|v| is_water_vertex(model, v)) {
            continue;
        }
        wet = true;
        moves |= v.iter().any(|v| unpack_quake(v.quake).0);
        let centre: [f32; 3] =
            std::array::from_fn(|k| v.iter().map(|v| v.position[k]).sum::<f32>() / 3.0);
        let key = (
            (centre[0] / CELL).floor() as i32,
            (centre[2] / CELL).floor() as i32,
        );
        let cell = cells.entry(key).or_insert(Aabb::EMPTY);
        v.iter().for_each(|v| cell.add(v.position));
    }
    wet.then(|| {
        if moves {
            Vec::new()
        } else {
            cells.into_values().collect()
        }
    })
}

impl WaterBounds {
    /// The water draws of `model`, which [`Self::in_view`] must be asked about with the same
    /// draw lists.
    #[must_use]
    pub fn of(model: &Model) -> Self {
        let draws = [List::Opaque, List::AlphaTested, List::Transparent]
            .into_iter()
            .flat_map(|list| {
                list_of(model, list)
                    .iter()
                    .enumerate()
                    .filter_map(move |(index, draw)| {
                        Some(WaterDraw {
                            list,
                            index,
                            boxes: boxes_of(model, draw)?,
                        })
                    })
            })
            .collect();
        Self { draws }
    }

    /// Whether a pixel of this water can show in the view: `sections`, `set`, `chunks` and
    /// `frustum` are what the main view culls `model` by, and `view_projection` its
    /// unjittered matrix.
    #[must_use]
    pub fn in_view(
        &self,
        model: &Model,
        sections: Option<&DrawSections>,
        set: Option<&VisibleSet>,
        chunks: Option<&ChunkSet>,
        frustum: Option<&Frustum>,
        view_projection: Mat4,
    ) -> bool {
        let widened = Mat4::from_scale(Vec3::new(MARGIN, MARGIN, 1.0)) * view_projection;
        self.draws.iter().any(|water| {
            let Some(draw) = list_of(model, water.list).get(water.index) else {
                return true;
            };
            let masks = sections.map_or(&[][..], |s| match water.list {
                List::Opaque => &s.opaque,
                List::AlphaTested => &s.alpha_tested,
                List::Transparent => &s.transparent,
            });
            visible(
                draw,
                DrawSections::at(masks, water.index),
                set,
                chunks,
                frustum,
            ) && (water.boxes.is_empty()
                || water
                    .boxes
                    .iter()
                    .any(|b| !box_outside_view(&widened, b.min, b.max)))
        })
    }
}

#[cfg(test)]
mod tests;
