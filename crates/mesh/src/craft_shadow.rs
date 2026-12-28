//! A craft's `original`-tier shadow as geometry: the authored occluder hull projected onto the
//! road, and the placement and fade a shadow is cast with. No GPU: `oag_render::shadow` draws
//! it, and so does a port with its own renderer (`docs/rendering/shadows.md`).

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use oag_core::math::{Mat4, Vec3};
use oag_vex::shadow_occluder::Occluder;

use crate::mesh::GpuVertex;

/// How far off the surface the quad is lifted, in world units.
///
/// **Ours, and a fudge rather than a reading**: a shadow laid on the track
/// z-fights the ribbon it is drawn over. Small against a craft (the hulls run
/// 4-6 units long) and large against the depth buffer's resolution at race
/// distances, which is the whole window it has to sit in.
///
/// **Measured against the picture**: the road the player sees stands a little
/// proud of the collision floor the shadow is cast onto, by different amounts
/// along the circuit, and a smaller lift makes the shadow blink
/// (`docs/rendering/shadows.md`, "The shadow blinked").
///
/// Applied along the *surface normal*, not world up, so it keeps its meaning
/// on a banked corner and inside a loop.
pub const LIFT: f32 = 0.15;

/// How many units nearer the eye than it stands a hull's polygon is depth-tested
/// (`shadow.wesl` reads it from the vertex's `lit`).
///
/// The polygon is laid on the collision floor and the road a player sees stands proud of that
/// by more than [`LIFT`] on parts of every Pure circuit. The original marks its shadow against
/// the drawn road's own depth, so it cannot be buried. **Chosen, not measured**
/// (`docs/rendering/shadows.md`, "The drawn road stands above the collision floor").
pub const DEPTH_PULL: f32 = 2.0;

/// The share of its distance [`pulled_view`] brings a point nearer the eye: [`DEPTH_PULL`] at
/// 128 units, chosen.
const VIEW_SHARE: f32 = DEPTH_PULL / 128.0;

/// `view` for a layer lying on a surface, drawn by a chip that transforms its vertices itself:
/// every point slides along its own ray towards the eye, so the picture keeps its place and the
/// depth test is won against the surface. The share of the distance stays the same, which keeps
/// ahead of the coarser steps of a far depth value.
#[must_use]
pub fn pulled_view(view: Mat4) -> Mat4 {
    Mat4::from_scale(Vec3::splat(1.0 - VIEW_SHARE)) * view
}

/// [`DEPTH_PULL`] for a renderer with no vertex shader to move a depth in: each point slides
/// towards the eye along its own view ray, so it keeps its place on screen.
#[derive(Debug, Clone, Copy)]
pub struct Pull {
    eye: Vec3,
    forward: Vec3,
}

impl Pull {
    /// The pull for a picture seen through the rigid world to view matrix `view`. A second eye
    /// of a stereo pair takes its own.
    #[must_use]
    pub fn of_view(view: Mat4) -> Self {
        let back = view.row(2).truncate();
        Self {
            eye: view.inverse().w_axis.truncate(),
            forward: -back,
        }
    }

    /// Where `at` is depth-tested: as `shadow.wesl`, never pulled past half its own distance.
    #[must_use]
    pub fn at(&self, at: Vec3) -> Vec3 {
        let ray = at - self.eye;
        let depth = ray.dot(self.forward);
        if depth <= 0.0 {
            return at;
        }
        self.eye + ray * ((depth - DEPTH_PULL.min(depth * 0.5)) / depth)
    }
}

/// How far above its own ride height a craft keeps any shadow at all, as a
/// multiple of that height.
///
/// **Ours.** A craft in normal flight hovers at its ride height and its shadow
/// has to be at full strength there, so the fade cannot start at the ground -
/// measured on Talon's Junction, a resting craft sits `4.00` units over the
/// floor against a `4.125` spring target, which under a fade that started at
/// zero left it at strength `0.030`: drawn, and invisible. Three ride heights
/// is where a craft is unambiguously airborne rather than hovering.
pub const FADE_REACH: f32 = 3.0;

