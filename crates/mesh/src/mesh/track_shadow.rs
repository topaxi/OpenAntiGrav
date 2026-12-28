//! A circuit's own shadows, laid into its solid scenery's vertex colours when it loads.
//!
//! The original marks the pixels inside each hull's shadow volume in the stencil and then
//! multiplies them down with one full-screen quad (`oag_vex::track_shadow`). Nothing here moves,
//! so the same volumes are cut out of the triangles they cover once, and the inside pieces'
//! colours are multiplied instead: no draw, no blend and no shader work is added. What is
//! darkened is what the original has drawn by the time of that quad and has stencilled with the
//! plain scene's value: the draws in [`vex::LAYER_SCENE`] and below that carry no glow of their
//! own.
//!
//! Two things differ from the quad: fog is laid over the darkened colour, where the quad darkens
//! the fogged pixel, and a craft flying through a shadow is not darkened.

use oag_vex::shadow_occluder::Occluder;
use oag_vex::track_shadow::{NEAR_BIAS, REACH, TrackShadow};
use oag_vex::vex;

use super::draw_call::Look;
use super::{Bounds, DrawCall, GpuVertex, Model, glow, material};

/// A plane, positive on the side that is kept.
type Plane = ([f32; 3], f32);

/// A corner the cut can split: its place, and whatever else is mixed along an edge.
pub trait Corner: Copy {
    fn position(&self) -> [f32; 3];
    /// The corner `t` of the way from `a` to `b`.
    fn between(a: &Self, b: &Self, t: f32) -> Self;
}

impl Corner for [f32; 3] {
    fn position(&self) -> [f32; 3] {
        *self
    }

    fn between(a: &Self, b: &Self, t: f32) -> Self {
        std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
    }
}

/// What varies over a triangle is mixed, and what a whole batch shares is `a`'s.
impl Corner for GpuVertex {
    fn position(&self) -> [f32; 3] {
        self.position
    }

    fn between(a: &Self, b: &Self, t: f32) -> Self {
        fn mix<const N: usize>(a: [f32; N], b: [f32; N], t: f32) -> [f32; N] {
            std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
        }
        GpuVertex {
            position: mix(a.position, b.position, t),
            normal: mix(a.normal, b.normal, t),
            colour: mix(a.colour, b.colour, t),
            texcoord: mix(a.texcoord, b.texcoord, t),
            ..*a
        }
    }
}

/// Convex polygons, the lit ones and the dark ones, none overlapping.
struct Cuts<C> {
    lit: Vec<Vec<C>>,
    dark: Vec<Vec<C>>,
}

/// `whole` cut by every volume of `near` in turn, so a corner two hulls shadow is dark once.
/// `None` where no volume holds any of it.
fn cut_by<C: Corner>(whole: [C; 3], near: &[&Volume]) -> Option<Cuts<C>> {
    let mut lit = vec![whole.to_vec()];
    let mut dark = Vec::new();
    for volume in near {
        if !volume.reaches(&whole) {
            continue;
        }
        let mut left = Vec::new();
        for polygon in lit {
            match volume.cut(&polygon) {
                None => left.push(polygon),
                Some((inside, outside)) => {
                    dark.push(inside);
                    left.extend(outside);
                }
            }
        }
        lit = left;
    }
    (!dark.is_empty()).then_some(Cuts { lit, dark })
}

/// A circuit's volumes, for a renderer that draws the dark pieces over its road rather than
/// darkening the road's own colours.
#[derive(Debug)]
pub struct Cutter {
    volumes: Vec<Volume>,
}

impl Cutter {
    #[must_use]
    pub fn new(shadow: &TrackShadow) -> Self {
        Self {
            volumes: volumes_of(shadow),
        }
    }

    /// The parts of `triangles` in shadow, as triangles wound like the ones they came from.
    /// `bounds` holds all of `triangles`. Returns how many of them have a part in shadow.
    pub fn dark(
        &self,
        triangles: &[[[f32; 3]; 3]],
        bounds: &Bounds,
        out: &mut Vec<[[f32; 3]; 3]>,
    ) -> usize {
        let near: Vec<&Volume> = self.volumes.iter().filter(|v| v.meets(bounds)).collect();
        if near.is_empty() {
            return 0;
        }
        let mut shadowed = 0;
        for &triangle in triangles {
            let Some(cuts) = cut_by(triangle, &near) else {
                continue;
            };
            shadowed += 1;
            for polygon in &cuts.dark {
                for pair in polygon[1..].windows(2) {
                    out.push([polygon[0], pair[0], pair[1]]);
                }
            }
        }
        shadowed
    }
}

