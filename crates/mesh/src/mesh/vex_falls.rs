//! A `.vex` circuit's waterfall sheets, taken out of the track model for the falls pass
//! (`oag_fx_render::falls`) under `enhanced` water.
//!
//! The geometry, texture coordinates, vertex colour, alpha and scroll rate are the disc's.
//! A narrow fall with no opaque body stays in the model and the pass adds to it; over a
//! body, its blended sheets leave the model and the pass alone draws them. A wide fall keeps
//! the circuit's own draws and the pass lays over them. Where a fall meets a water surface
//! the pass also gets a flat apron at the water's height for the foam at its foot. A wide
//! fall that meets none gets a fine mesh of its own that moves ([`live`]), and a narrow
//! ribbon that meets none is replaced by a round jet ([`pipe`]).

pub mod live;
pub mod pipe;
pub mod shape;

use std::collections::BTreeMap;
use std::sync::Arc;

use super::{DepthPoint, DrawCall, Model, ModelTexture, vex_water};
use crate::pvs::DrawSections;

/// One vertex of a sheet or of an apron.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct FallVertex {
    pub position: [f32; 3],
    pub colour: [f32; 4],
    pub texcoord: [f32; 2],
    /// The authored scroll of `texcoord`, texture units a second.
    pub flow: [f32; 2],
    /// World units below the fall's lip and above its foot. On an apron, `x` is the distance
    /// from the fall's axis over the apron's radius and `y` the angle in turns.
    pub span: [f32; 2],
    /// `0` a sheet the pass draws alone, `1` over an opaque body, `4` an additive sheet, `2`
    /// an apron on the water, `3` the foam standing round a fall's foot, `5` mist; then
    /// [`live::SHEET`], [`live::DROP`], [`live::PUFF`] and [`pipe::TUBE`].
    pub kind: f32,
    /// The mean brightness of the sheet's texture, which the layers read their contrast from.
    pub mean: f32,
    /// `-1` a sheet the circuit still draws, `1` a fall too wide to be a plume, else `0`.
    pub style: f32,
    /// The smooth normal of the sheet here ([`shape::frame`]).
    pub normal: [f32; 3],
    /// Across the fall from its middle, the fall's half width at this height, and the authored
    /// scroll as world units a second.
    pub frame: [f32; 3],
    /// The horizontal direction across the water.
    pub axis: [f32; 2],
    /// The distance in to the sheet's own outline from either side, at this height.
    pub edges: [f32; 2],
}

/// A run of triangles sharing one texture.
#[derive(Debug, Clone)]
pub struct Sheet {
    pub range: std::ops::Range<u32>,
    pub texture: Arc<ModelTexture>,
    pub centre: [f32; 3],
    /// The sheet's box, which the view culls it by.
    pub min: [f32; 3],
    pub max: [f32; 3],
    /// The visibility sections it draws in ([`Falls::adopt_sections`]).
    pub sections: u64,
    /// Its authored draw's place in the blended list's order.
    pub layer: u32,
    pub depth_point: Option<DepthPoint>,
    /// The rocks standing through it, in its own plane.
    pub rocks: [shape::Rock; shape::ROCKS],
    /// The model draws it came from: list and place in it.
    sources: Vec<(List, usize)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum List {
    Opaque,
    AlphaTested,
    Transparent,
}

impl PartialEq for Sheet {
    fn eq(&self, other: &Self) -> bool {
        self.range == other.range
            && self.centre == other.centre
            && self.sections == other.sections
            && self.sources == other.sources
            && Arc::ptr_eq(&self.texture, &other.texture)
    }
}

/// The falls of one circuit.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Falls {
    pub vertices: Vec<FallVertex>,
    pub indices: Vec<u32>,
    pub sheets: Vec<Sheet>,
    /// The places the draws that left had in the model's alpha-tested, transparent and opaque
    /// lists.
    removed: [Vec<usize>; 3],
    /// The places, in the model's blended list, of the draws that stayed: the pass lies over
    /// them.
    pub lies_over: Vec<usize>,
}