/// How dark a craft's shadow is at `height` above the surface, given the
/// `ride` height its own hover spring holds it at.
///
/// **Ours, both halves.** Full strength anywhere up to `ride` - which is where
/// a craft in normal flight lives, so this is the case a player sees almost
/// always - then linear to nothing at `ride * FADE_REACH`, so a craft thrown
/// off a jump loses its shadow smoothly instead of it vanishing on the tick
/// the cast misses. Nothing in any title's binary says what a blob should do
/// here, because no title draws one.
#[must_use]
pub fn fade(height: f32, ride: f32) -> f32 {
    if ride <= 0.0 {
        return 0.0;
    }
    let airborne = (height - ride).max(0.0);
    (1.0 - airborne / (ride * (FADE_REACH - 1.0))).clamp(0.0, 1.0)
}

/// Where one craft's shadow goes and how dark it is.
///
/// Built by the caller, which is the side that owns the collision world and
/// can cast the ray - see `oag_raceplay::shadow`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    /// The point on the surface the craft's downward cast hit, **before**
    /// [`LIFT`] is applied.
    pub contact: Vec3,
    /// The hit surface's normal, normalised. The quad lies in its plane.
    pub normal: Vec3,
    /// The craft's own forward axis. Projected into the surface plane to give
    /// the quad's long axis, so a shadow turns with the craft rather than with
    /// the camera.
    pub forward: Vec3,
    /// Half the hull's length, along the projected [`Self::forward`].
    pub half_length: f32,
    /// Half the hull's width, across it.
    pub half_width: f32,
    /// [`fade`]'s result: how dark this shadow is, `0.0..=1.0`.
    pub strength: f32,
    /// Which of the drawer's silhouettes this craft wears, as an index into
    /// the slice the pipeline was built with.
    pub silhouette: usize,
}

/// How dark a projected hull is drawn, before [`fade`] scales it.
///
/// **The original's.** Its shadow pass marks the stencil with each occluder's volume and
/// then draws one clip-space quad (`Shadow_DrawWipe`) that blends black over the marked
/// pixels by a fixed factor: the float `0.38` times 255, truncated to `96`, so a marked
/// pixel keeps `159/255` of its colour. Read in both Pulse builds and seen in a GE dump of
/// a live frame (`docs/ghidra/functions/psp-pulse-usa/shadow-wipe.md`, "The law"). A circuit's
/// `shadow` locator puts its own number in place of the `0.38` ([`Occluder::darkness`]).
pub const HULL_DARKNESS: f32 = 1.0 - 159.0 / 255.0;

/// What the quad takes from a pixel for a shadow `darkness` dark: truncated to a byte, as
/// [`HULL_DARKNESS`] is from `0.38`.
#[must_use]
pub fn quad_darkness(darkness: f32) -> f32 {
    1.0 - (255.0 - (darkness.clamp(0.0, 1.0) * 255.0).trunc()) / 255.0
}

/// One craft's authored hull, and where its shadow lands.
///
/// The `original` tier's counterpart to [`Placement`], and deliberately a
/// separate type: a blob is a texture on a rectangle and this is geometry
/// projected onto a plane, with none of the same inputs.
#[derive(Debug, Clone, Copy)]
pub struct Cast<'a> {
    /// The hull, in its own model space -
    /// `Data\Ships\<Team>\Ship.vex`'s `Dynamic Shadow Occluder` node.
    pub hull: &'a Occluder,
    /// Model to world for the craft the hull belongs to.
    pub model: Mat4,
    /// The world direction the shadow is thrown: what the circuit's `shadow` locator gives,
    /// or `oag_pulse::shadow::WORLD_AXIS` where it has none. Neither [`Self::model`] nor the
    /// road's bank turns it (`docs/rendering/shadows.md`, "The direction is the world's on a
    /// bank too"); the hull's silhouette is found against the same direction in its own space.
    pub axis: Vec3,
    /// Where the ray along [`Self::axis`] from the craft meets the road.
    pub contact: Vec3,
    /// That surface's normal.
    pub normal: Vec3,
    /// How much of [`Self::darkness`] is drawn, `0..=1`: 1 for a hull at any height.
    pub strength: f32,
}