fn volumes_of(shadow: &TrackShadow) -> Vec<Volume> {
    shadow
        .hulls
        .iter()
        .flat_map(|hull| volumes(hull, shadow.light.direction))
        .collect()
}

/// One batch's share of [`pieces`].
#[derive(Debug)]
pub struct Piece {
    /// The mesh node it came from, by its place in the file.
    pub node: usize,
    /// Whether the batch is drawn one side only.
    pub culled: bool,
    /// Whether the batch's texture has holes, which an untextured layer over it would fill.
    pub cutout: bool,
    /// Triangles of the batch with a part in shadow.
    pub shadowed: usize,
    /// The dark parts, in the world.
    pub triangles: Vec<[[f32; 3]; 3]>,
}

/// The dark parts of a `.vex` circuit's road and walls, batch by batch, for a renderer that
/// draws the circuit from the file and lays these over it. Takes what [`darken`] darkens of the
/// finest tier: meshes under no `Anim Transform`, and the batches [`receives`] names.
pub fn pieces(
    data: &[u8],
    shadow: &TrackShadow,
    mut emit: impl FnMut(Piece),
) -> Result<(), vex::Error> {
    let cutter = Cutter::new(shadow);
    let nodes = vex::nodes(data)?;
    let classes = vex::classes_of(data)?;
    let world = vex::world_transforms(data, &nodes);
    let anchors = vex::anim_anchors(data, &nodes);
    let (_, slots) = super::anim_node::collect(data, &nodes, &anchors, classes);
    let tiers = super::lod::LodGroups::collect(
        data,
        &nodes,
        classes,
        &anchors,
        &vex::anchor_world(data, &nodes, 0.0),
    );
    for (index, node) in nodes.iter().enumerate() {
        let moving = anchors
            .get(index)
            .and_then(|a| a.anchor)
            .is_some_and(|a| slots.contains_key(&a));
        let coarse = u32::try_from(index).is_ok_and(|i| tiers.is_coarse_tier(i));
        if Some(node.class_id) != classes.mesh || moving || coarse {
            continue;
        }
        let payload = &data[node.payload()];
        let layer = vex::mesh_layer(payload, vex::LAYER_SCENE).unwrap_or(vex::LAYER_DEFAULT);
        for list in [0, 1] {
            for batch in vex::mesh_batches(payload, list)? {
                if !receives(&batch, layer) {
                    continue;
                }
                let at: Vec<[f32; 3]> = (batch.vertices.iter())
                    .map(|v| vex::transform_point(&world[index], v.position))
                    .collect();
                let whole: Vec<[[f32; 3]; 3]> = (batch.triangles().iter())
                    .map(|t| t.map(|i| at[i as usize]))
                    .collect();
                let mut triangles = Vec::new();
                let shadowed = cutter.dark(&whole, &bounds_of(&at), &mut triangles);
                if shadowed > 0 {
                    emit(Piece {
                        node: index,
                        culled: batch.is_culled(),
                        cutout: batch.is_alpha_tested(),
                        shadowed,
                        triangles,
                    });
                }
            }
        }
    }
    Ok(())
}

/// A sphere holding all of `points`.
fn bounds_of(points: &[[f32; 3]]) -> Bounds {
    let fold = |f: fn(f32, f32) -> f32, from: f32| {
        (points.iter()).fold([from; 3], |m: [f32; 3], p| {
            std::array::from_fn(|i| f(m[i], p[i]))
        })
    };
    let (low, high) = (fold(f32::min, f32::MAX), fold(f32::max, f32::MIN));
    let half = std::array::from_fn::<f32, 3, _>(|i| (high[i] - low[i]) * 0.5);
    Bounds {
        centre: std::array::from_fn(|i| low[i] + half[i]),
        radius: dot(half, half).sqrt(),
    }
}

/// Whether a batch of this mesh layer takes the circuit's shadow: solid, and stencilled by the
/// time of the original's quad with the plain scene's value
/// ([`glow::batch_value`](super::glow::batch_value)).
#[must_use]
pub fn receives(batch: &vex::Batch, layer: u32) -> bool {
    layer <= vex::LAYER_SCENE
        && !batch.is_transparent()
        && glow::batch_value(batch, None, &[]) == f32::from(glow::BASE) / 255.0
}

/// A corner this far outside a plane still counts as on it.
const ON_PLANE: f32 = 1e-3;

/// What [`darken`] did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Report {
    pub draws: usize,
    /// Triangles wholly or partly inside a volume, and the triangles left after cutting them.
    pub shadowed: usize,
    pub cut_into: usize,
}

/// One lit face of a hull swept along the shadow direction.
#[derive(Debug)]
struct Volume {
    planes: Vec<Plane>,
    low: [f32; 3],
    high: [f32; 3],
}