impl Falls {
    /// Follows the draws out of `sections`, which is index-parallel to the model's lists:
    /// each sheet takes its draws' sections, and the entries of the draws that left go too.
    pub fn adopt_sections(&mut self, sections: &mut DrawSections) {
        for sheet in &mut self.sheets {
            sheet.sections = sheet.sources.iter().fold(0, |mask, &(list, at)| {
                let list = match list {
                    List::Opaque => &sections.opaque,
                    List::AlphaTested => &sections.alpha_tested,
                    List::Transparent => &sections.transparent,
                };
                mask | list.get(at).copied().unwrap_or(crate::pvs::ALWAYS)
            });
        }
        let [alpha_tested, transparent, opaque] = &self.removed;
        for (list, removed) in [
            (&mut sections.alpha_tested, alpha_tested),
            (&mut sections.transparent, transparent),
            (&mut sections.opaque, opaque),
        ] {
            let mut at = 0;
            list.retain(|_| {
                let keep = removed.binary_search(&at).is_err();
                at += 1;
                keep
            });
        }
    }
}

/// How far the apron reaches beyond the fall's own footprint, as a share of its radius, and
/// the largest it is drawn.
const APRON_SPREAD: f32 = 1.9;
const APRON_LARGEST: f32 = 60.0;
const APRON_SIDES: u32 = 32;
const MIST_PUFFS: u32 = 14;
const HEAP_PUFFS: u32 = 12;

fn named(label: &str, names: &[&str]) -> bool {
    let file = label.rsplit(['\\', '/']).next().unwrap_or(label);
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    names.iter().any(|name| stem.eq_ignore_ascii_case(name))
}

/// One authored draw, waiting for the fall it belongs to.
struct Part {
    draw: DrawCall,
    source: (List, usize),
    body: bool,
    /// Index into the columns.
    column: usize,
}

/// The footprint a fall is still a plume at, in world units; wider is a wall, whose foot is
/// not looked for on the water. Chosen between Fort Gale's columns and Blue Ridge's wall.
const PLUME_WIDEST: f32 = 90.0;

/// A connected fall: overlapping footprints seen from above.
#[derive(Clone, Copy)]
struct Column {
    min: [f32; 3],
    max: [f32; 3],
    texture: usize,
}

impl Column {
    /// The footprint's longer side.
    fn widest(&self) -> f32 {
        (self.max[0] - self.min[0]).max(self.max[2] - self.min[2])
    }

    /// Whether the footprint is a plume's and not a wide wall's: a ring of foam round a wall
    /// draws an ellipse in the air beside it.
    fn round(&self) -> bool {
        let width = [0, 2].map(|axis| self.max[axis] - self.min[axis]);
        width[0].max(width[1]) < 2.0 * width[0].min(width[1])
    }
}

impl Column {
    fn touches(&self, other: &Column) -> bool {
        [0, 2]
            .iter()
            .all(|&a| self.min[a] <= other.max[a] + 1.0 && other.min[a] <= self.max[a] + 1.0)
    }

    fn join(&mut self, other: &Column) {
        for a in 0..3 {
            self.min[a] = self.min[a].min(other.min[a]);
            self.max[a] = self.max[a].max(other.max[a]);
        }
    }
}

/// Takes the draws of `model` binding one of `names` as falls. `None` where there is none.
///
/// Call after anything that reads the whole circuit (the planar reflection): blended sheets
/// may be removed from `model`.
pub fn take(model: &mut Model, names: &[&str]) -> Option<Falls> {
    let wanted: Vec<bool> = model
        .textures
        .iter()
        .map(|t| t.as_ref().is_some_and(|t| named(&t.label, names)))
        .collect();
    take_where(model, |d| {
        d.texture.is_some_and(|t| wanted.get(t) == Some(&true))
    })
}