impl Cast<'_> {
    /// How much of the light under it the shadow takes, `0..=1`.
    #[must_use]
    pub fn darkness(&self) -> f32 {
        self.strength * quad_darkness(self.hull.darkness)
    }
}

/// Fans one craft's projected hull into triangles, appending to `out`.
///
/// **What the original does and what this does instead, stated plainly.**
/// `Shadow_RenderOccluderVolume` extrudes a stencil shadow volume from the
/// same silhouette and lets the stencil test decide what is inside it. This
/// rasterizes the volume's *ground cap* directly: the silhouette projected
/// along the same direction onto the plane the craft's own downward cast
/// found. For an attached occluder the original's own far cap is a ground
/// plane too - it reads a height off the parent and divides by the direction's
/// vertical component rather than casting a ray - so the polygon is the same
/// one. **What it loses is shadowing on anything that is not that plane**: a
/// craft passing under a bridge does not darken the bridge, and one craft does
/// not shadow another.
///
/// Returns how many rings it drew. Zero means the shadow would have been cast
/// *away* from the surface - up a wall, or behind the craft on a near-vertical
/// plane - which is skipped rather than drawn folded over.
pub fn hull_triangles(cast: &Cast, out: &mut Vec<GpuVertex>) -> usize {
    hull_triangles_with(cast, out, &mut HullScratch::default())
}

/// The lists [`hull_triangles_with`] and [`conform_to_floor_with`] work in, kept by a caller
/// that casts every tick so a warm scratch casts a hull without allocating. Nothing in it
/// carries from one call to the next but its capacity.
#[derive(Debug, Default)]
pub struct HullScratch {
    outline: oag_vex::shadow_occluder::OutlineScratch,
    projected: Vec<Vec3>,
    flat: Vec<[f32; 2]>,
    ears: Vec<[usize; 3]>,
    remaining: Vec<usize>,
    coarse: Vec<GpuVertex>,
    /// Which of [`Self::placed`] each distinct corner of the hull is.
    corners: HashMap<[u32; 3], usize, BuildHasherDefault<BitsHasher>>,
    /// Which of [`Self::placed`] each vertex of [`Self::coarse`] is.
    ids: Vec<usize>,
    /// The distinct corners, on the road.
    placed: Vec<[f32; 3]>,
    /// The middle of the edge between two of them, on the road once asked for.
    middles: Vec<Option<[f32; 3]>>,
}

/// Mixes the words of a point's bits, for a table that a hull's few hundred points look
/// themselves up in on every tick: the default hasher cost as much as the casts it saves.
/// The keys are our own geometry, so nothing needs its protection against chosen ones.
#[derive(Debug, Default)]
struct BitsHasher(u64);

impl BitsHasher {
    fn mix(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(5) ^ word).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}

impl Hasher for BitsHasher {
    fn write(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(8) {
            let mut word = [0; 8];
            word[..chunk.len()].copy_from_slice(chunk);
            self.mix(u64::from_le_bytes(word));
        }
    }

    fn write_usize(&mut self, value: usize) {
        self.mix(value as u64);
    }

    fn finish(&self) -> u64 {
        // The product's high bits are the mixed ones and the table indexes by the low.
        self.0 ^ (self.0 >> 32)
    }
}