/// Darkens `model`'s solid scenery where `shadow`'s hulls stand between it and the light.
pub fn darken(model: &mut Model, shadow: &TrackShadow) -> Report {
    let volumes = volumes_of(shadow);
    let kept = shadow.kept();
    let mut report = Report::default();
    let plain: Vec<bool> = model
        .looks
        .iter()
        .map(|look| look.glow == material::Glow::Constant(f32::from(glow::BASE) / 255.0))
        .collect();
    let (vertices, indices) = (&mut model.vertices, &mut model.indices);
    for draw in model.draws.iter_mut().chain(&mut model.alpha_tested_draws) {
        let stencilled_plain = usize::from(draw.look.index)
            .checked_sub(1)
            .is_some_and(|look| plain[look]);
        if draw.moving || draw.layer > vex::LAYER_SCENE || !stencilled_plain {
            continue;
        }
        let near: Vec<&Volume> = volumes.iter().filter(|v| v.meets(&draw.bounds)).collect();
        if near.is_empty() {
            continue;
        }
        let was = draw.range.clone();
        darken_draw(draw, (vertices, indices), &near, kept, &mut report);
        // The batch's extra passes redraw the same triangles, and the quad darkens them too.
        let caustics = model.caustic.draws.iter_mut().map(|c| &mut c.draw);
        for redraw in model.shine_draws.iter_mut().chain(caustics) {
            if redraw.range == was && redraw.node == draw.node {
                redraw.range = draw.range.clone();
            }
        }
    }
    report
}

/// Rebuilds one draw at the end of the buffers with its shadowed pieces darkened. The whole draw
/// moves, because its look names one run of vertices.
fn darken_draw(
    draw: &mut DrawCall,
    (vertices, indices): (&mut Vec<GpuVertex>, &mut Vec<u32>),
    near: &[&Volume],
    kept: f32,
    report: &mut Report,
) {
    let mut pieces: Vec<[GpuVertex; 3]> = Vec::new();
    let mut touched = false;
    let range = draw.range.start as usize..draw.range.end as usize;
    for corners in indices[range].as_chunks::<3>().0 {
        let whole = corners.map(|i| vertices[i as usize]);
        let Some(Cuts { lit, dark }) = cut_by(whole, near) else {
            pieces.push(whole);
            continue;
        };
        touched = true;
        report.shadowed += 1;
        let before = pieces.len();
        for polygon in &lit {
            fan(polygon, 1.0, &mut pieces);
        }
        for polygon in &dark {
            fan(polygon, kept, &mut pieces);
        }
        report.cut_into += pieces.len() - before;
    }
    if !touched {
        return;
    }
    report.draws += 1;
    let (base, first) = (vertices.len() as u32, indices.len() as u32);
    vertices.extend(pieces.into_iter().flatten());
    let end = vertices.len() as u32;
    indices.extend(base..end);
    draw.range = first..indices.len() as u32;
    draw.look = Look {
        index: draw.look.index,
        vertices: base..end,
    };
}

/// A convex polygon as triangles, its colours multiplied by `kept`.
fn fan(polygon: &[GpuVertex], kept: f32, out: &mut Vec<[GpuVertex; 3]>) {
    let shaded = |v: &GpuVertex| {
        let [r, g, b, a] = v.colour;
        GpuVertex {
            colour: [r * kept, g * kept, b * kept, a],
            ..*v
        }
    };
    for pair in polygon[1..].windows(2) {
        out.push([shaded(&polygon[0]), shaded(&pair[0]), shaded(&pair[1])]);
    }
}

/// The volumes of `hull`'s faces that look at the light, each from [`NEAR_BIAS`] to [`REACH`]
/// along `direction`. An open sheet that looks away from it casts from its back.
fn volumes(hull: &Occluder, direction: [f32; 3]) -> Vec<Volume> {
    let sweep = |lit: bool| -> Vec<Volume> {
        hull.faces
            .iter()
            .filter(|face| (dot(face.normal, direction) < 0.0) == lit)
            .filter_map(|face| {
                let ring: Option<Vec<[f32; 3]>> = face
                    .indices()
                    .iter()
                    .map(|&i| hull.vertices.get(usize::from(i)).copied())
                    .collect();
                Volume::of(&ring?, direction)
            })
            .collect()
    };
    let lit = sweep(true);
    if lit.is_empty() { sweep(false) } else { lit }
}