/// [`take`], over the draws `is_fall` names.
pub fn take_where(model: &mut Model, is_fall: impl Fn(&DrawCall) -> bool) -> Option<Falls> {
    // The pass reads plain texels: a draw whose texture has none stays the circuit's.
    let readable: Vec<bool> = model
        .textures
        .iter()
        .map(|t| t.as_deref().is_some_and(|t| base_level(t).is_some()))
        .collect();
    // Nor can it shade a draw that reaches past the model or holds a position that is no
    // number.
    let sound = |d: &DrawCall| {
        let range = d.range.start as usize..d.range.end as usize;
        model.indices.get(range).is_some_and(|indices| {
            !indices.is_empty()
                && indices.iter().all(|&i| {
                    model
                        .vertices
                        .get(i as usize)
                        .is_some_and(|v| v.position.iter().all(|p| p.is_finite()))
                })
        })
    };
    let is_fall = |d: &DrawCall| {
        d.texture.is_some_and(|t| readable.get(t) == Some(&true)) && sound(d) && is_fall(d)
    };
    let mut taken: Vec<(DrawCall, bool, (List, usize))> = model
        .draws
        .iter()
        .enumerate()
        .filter(|(_, d)| is_fall(d))
        .map(|(at, d)| (d.clone(), true, (List::Opaque, at)))
        .collect();
    for (list, kind) in [
        (&model.alpha_tested_draws, List::AlphaTested),
        (&model.transparent_draws, List::Transparent),
    ] {
        taken.extend(
            list.iter()
                .enumerate()
                .filter(|(_, d)| is_fall(d))
                .map(|(at, d)| (d.clone(), false, (kind, at))),
        );
    }
    if taken.is_empty() {
        return None;
    }

    let mut columns: Vec<Column> = Vec::new();
    let mut parts = Vec::new();
    for (draw, body, source) in taken {
        let mut min = [f32::MAX; 3];
        let mut max = [f32::MIN; 3];
        for &i in &model.indices[draw.range.start as usize..draw.range.end as usize] {
            let p = model.vertices[i as usize].position;
            for a in 0..3 {
                min[a] = min[a].min(p[a]);
                max[a] = max[a].max(p[a]);
            }
        }
        let mut column = Column {
            min,
            max,
            texture: draw.texture.unwrap_or(0),
        };
        let mut index = columns.len();
        // Every column the new footprint reaches is one fall with it.
        for i in (0..columns.len()).rev() {
            if columns[i].touches(&column) {
                column.join(&columns[i]);
                columns[i].min = [f32::MAX; 3];
                columns[i].max = [f32::MIN; 3];
                for part in &mut parts {
                    let part: &mut Part = part;
                    if part.column == i {
                        part.column = index;
                    }
                }
                index = columns.len();
            }
        }
        columns.push(column);
        parts.push(Part {
            draw,
            source,
            body,
            column: index,
        });
    }

    // A narrow fall with no opaque body keeps the circuit's own draw, and the pass only adds
    // to it.
    let laid: Vec<bool> = columns
        .iter()
        .enumerate()
        .map(|(index, column)| {
            column.widest() < PLUME_WIDEST && !parts.iter().any(|p| p.column == index && p.body)
        })
        .collect();
    // A jet out of a pipe runs into no water and has a body: its ribbons leave the model and
    // a round tube of our own takes their place.
    let piped: Vec<bool> = columns
        .iter()
        .enumerate()
        .map(|(index, column)| {
            column.widest() < PLUME_WIDEST
                && water_under(model, column)
                    .is_none_or(|water| column.min[1] >= water + 2.0 || column.max[1] <= water)
                && parts.iter().any(|p| p.column == index && p.body)
                // A ribbon no jet can be built along keeps the circuit's draw.
                && parts
                    .iter()
                    .filter(|p| p.column == index && p.body)
                    .all(|p| {
                        let range = p.draw.range.start as usize..p.draw.range.end as usize;
                        pipe::buildable(model, &model.indices[range])
                    })
        })
        .collect();
    let mut removed: [Vec<usize>; 3] = Default::default();
    // A wall keeps the circuit's own draw too: the live sheet lies over its picture.
    for part in parts.iter().filter(|p| {
        piped[p.column] || !p.body && !laid[p.column] && columns[p.column].widest() < PLUME_WIDEST
    }) {
        match part.source {
            (List::AlphaTested, at) => removed[0].push(at),
            (List::Transparent, at) => removed[1].push(at),
            (List::Opaque, at) => removed[2].push(at),
        }
    }
    for gone in &mut removed {
        gone.sort_unstable();
    }
    for (list, gone) in [
        (&mut model.alpha_tested_draws, &removed[0]),
        (&mut model.transparent_draws, &removed[1]),
        (&mut model.draws, &removed[2]),
    ] {
        let mut at = 0;
        list.retain(|_| {
            let keep = gone.binary_search(&at).is_err();
            at += 1;
            keep
        });
    }
    let lies_over = parts
        .iter()
        .filter_map(|part| match part.source {
            (List::Transparent, at) => {
                let before = removed[1].partition_point(|&gone| gone < at);
                (removed[1].get(before) != Some(&at)).then_some(at - before)
            }
            _ => None,
        })
        .collect();
    let mut falls = Falls {
        removed,
        lies_over,
        ..Falls::default()
    };
    for part in &parts {
        let mean = part
            .draw
            .texture
            .and_then(|t| model.textures[t].as_deref())
            .map_or(0.5, mean_brightness);
        let column = columns[part.column];
        if piped[part.column] {
            // The body alone: a blended sheet on the same ribbons would stand a second tube
            // on the first.
            if let Some(texture) = part
                .draw
                .texture
                .filter(|_| part.body)
                .and_then(|t| model.textures[t].clone())
            {
                let range = part.draw.range.start as usize..part.draw.range.end as usize;
                let start = falls.indices.len() as u32;
                pipe::jets(&mut falls, model, &model.indices[range], mean);
                // The spray flies past the authored box.
                falls.sheets.push(Sheet {
                    rocks: Default::default(),
                    range: start..falls.indices.len() as u32,
                    texture,
                    centre: std::array::from_fn(|a| (column.min[a] + column.max[a]) * 0.5),
                    min: column.min.map(|v| v - 20.0),
                    max: column.max.map(|v| v + 20.0),
                    sections: crate::pvs::ALWAYS,
                    layer: part.draw.layer,
                    depth_point: part.draw.depth_point,
                    sources: vec![part.source],
                });
            }
            continue;
        }
        // Only a plume lands on the water: a wall runs on below it, out of sight.
        let water = water_under(model, &column).filter(|_| column.widest() < PLUME_WIDEST);
        let foot = foot_of(&column, water);
        let start = falls.indices.len() as u32;
        let first = falls.vertices.len();
        let mut remap = BTreeMap::new();
        let mut centre = [0.0f32; 3];
        let indices = &model.indices[part.draw.range.start as usize..part.draw.range.end as usize];
        for &i in indices {
            let index = *remap.entry(i).or_insert_with(|| {
                let v = &model.vertices[i as usize];
                let flow = rate_of(model, v.anim).unwrap_or([0.0; 2]);
                falls.vertices.push(FallVertex {
                    position: v.position,
                    colour: v.colour,
                    texcoord: v.texcoord,
                    flow,
                    span: [column.max[1] - v.position[1], v.position[1] - foot],
                    kind: if part.body {
                        1.0
                    } else if part.draw.blend == Some(oag_vex::vex::BlendClass::Additive) {
                        4.0
                    } else {
                        0.0
                    },
                    mean,
                    style: if laid[part.column] {
                        -1.0
                    } else {
                        f32::from(u8::from(column.widest() >= PLUME_WIDEST))
                    },
                    normal: [0.0; 3],
                    frame: [0.0; 3],
                    axis: [0.0; 2],
                    edges: [1e3; 2],
                });
                falls.vertices.len() as u32 - 1
            });
            falls.indices.push(index);
            let p = model.vertices[i as usize].position;
            for a in 0..3 {
                centre[a] += p[a] / indices.len() as f32;
            }
        }
        let Some(texture) = part.draw.texture.and_then(|t| model.textures[t].clone()) else {
            continue;
        };
        let (mut min, mut max) = ([f32::MAX; 3], [f32::MIN; 3]);
        for &i in &falls.indices[start as usize..] {
            let p = falls.vertices[i as usize].position;
            for a in 0..3 {
                min[a] = min[a].min(p[a]);
                max[a] = max[a].max(p[a]);
            }
        }
        let wall = (column.widest() >= PLUME_WIDEST).then(|| {
            let long = if column.max[0] - column.min[0] >= column.max[2] - column.min[2] {
                0
            } else {
                2
            };
            let axis = if long == 0 { [1.0, 0.0] } else { [0.0, 1.0] };
            let middle = (column.min[long] + column.max[long]) * 0.5;
            (axis, middle, (column.max[long] - column.min[long]) * 0.5)
        });
        let indices_from = start as usize;
        let frames = shape::frame(
            &mut falls.vertices,
            first,
            &falls.indices[indices_from..],
            wall,
        );
        let rocks = if column.widest() >= PLUME_WIDEST {
            shape::rocks(model, &frames, column.max[1])
        } else {
            Default::default()
        };
        // A wall gets a mesh of its own, which moves; it runs on below any water.
        let (mut min, mut max) = (min, max);
        if column.widest() >= PLUME_WIDEST {
            live::wall(
                &mut falls,
                indices_from,
                &rocks,
                column.max[1],
                column.min[1] + 8.0,
            );
            // The mesh moves and what it throws flies past the authored box.
            min = min.map(|v| v - 20.0);
            max = max.map(|v| v + 20.0);
        }
        falls.sheets.push(Sheet {
            rocks,
            range: start..falls.indices.len() as u32,
            texture,
            centre,
            min,
            max,
            sections: crate::pvs::ALWAYS,
            layer: part.draw.layer,
            depth_point: part.draw.depth_point,
            sources: vec![part.source],
        });
    }
    for (index, column) in columns.iter().enumerate() {
        let wide = column.widest() >= PLUME_WIDEST;
        let water = water_under(model, column)
            .filter(|&water| !wide && column.min[1] < water + 2.0 && column.max[1] > water);
        if piped[index] {
            continue;
        }
        let own: Vec<&Part> = parts.iter().filter(|part| part.column == index).collect();
        apron(&mut falls, model, column, water, &own);
    }
    Some(falls)
}