/// [`hull_triangles`], working in `scratch`.
pub fn hull_triangles_with(
    cast: &Cast,
    out: &mut Vec<GpuVertex>,
    scratch: &mut HullScratch,
) -> usize {
    let normal = cast.normal.normalize_or_zero().to_array();
    hull_corners(cast, scratch, |at| {
        out.push(GpuVertex {
            position: at.to_array(),
            normal,
            colour: [0.0, 0.0, 0.0, cast.darkness()],
            // Centre of the solid texture: coverage is 1 everywhere on it, so
            // the shape is the polygon rather than an image. See
            // `Pipeline::new`.
            texcoord: [0.5, 0.5],
            lit: DEPTH_PULL,
            ..bytemuck::Zeroable::zeroed()
        });
    })
}

/// The corners of [`hull_triangles`]' triangles, three each, handed to `corner` one by one:
/// for a renderer whose vertex is not [`GpuVertex`]. All are black at [`Cast::darkness`].
pub fn hull_corners(cast: &Cast, scratch: &mut HullScratch, mut corner: impl FnMut(Vec3)) -> usize {
    let HullScratch {
        outline,
        projected,
        flat,
        ears,
        remaining,
        ..
    } = scratch;
    let normal = cast.normal.normalize_or_zero();
    // The hull's own space sees the world's axis through the craft's inverse rotation.
    let direction = cast.axis.normalize_or_zero();
    let local_axis = cast
        .model
        .inverse()
        .transform_vector3(direction)
        .normalize_or_zero();
    let facing = direction.dot(normal);
    // Parallel to the surface, or pointing away from it: there is no
    // intersection to draw, and forcing one puts a shadow behind the craft.
    if facing > -1e-3 {
        return 0;
    }
    let mut rings = 0;
    cast.hull.outline_into(local_axis.to_array(), outline);
    for ring in outline.rings() {
        projected.clear();
        projected.extend(ring.iter().map(|slot| {
            let local = cast
                .hull
                .vertices
                .get(usize::from(*slot))
                .copied()
                .unwrap_or([0.0; 3]);
            let world = cast.model.transform_point3(Vec3::from_array(local));
            // Where the ray from this vertex meets the contact plane.
            let travel = (cast.contact - world).dot(normal) / facing;
            world + direction * travel
        }));
        if projected.len() < 3 || projected.iter().any(|p| !p.is_finite()) {
            continue;
        }
        let lift = normal * LIFT;
        // **Ear clipping, not a fan**, and the difference is the whole picture.
        // A craft's silhouette is not convex - it has a long thin nose whose
        // outline doubles back on itself as a sliver - so a fan from the ring's
        // centroid produces overlapping and inverted triangles. Measured on
        // Assegai's own hull: a 22-edge ring enclosing 27 square units drew as
        // a crumpled star a couple of units across. Ear clipping fills exactly
        // the ring's interior, once.
        let (right, up) = (
            normal.any_orthonormal_pair().0,
            normal.any_orthonormal_pair().1,
        );
        flat.clear();
        flat.extend(
            projected
                .iter()
                .map(|point| [point.dot(right), point.dot(up)]),
        );
        ear_clip(flat, ears, remaining);
        for &[a, b, c] in ears.iter() {
            corner(projected[a] + lift);
            corner(projected[b] + lift);
            corner(projected[c] + lift);
        }
        rings += 1;
    }
    rings
}

/// Lays a projected hull on the road that is actually under it, rather than on
/// the single plane the craft's own cast found.
///
/// [`hull_triangles`] projects every vertex onto one plane, the plane of the
/// one collision triangle the craft's downward ray hit. A hull is several
/// units across and a road is not flat, so away from that triangle the plane
/// stands off the surface, and **which** triangle the ray hit changes tick to
/// tick as the craft crosses seams. Measured on Pulse's default circuit in
/// Zone, a point of the polygon ended up buried under the road by up to 0.7
/// units - against a [`LIFT`] of 0.05 - on more than a third of the ticks of
/// a late-lap window, and by nothing on the ticks between, which is a shadow
/// whose edge blinks.
///
/// `floor` answers "how far above this point, along the surface normal, is the
/// road?". Each triangle from `first` on is split once at its edge midpoints,
/// because a flat triangle over a concave road is buried between its own
/// vertices however well they are placed (a fitted triangle still measured
/// 0.12 buried at its centre), and every vertex is then moved to [`LIFT`]
/// above the road. A point `floor` has no answer for stays where it was; how
/// far `floor` looks is its own bound, so that a deck overhead is not mistaken
/// for the road.
///
/// A shared edge's midpoint is the same point in both triangles it belongs to,
/// so the surface it makes has no crack.
pub fn conform_to_floor(
    vertices: &mut Vec<GpuVertex>,
    first: usize,
    floor: impl FnMut(Vec3, Vec3) -> Option<f32>,
) {
    conform_to_floor_with(vertices, first, floor, &mut HullScratch::default());
}