impl Volume {
    /// `ring` swept along `direction`, or `None` for a face seen edge on.
    fn of(ring: &[[f32; 3]], direction: [f32; 3]) -> Option<Self> {
        let count = ring.len();
        let centre: [f32; 3] =
            std::array::from_fn(|i| ring.iter().map(|p| p[i]).sum::<f32>() / count as f32);
        let mut normal = [0.0; 3];
        for i in 0..count {
            let n = cross(sub(ring[i], centre), sub(ring[(i + 1) % count], centre));
            normal = std::array::from_fn(|k| normal[k] + n[k]);
        }
        let normal = unit(normal)?;
        let along = dot(normal, direction);
        if along.abs() < 1e-4 {
            return None;
        }
        let down = if along > 0.0 {
            normal
        } else {
            normal.map(|x| -x)
        };
        let at = |t: f32| dot(down, centre) + t * along.abs();
        let mut planes = vec![(down, -at(NEAR_BIAS)), (down.map(|x| -x), at(REACH))];
        for i in 0..count {
            let (a, b) = (ring[i], ring[(i + 1) % count]);
            let Some(side) = unit(cross(sub(b, a), direction)) else {
                continue;
            };
            let offset = -dot(side, a);
            let inward = dot(side, centre) + offset;
            planes.push(if inward >= 0.0 {
                (side, offset)
            } else {
                (side.map(|x| -x), -offset)
            });
        }
        let ends = || {
            ring.iter().flat_map(|p| {
                [NEAR_BIAS, REACH].map(|t| std::array::from_fn(|i| p[i] + t * direction[i]))
            })
        };
        let fold = |f: fn(f32, f32) -> f32, from: f32| {
            ends().fold([from; 3], |m: [f32; 3], p: [f32; 3]| {
                std::array::from_fn(|i| f(m[i], p[i]))
            })
        };
        Some(Self {
            planes,
            low: fold(f32::min, f32::MAX),
            high: fold(f32::max, f32::MIN),
        })
    }

    fn meets(&self, bounds: &Bounds) -> bool {
        (0..3).all(|i| {
            bounds.centre[i] + bounds.radius >= self.low[i]
                && bounds.centre[i] - bounds.radius <= self.high[i]
        }) && self
            .planes
            .iter()
            .all(|(n, d)| dot(*n, bounds.centre) + d >= -bounds.radius)
    }

    /// Whether no plane alone keeps the whole triangle out.
    fn reaches<C: Corner>(&self, triangle: &[C; 3]) -> bool {
        self.planes.iter().all(|(n, d)| {
            triangle
                .iter()
                .any(|v| dot(*n, v.position()) + d > ON_PLANE)
        })
    }

    /// `polygon`'s part inside the volume and the parts outside it, or `None` where nothing is
    /// inside.
    fn cut<C: Corner>(&self, polygon: &[C]) -> Option<(Vec<C>, Vec<Vec<C>>)> {
        let mut inside = polygon.to_vec();
        let mut outside = Vec::new();
        for plane in &self.planes {
            let (keep, drop) = split(&inside, *plane);
            if keep.len() < 3 {
                return None;
            }
            inside = keep;
            if drop.len() >= 3 {
                outside.push(drop);
            }
        }
        Some((inside, outside))
    }
}

/// A convex polygon's parts on a plane's kept side and on the other.
fn split<C: Corner>(polygon: &[C], (normal, offset): Plane) -> (Vec<C>, Vec<C>) {
    let side: Vec<f32> = polygon
        .iter()
        .map(|v| dot(normal, v.position()) + offset)
        .collect();
    if side.iter().all(|&s| s >= -ON_PLANE) {
        return (polygon.to_vec(), Vec::new());
    }
    if side.iter().all(|&s| s <= ON_PLANE) {
        return (Vec::new(), polygon.to_vec());
    }
    let (mut keep, mut drop) = (Vec::new(), Vec::new());
    for i in 0..polygon.len() {
        let j = (i + 1) % polygon.len();
        if side[i] >= 0.0 {
            keep.push(polygon[i]);
        }
        if side[i] <= 0.0 {
            drop.push(polygon[i]);
        }
        if (side[i] > 0.0 && side[j] < 0.0) || (side[i] < 0.0 && side[j] > 0.0) {
            // Always from the kept end, so two triangles sharing the edge cut it at one point.
            let (from, to, a, b) = if side[i] > 0.0 {
                (&polygon[i], &polygon[j], side[i], side[j])
            } else {
                (&polygon[j], &polygon[i], side[j], side[i])
            };
            let cut = C::between(from, to, a / (a - b));
            keep.push(cut);
            drop.push(cut);
        }
    }
    (keep, drop)
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| a[i] - b[i])
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(v: [f32; 3]) -> Option<[f32; 3]> {
    let length = dot(v, v).sqrt();
    (length > 1e-12).then(|| v.map(|x| x / length))
}

#[cfg(test)]
mod tests;