/// The authored scroll of anim track `anim` (plus one), texture units a second.
fn rate_of(model: &Model, anim: u32) -> Option<[f32; 2]> {
    (anim as usize)
        .checked_sub(1)
        .and_then(|at| model.anim_tracks.get(at))
        .and_then(vex_water::steady_rate)
}

/// The water lying under `column`'s footprint.
fn water_under(model: &Model, column: &Column) -> Option<f32> {
    let points: Vec<[f32; 2]> = (0..9)
        .map(|i| {
            let share = |k: usize| (i / 3usize.pow(k as u32) % 3) as f32 * 0.5;
            let at = |axis: usize, k: usize| {
                column.min[axis] + (column.max[axis] - column.min[axis]) * share(k)
            };
            [at(0, 0), at(2, 1)]
        })
        .collect();
    vex_water::level_under(model, &points)
}

/// Where a fall's foam gathers: the water it runs into, else its own lower end.
fn foot_of(column: &Column, water: Option<f32>) -> f32 {
    match water {
        Some(water) if column.min[1] < water + 2.0 && column.max[1] > water => water,
        _ => column.min[1],
    }
}

/// The texture's base level as RGBA8.
fn base_level(texture: &ModelTexture) -> Option<&[u8]> {
    match &texture.texels {
        super::Texels::Rgba8(bytes) => Some(bytes),
        super::Texels::Chain(levels) | super::Texels::Authored(levels) => {
            levels.first().map(|level| &level[..])
        }
        _ => None,
    }
}