/// [`conform_to_floor`], working in `scratch`.
///
/// The triangles from `first` on are one hull's, cast onto one plane: they share its normal, so
/// a point is known by its position alone.
pub fn conform_to_floor_with(
    vertices: &mut Vec<GpuVertex>,
    first: usize,
    mut floor: impl FnMut(Vec3, Vec3) -> Option<f32>,
    scratch: &mut HullScratch,
) {
    let HullScratch {
        coarse,
        corners,
        ids,
        placed,
        middles,
        ..
    } = scratch;
    coarse.clear();
    coarse.extend(vertices.drain(first..));
    let Some(normal) = coarse.first().map(|vertex| vertex.normal) else {
        return;
    };
    debug_assert!(coarse.iter().all(|vertex| vertex.normal == normal));
    let normal = Vec3::from_array(normal);
    let mut place = |at: Vec3| match floor(at, normal) {
        Some(above) => (at + normal * (above + LIFT)).to_array(),
        None => at.to_array(),
    };
    // One ray per distinct point: a ring's corners and diagonals recur in the ear-clipped
    // triangles beside them. A corner is known by the exact bits of its position and an edge's
    // middle by its two corners, so the answer for a repeat is the answer already had, bit for
    // bit; the map is looked up, never walked, and both live for this one hull.
    corners.clear();
    placed.clear();
    ids.clear();
    ids.extend(coarse.iter().map(|vertex| {
        *corners
            .entry(vertex.position.map(f32::to_bits))
            .or_insert_with(|| {
                placed.push(place(Vec3::from_array(vertex.position)));
                placed.len() - 1
            })
    }));
    let distinct = placed.len();
    middles.clear();
    middles.resize(distinct * distinct, None);
    vertices.reserve(coarse.len() * 4);
    for (triangle, of) in coarse.as_chunks::<3>().0.iter().zip(ids.as_chunks::<3>().0) {
        let mut middle = |from: usize, to: usize| {
            let (low, high) = (of[from].min(of[to]), of[from].max(of[to]));
            *middles[low * distinct + high].get_or_insert_with(|| {
                let [a, b] = [from, to].map(|at| Vec3::from_array(triangle[at].position));
                place(a.midpoint(b))
            })
        };
        let [ab, bc, ca] = [middle(0, 1), middle(1, 2), middle(2, 0)];
        let [a, b, c] = of.map(|id| placed[id]);
        for (like, position) in [
            (0, a),
            (0, ab),
            (2, ca),
            (0, ab),
            (1, b),
            (1, bc),
            (2, ca),
            (1, bc),
            (2, c),
            (0, ab),
            (1, bc),
            (2, ca),
        ] {
            vertices.push(GpuVertex {
                position,
                ..triangle[like]
            });
        }
    }
}

/// Triangulates a simple polygon by ear clipping, in the plane it lies in.
///
/// Returns index triples into `points`. **Ear clipping rather than a fan**
/// because a silhouette ring is not convex: see [`hull_triangles`], which is
/// the only caller and carries the measurement that settled it.
///
/// A polygon that runs out of ears - which a self-intersecting one does, and
/// no hull on the disc produces - has its remainder emitted as a fan rather
/// than dropped: some fill is closer to right than none, and the alternative
/// is a shadow with a bite out of it.
///
/// The triples go to `out` and the walk is done in `remaining`, both cleared first.
fn ear_clip(points: &[[f32; 2]], out: &mut Vec<[usize; 3]>, remaining: &mut Vec<usize>) {
    out.clear();
    remaining.clear();
    if points.len() < 3 {
        return;
    }
    let cross = |o: [f32; 2], a: [f32; 2], b: [f32; 2]| {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    };
    // The ring's own winding: an ear is a corner that turns the same way the
    // polygon does, and the two windings do occur - a silhouette comes out
    // wound by the faces that produced it.
    let area: f32 = (0..points.len())
        .map(|i| {
            let a = points[i];
            let b = points[(i + 1) % points.len()];
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    let sign = if area < 0.0 { -1.0 } else { 1.0 };

    remaining.extend(0..points.len());
    while remaining.len() > 3 {
        let before = remaining.len();
        let mut at = 0;
        while at < remaining.len() {
            let previous = remaining[(at + remaining.len() - 1) % remaining.len()];
            let current = remaining[at];
            let next = remaining[(at + 1) % remaining.len()];
            let (a, b, c) = (points[previous], points[current], points[next]);
            // Convex in the polygon's own winding, and empty: no other vertex
            // of the ring inside the candidate ear.
            if cross(a, b, c) * sign <= 0.0 {
                at += 1;
                continue;
            }
            let inside = remaining.iter().any(|other| {
                if *other == previous || *other == current || *other == next {
                    return false;
                }
                let p = points[*other];
                let (u, v, w) = (
                    cross(a, b, p) * sign,
                    cross(b, c, p) * sign,
                    cross(c, a, p) * sign,
                );
                u >= 0.0 && v >= 0.0 && w >= 0.0
            });
            if inside {
                at += 1;
                continue;
            }
            out.push([previous, current, next]);
            remaining.remove(at);
            break;
        }
        if remaining.len() == before {
            // No ear anywhere: fan what is left rather than leaving a hole.
            break;
        }
    }
    for at in 1..remaining.len().saturating_sub(1) {
        out.push([remaining[0], remaining[at], remaining[at + 1]]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Red if the pulled view moves a point on screen, or brings it nearer by another share
    /// of its distance.
    #[test]
    fn a_pulled_view_keeps_a_point_on_its_ray_and_brings_it_nearer() {
        let view = Mat4::from_translation(Vec3::new(3.0, -2.0, -40.0));
        let point = Vec3::new(1.0, 5.0, -24.0);
        let plain = view.transform_point3(point);
        let pulled = pulled_view(view).transform_point3(point);
        assert!(pulled.cross(plain).length() < 1e-3, "{pulled:?} {plain:?}");
        assert!(pulled.length() < plain.length());
        assert!(((plain.length() - pulled.length()) / plain.length() - VIEW_SHARE).abs() < 1e-5);
    }

    /// Red if a pulled point leaves its place on screen, or is pulled by other than
    /// `shadow.wesl`'s amount.
    #[test]
    fn a_pull_moves_a_point_along_its_own_ray_and_never_past_half_way() {
        let view = Mat4::from_rotation_x(-0.4)
            * Mat4::from_rotation_y(0.7)
            * Mat4::from_translation(Vec3::new(-3.0, -5.0, -2.0));
        let pull = Pull::of_view(view);
        for (depth, pulled) in [(20.0, DEPTH_PULL), (2.0, 1.0)] {
            let at = view
                .inverse()
                .transform_point3(Vec3::new(0.3, -0.4, -1.0) * depth);
            let seen = view.transform_point3(pull.at(at));
            assert!(
                (-seen.z - (depth - pulled)).abs() < 1.0e-4,
                "{seen} at {depth}"
            );
            let ray = seen / -seen.z;
            assert!(ray.distance(Vec3::new(0.3, -0.4, -1.0)) < 1.0e-4, "{ray}");
        }
    }
}