/// A texture's mean brightness, weighted by its alpha.
fn mean_brightness(texture: &ModelTexture) -> f32 {
    let base = base_level(texture).unwrap_or_default();
    let (mut sum, mut weight) = (0.0f64, 0.0f64);
    for &[r, g, b, a] in base.as_chunks::<4>().0 {
        let luma = 0.3 * f64::from(r) + 0.59 * f64::from(g) + 0.11 * f64::from(b);
        sum += luma * f64::from(a);
        weight += f64::from(a) * 255.0;
    }
    if weight > 0.0 {
        (sum / weight) as f32
    } else {
        0.5
    }
}

/// What gathers at `column`'s foot: mist rising off it, and where a plume runs into water, a
/// fan on the surface and a low ring of foam standing on it.
fn apron(falls: &mut Falls, model: &Model, column: &Column, water: Option<f32>, parts: &[&Part]) {
    let Some(texture) = model.textures.get(column.texture).cloned().flatten() else {
        return;
    };
    let mean = mean_brightness(&texture);
    // The footprint where the fall enters the water, not its whole extent: a sheet that
    // leans or widens higher up does not widen the foam.
    let foot = water.unwrap_or(column.min[1]);
    let near: Vec<[f32; 3]> = falls
        .vertices
        .iter()
        .filter(|v| {
            v.kind < 1.5
                && (v.position[1] - foot).abs() < 25.0
                && v.position[0] >= column.min[0] - 0.5
                && v.position[0] <= column.max[0] + 0.5
                && v.position[2] >= column.min[2] - 0.5
                && v.position[2] <= column.max[2] + 0.5
        })
        .map(|v| v.position)
        .collect();
    if near.is_empty() {
        return;
    }
    let mut min = [f32::MAX; 2];
    let mut max = [f32::MIN; 2];
    for p in &near {
        for (k, a) in [0, 2].into_iter().enumerate() {
            min[k] = min[k].min(p[a]);
            max[k] = max[k].max(p[a]);
        }
    }
    let middle = [(min[0] + max[0]) * 0.5, (min[1] + max[1]) * 0.5];
    let half = [(max[0] - min[0]) * 0.5 + 2.0, (max[1] - min[1]) * 0.5 + 2.0];
    let reach = |h: f32| (h * APRON_SPREAD).min(h + APRON_LARGEST).max(14.0);
    // The fan lies on any water a fall runs into; the standing ring only suits a round foot.
    let on_water = water.is_some();
    let ringed = on_water && column.round();
    let water = foot;
    let start = falls.indices.len() as u32;
    let vertex = |kind: f32, position: [f32; 3], span: [f32; 2]| FallVertex {
        position,
        colour: [1.0; 4],
        texcoord: [0.0; 2],
        flow: [0.0; 2],
        span,
        kind,
        mean,
        style: 0.0,
        normal: [0.0, 1.0, 0.0],
        frame: [0.0, 1.0, 30.0],
        axis: [1.0, 0.0],
        edges: [1e3; 2],
    };
    let on_ring = |radius: [f32; 2], turn: f32, y: f32| {
        let (sin, cos) = (turn * std::f32::consts::TAU).sin_cos();
        [middle[0] + cos * radius[0], y, middle[1] + sin * radius[1]]
    };
    let outer = [reach(half[0]), reach(half[1])];
    let low = [half[0] * 1.35, half[1] * 1.35];
    let high = [half[0] * 1.05, half[1] * 1.05];
    let height = (half[0].max(half[1]) * 0.55).clamp(7.0, 16.0);
    if on_water {
        // The fan.
        let base = falls.vertices.len() as u32;
        falls
            .vertices
            .push(vertex(2.0, [middle[0], water + 0.4, middle[1]], [0.0, 0.0]));
        for side in 0..=APRON_SIDES {
            let turn = side as f32 / APRON_SIDES as f32;
            falls
                .vertices
                .push(vertex(2.0, on_ring(outer, turn, water + 0.4), [1.0, turn]));
        }
        for side in 0..APRON_SIDES {
            falls
                .indices
                .extend([base, base + 1 + side, base + 2 + side]);
        }
    }
    if ringed {
        // The ring: wider at the water than at its top.
        let base = falls.vertices.len() as u32;
        for side in 0..=APRON_SIDES {
            let turn = side as f32 / APRON_SIDES as f32;
            falls
                .vertices
                .push(vertex(3.0, on_ring(low, turn, water), [0.0, turn]));
            falls.vertices.push(vertex(
                3.0,
                on_ring(high, turn, water + height),
                [1.0, turn],
            ));
        }
        for side in 0..APRON_SIDES {
            let a = base + side * 2;
            falls.indices.extend([a, a + 2, a + 1, a + 1, a + 2, a + 3]);
        }
    }
    // Mist: soft puffs that rise off the foot and turn to face the eye (kind 5). `position`
    // is the puff's home, `texcoord` its corner, `span` its radius and phase.
    let radius = half[0].min(half[1]).max(half[0].max(half[1]) * 0.15);
    let puff = (radius * 1.2).clamp(10.0, 20.0);
    let long = usize::from(half[1] > half[0]);
    let puffs = ((half[long] / 3.0) as u32).clamp(MIST_PUFFS, MIST_PUFFS * 3);
    for at in 0..puffs {
        let phase = (at as f32 * 0.618_034).fract();
        let turn = (at as f32 * 0.381_966 + 0.13).fract();
        // Evenly along the longer side, scattered about the shorter.
        let mut out = [(turn - 0.5) * half[0] * 1.4, (phase - 0.5) * half[1] * 1.4];
        out[long] = ((at as f32 + phase) / puffs as f32 * 2.0 - 1.0) * half[long];
        let home = [middle[0] + out[0], water, middle[1] + out[1]];
        let base = falls.vertices.len() as u32;
        for corner in [[-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0], [1.0, 1.0]] {
            let mut v = vertex(5.0, home, [puff * (0.7 + 0.6 * turn), phase]);
            v.texcoord = corner;
            falls.vertices.push(v);
        }
        falls.indices.extend([0, 1, 2, 2, 1, 3].map(|i| base + i));
    }
    // Over water, a low heap of tighter puffs where the plume itself comes down.
    for at in 0..if on_water { HEAP_PUFFS } else { 0 } {
        let phase = (at as f32 * 0.618_034 + 0.31).fract();
        let turn = at as f32 * 0.381_966;
        let (sin, cos) = (turn * std::f32::consts::TAU).sin_cos();
        let out = (at as f32 / HEAP_PUFFS as f32).sqrt();
        let home = [
            middle[0] + cos * half[0] * out,
            water,
            middle[1] + sin * half[1] * out,
        ];
        let base = falls.vertices.len() as u32;
        for corner in [[-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0], [1.0, 1.0]] {
            let mut v = vertex(5.0, home, [puff * (0.6 + 0.35 * phase), phase]);
            v.texcoord = corner;
            v.style = 1.0;
            falls.vertices.push(v);
        }
        falls.indices.extend([0, 1, 2, 2, 1, 3].map(|i| base + i));
    }
    falls.sheets.push(Sheet {
        rocks: Default::default(),
        range: start..falls.indices.len() as u32,
        texture,
        centre: [middle[0], water, middle[1]],
        min: [middle[0] - outer[0], water, middle[1] - outer[1]],
        max: [
            middle[0] + outer[0],
            water + height + puff * 2.0,
            middle[1] + outer[1],
        ],
        sections: crate::pvs::ALWAYS,
        layer: parts.first().map_or(0, |part| part.draw.layer),
        depth_point: parts.first().and_then(|part| part.draw.depth_point),
        sources: parts.iter().map(|part| part.source).collect(),
    });
}

#[cfg(test)]
mod tests;
