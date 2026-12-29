//! The collision query surface the ship dynamics are written against.
//!
//! The types are pinned so the geometry that answers them
//! ([`oag_vex::collision`](../../../formats/src/collision.rs)) and the code that asks
//! ([`crate::ship`]) need not wait for each other. A [`Raycaster`] answers "what does this
//! segment hit": in tests a hand-written triangle, in a race the track's collision soup.
//! Evidence: `docs/ghidra/functions/psp-pulse-usa/collision.md`.

mod bvh;
#[cfg(feature = "moving-parts")]
pub mod moving;

#[cfg(target_os = "psp")]
use alloc::{sync::Arc, vec::Vec};
#[cfg(not(target_os = "psp"))]
use std::sync::Arc;
#[cfg(any(not(target_os = "psp"), feature = "psp-std"))]
use std::sync::OnceLock;
// The PSP build without `std` has one thread; nothing there asks the world to be `Sync`.
#[cfg(all(target_os = "psp", not(feature = "psp-std")))]
use core::cell::OnceCell as OnceLock;

use bvh::{Bvh, Indices};
use oag_core::math::Vec3;

/// What kind of surface a collider is.
///
/// All five collision node classes in the original share one vtable; the class ID selects
/// only this enum and a friction constant, so a magstrip is ordinary floor with a different
/// tag. Confidence 92; `collision.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Surface {
    /// `Wall Collision`, class `0x3ba`.
    Wall = 0,
    /// `Floor Collision`, class `0x3b9`. Accepted by the hover probes.
    Floor = 1,
    /// `Reset Collision`, class `0x3cd`. Excluded from ordinary raycasts; touching one
    /// respawns the ship.
    Reset = 2,
    /// `Mag Floor Collision`, class `0x3e6`. Identical to [`Self::Floor`] at load apart from
    /// the tag; the hover paths accept both.
    MagFloor = 3,
}

impl Surface {
    /// Whether the hover probes accept contact with this surface: types 1 and 3 only, the
    /// whole of the original's hover type test.
    #[must_use]
    pub fn is_hoverable(self) -> bool {
        matches!(self, Self::Floor | Self::MagFloor)
    }

    /// Whether a segment query should ignore this surface unless asked for it.
    #[must_use]
    pub fn is_skipped_by_default(self) -> bool {
        matches!(self, Self::Reset)
    }

    /// Surface friction, where `None` means **frictionless**.
    ///
    /// The class ID selects a surface type and this one float at `collider+0x64`. The file's
    /// `-1.0` for floors is a **sentinel, not a coefficient**: `Collision_AddContact`
    /// (`0x08816864`) forces the combined value to zero when either side is negative, so
    /// `None` keeps that distinction (`docs/formats/collision.md`).
    ///
    /// This field was once read as restitution. `Body_ResolveContact` (`0x0884e968`) takes
    /// restitution from `body+0x388` and uses `contact+0x34` (this value) only to scale the
    /// *tangential* relative velocity, so the disc's `0.05` is a friction coefficient and the
    /// whole of a scraping craft's sustained speed loss (`contact-response.md`).
    ///
    /// Duplicates `oag_vex::collision::SurfaceKind::friction` because this crate must not
    /// depend on `oag-formats`; `oag_gameplay::collision` tests that the two agree.
    #[must_use]
    pub fn friction(self) -> Option<f32> {
        match self {
            Self::Wall => Some(WALL_FRICTION),
            Self::Floor | Self::Reset | Self::MagFloor => None,
        }
    }
}

/// Friction of a [`Surface::Wall`], from `collider+0x64`: the only non-sentinel value in the
/// file.
pub const WALL_FRICTION: f32 = 0.05;

/// Friction of a contact between two colliders.
///
/// `Collision_AddContact` (`0x08816864`) averages the two values but forces zero if
/// **either** is negative, so a floor against a wall is `0.0`, not the average of `-1.0` and
/// `0.05`.
#[must_use]
pub fn combine_friction(a: Option<f32>, b: Option<f32>) -> f32 {
    match (a, b) {
        (Some(a), Some(b)) => (a + b) * 0.5,
        _ => 0.0,
    }
}

/// What a segment query found.
///
/// Mirrors the original's 0x2c-byte hit result (point, normal, collider index, averaged
/// per-vertex scalar, hit flag, here `Option`'s job). `distance` is ours: every caller needs
/// it and recomputing from `point` loses precision.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RaycastHit {
    /// Where the segment met the triangle, in world space.
    pub point: Vec3,
    /// The triangle's outward normal, normalised.
    pub normal: Vec3,
    /// Distance from the segment's origin to [`Self::point`].
    pub distance: f32,
    /// The surface tag of the collider that was hit.
    pub surface: Surface,
    /// Mean of the hit triangle's three per-vertex scalars, or `1.0` when the mesh carries no
    /// chunk 3. **Its meaning is not known** ("grip, friction or roughness" is a guess at
    /// confidence 40), so it is carried untouched rather than named.
    pub vertex_scalar: f32,
    /// Index of the collider within the world, for self-skipping.
    pub collider: u32,
    /// The hit triangle's three vertices in stored winding, or `None` from a raycaster with
    /// no triangles (an infinite test plane). For [`crate::wall`]'s contact gate:
    /// `Collision_AddContact` takes a contact only when the sample point's perpendicular
    /// projection lands inside the **same** triangle the centre segment crossed.
    pub triangle: Option<[Vec3; 3]>,
}

/// Answers segment queries against collision geometry.
///
/// A trait so the dynamics can be tested against one hand-placed triangle with no assets,
/// disc image or GPU.
pub trait Raycaster {
    /// Casts from `origin` along `direction` (expected normalised) for `length` units and
    /// returns the **nearest** hit. Implementations must skip [`Surface::Reset`] unless
    /// `include_reset`, and the collider whose index is `skip` (how the ship avoids itself).
    fn raycast(&self, ray: Ray, skip: Option<u32>, include_reset: bool) -> Option<RaycastHit>;

    /// **Every** hit along the segment, not just the nearest.
    ///
    /// Writes into `out`, returning how many slots it filled (at most `out.len()`). Hits past
    /// that are **dropped rather than substituted**, so the set never depends on how full the
    /// buffer got. Same `skip` and `include_reset` semantics as [`Self::raycast`].
    ///
    /// Order is each implementation's storage order (ascending triangle index within a mesh,
    /// ascending collider index across a world), never a distance sort: the consumer resolves
    /// contacts in received order and each reads the body state the previous one left, so the
    /// order feeds simulation state and must not depend on a float comparison
    /// (`docs/architecture/determinism.md`).
    ///
    /// The hull contact path needs it because `Collision_BoxAgainstMesh` (`0x08815cd4`) tests
    /// every sample point against **every** candidate triangle without de-duplication, so a
    /// point wedged in a corner is scrubbed twice and a floor triangle in front of a wall
    /// does not hide it (`collision.md#contact-generation`).
    ///
    /// **The default implementation is a trap**: it reports only the nearest hit, so a
    /// `Raycaster` that has not overridden this (a test double) yields one contact per probe.
    /// Right for a query-counting double, wrong to debug for an hour.
    fn raycast_all(
        &self,
        ray: Ray,
        skip: Option<u32>,
        include_reset: bool,
        out: &mut [Option<RaycastHit>],
    ) -> usize {
        match (self.raycast(ray, skip, include_reset), out.first_mut()) {
            (Some(hit), Some(slot)) => {
                *slot = Some(hit);
                1
            }
            _ => 0,
        }
    }

    /// [`Self::raycast`] of each ray in `rays`, into the matching slot of `out`: the same
    /// answers, for geometry that can share one walk among rays cast together (a world does).
    /// By default each ray is cast on its own.
    fn raycast_each(
        &self,
        rays: &[Ray],
        skip: Option<u32>,
        include_reset: bool,
        out: &mut [Option<RaycastHit>],
    ) {
        for (ray, slot) in rays.iter().zip(out) {
            *slot = self.raycast(*ray, skip, include_reset);
        }
    }

    /// What this geometry can answer early for a batch of rays inside `bounds`, for
    /// [`Self::raycast_all_in`]. A world's walk for the whole batch; nothing by default.
    fn region(&self, _bounds: &Aabb) -> Region {
        Region(None)
    }

    /// [`Self::raycast_all`] of a ray whose segment lies inside the bounds `region` was
    /// taken for: the same hits in the same order, whatever `region` holds.
    fn raycast_all_in(
        &self,
        _region: &Region,
        ray: Ray,
        skip: Option<u32>,
        include_reset: bool,
        out: &mut [Option<RaycastHit>],
    ) -> usize {
        self.raycast_all(ray, skip, include_reset, out)
    }

    /// Whether any part moves. Where none does, [`crate::step`] asks nothing below.
    #[cfg(feature = "moving-parts")]
    fn moves(&self) -> bool {
        false
    }

    /// Whether a part that moves came through `bounds` since the last tick.
    #[cfg(feature = "moving-parts")]
    fn moves_near(&self, _bounds: &Aabb) -> bool {
        false
    }

    /// How the collider with this index moves where it is at `point`; `None` for one that stands
    /// still.
    #[cfg(feature = "moving-parts")]
    fn motion(&self, _collider: u32, _point: Vec3) -> Option<moving::Motion> {
        None
    }

    /// The nearest face of a moving part that something met on its way from `from` a tick ago to
    /// `to` now, seen from the part, among those that faced it. [`Surface::Reset`] is passed.
    #[cfg(feature = "moving-parts")]
    fn came_through(&self, _from: Vec3, _to: Vec3, _skip: Option<u32>) -> Option<RaycastHit> {
        None
    }

    /// The nearest face that stands still between `from` and `to`, among those that face `from`.
    #[cfg(feature = "moving-parts")]
    fn stands_between(&self, _from: Vec3, _to: Vec3, _skip: Option<u32>) -> Option<RaycastHit> {
        None
    }
}

/// A bounded segment query.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ray {
    /// Where the segment starts, in world space.
    pub origin: Vec3,
    /// Normalised direction.
    pub direction: Vec3,
    /// How far along [`Self::direction`] the segment extends.
    pub length: f32,
}

impl Ray {
    /// A segment from `origin` along `direction` for `length` units.
    #[must_use]
    pub fn new(origin: Vec3, direction: Vec3, length: f32) -> Self {
        Self {
            origin,
            direction,
            length,
        }
    }

    /// The far end of the segment.
    #[must_use]
    pub fn end(&self) -> Vec3 {
        self.origin + self.direction * self.length
    }
}

/// An axis-aligned bounding box. The original stores one per collider (`+0x00`/`+0x10`) and
/// one per triangle in the per-mesh sweep-and-prune list; here it is only the reject pass in
/// front of the narrowphase.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb {
    /// Lower corner.
    pub min: Vec3,
    /// Upper corner.
    pub max: Vec3,
}

impl Aabb {
    /// A box that contains nothing and overlaps nothing: `min` above `max`, so
    /// [`Self::overlaps`] rejects it without an emptiness flag.
    pub const EMPTY: Self = Self {
        min: Vec3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY),
        max: Vec3::new(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY),
    };

    /// Grows the box to contain `point`.
    pub fn expand(&mut self, point: Vec3) {
        self.min = self.min.min(point);
        self.max = self.max.max(point);
    }

    /// The tightest box containing both endpoints of a segment.
    #[must_use]
    pub fn from_segment(a: Vec3, b: Vec3) -> Self {
        Self {
            min: a.min(b),
            max: a.max(b),
        }
    }

    /// Whether the two boxes share any volume, touching inclusive.
    #[must_use]
    pub fn overlaps(&self, other: &Self) -> bool {
        self.min.x <= other.max.x
            && self.max.x >= other.min.x
            && self.min.y <= other.max.y
            && self.max.y >= other.min.y
            && self.min.z <= other.max.z
            && self.max.z >= other.min.z
    }
}

/// The candidates of a batch of rays, from [`Raycaster::region`].
#[derive(Debug)]
pub struct Region(Option<Indices>);

/// Where a segment crosses a triangle, if it does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SegmentTriangleHit {
    /// Fraction along the segment, in `0.0..1.0`.
    pub t: f32,
    /// The triangle's **unnormalised** winding normal, `(b - a) x (c - a)`: all three edge
    /// tests use this vector, and normalising first only adds rounding.
    pub normal: Vec3,
}

/// Tests a segment against one triangle.
///
/// # Why this and not Moller-Trumbore
///
/// The original's `Collision_SegmentTriangle` (`0x08818bdc`, confidence 90) does **a plane
/// sign change on both endpoints plus three edge half-space tests**, reproduced here.
/// Moller-Trumbore answers the same question with different intermediates in a different
/// order, so it disagrees exactly where comparison against a trace matters: a probe grazing a
/// shared edge, or lying almost in a floor's plane. Barycentric coordinates would optimise
/// something not slow by giving up the one property this code exists to have.
///
/// # Degenerate cases, deliberately
///
/// The plane test needs a **strict** sign change, `d0 * d1 < 0.0`, so a segment in the
/// triangle's plane or with an endpoint exactly on it misses. That keeps
/// `t = d0 / (d0 - d1)` safe from `0.0 / 0.0` and a zero-length segment from producing a
/// `NaN` hit that propagates into the ship's position. A zero-area triangle has a zero normal
/// and misses for the same reason.
///
/// # Winding
///
/// The normal follows the vertex winding, and **which winding the track data uses is not
/// established** (the chunk format is decoded, `collision.md`, but not its handedness). The
/// hover path treats this normal as pointing out of the surface, so if the parser emits the
/// opposite winding the correction belongs at the parser boundary. A unit test pins the
/// convention assumed.
#[must_use]
pub fn segment_triangle(
    p0: Vec3,
    p1: Vec3,
    a: Vec3,
    b: Vec3,
    c: Vec3,
) -> Option<SegmentTriangleHit> {
    let normal = (b - a).cross(c - a);

    let d0 = (p0 - a).dot(normal);
    let d1 = (p1 - a).dot(normal);
    // A **strict** sign change, with `NaN` rejected explicitly: `NaN >= 0.0` is false, so a
    // single non-finite coordinate would otherwise produce a `NaN` hit and teleport the ship.
    let product = d0 * d1;
    if product >= 0.0 || product.is_nan() {
        return None;
    }

    let t = d0 / (d0 - d1);
    let point = p0 + (p1 - p0) * t;

    // Three edge half-space tests against the same unnormalised normal: inside is left of all
    // three directed edges.
    if (b - a).cross(point - a).dot(normal) < 0.0 {
        return None;
    }
    if (c - b).cross(point - b).dot(normal) < 0.0 {
        return None;
    }
    if (a - c).cross(point - c).dot(normal) < 0.0 {
        return None;
    }

    Some(SegmentTriangleHit { t, normal })
}

/// One collider: indexed triangles, a surface tag and an index.
///
/// Mirrors the original's 0xa0-byte collider object without copying its layout. Geometry
/// arrives as plain `Vec`s because the decoder lives in `oag-formats`, which this crate must
/// not depend on; conversion is the integration layer's job.
///
/// # Broadphase
///
/// [`Raycaster::raycast`] rejects on the collider's box, then walks a bounding-volume
/// hierarchy ([`bvh`]) to the triangles whose own box the segment's box overlaps, and runs the
/// narrowphase on those in ascending triangle index. That is the linear scan's answer
/// exactly: the same candidates in the same order, only without visiting the rest. (The
/// scan was the whole cost of a race's tick once the field grew to eight craft.) A hard limit
/// inherited from the data, worth knowing before anyone mirrors the original's own sweep and
/// prune: both levels pack an endpoint into
/// 22 bits (`bits[0:11] = ((int)coord + 0x400) * 2`, `bits[12:21] = objectId`), which
/// **quantises coordinates to 1 unit over roughly +/-1024 and caps ids at 1024 per list**,
/// though the format's `u16` triangle count permits more.
#[derive(Clone)]
pub struct TriangleSoup {
    vertices: Vec<Vec3>,
    triangles: Vec<[u32; 3]>,
    vertex_scalars: Vec<f32>,
    surface: Surface,
    collider: u32,
    bounds: Aabb,
    /// Built by the first query of this collider alone: a world walks one tree of its own
    /// over every collider's triangles and never asks for it.
    broadphase: OnceLock<Bvh>,
}

/// Without the tree: it follows from the rest and is there only once somebody asked, and the
/// network's fingerprint of a circuit is taken from this text.
impl core::fmt::Debug for TriangleSoup {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let Self {
            vertices,
            triangles,
            vertex_scalars,
            surface,
            collider,
            bounds,
            broadphase: _,
        } = self;
        f.debug_struct("TriangleSoup")
            .field("vertices", vertices)
            .field("triangles", triangles)
            .field("vertex_scalars", vertex_scalars)
            .field("surface", surface)
            .field("collider", collider)
            .field("bounds", bounds)
            .finish()
    }
}

impl TriangleSoup {
    /// Builds a collider from plain indexed geometry.
    ///
    /// `vertex_scalars` is the format's chunk 3, **per vertex** and possibly absent (pass an
    /// empty `Vec`; every hit then reports `1.0`). Triangles with indices outside `vertices`
    /// are **dropped**, so a malformed mesh cannot panic a race: the decoder is the place to
    /// reject bad geometry loudly, not a query at tick 40000.
    #[must_use]
    pub fn new(
        vertices: Vec<[f32; 3]>,
        triangles: Vec<[u32; 3]>,
        vertex_scalars: Vec<f32>,
        surface: Surface,
        collider: u32,
    ) -> Self {
        let vertices: Vec<Vec3> = vertices.into_iter().map(Vec3::from_array).collect();

        let count = vertices.len() as u32;
        let triangles: Vec<[u32; 3]> = triangles
            .into_iter()
            .filter(|tri| tri[0] < count && tri[1] < count && tri[2] < count)
            .collect();

        let mut bounds = Aabb::EMPTY;
        for vertex in &vertices {
            bounds.expand(*vertex);
        }

        Self {
            vertices,
            triangles,
            vertex_scalars,
            surface,
            collider,
            bounds,
            broadphase: OnceLock::new(),
        }
    }

    /// Each triangle's box, by triangle index.
    fn triangle_boxes(&self) -> impl Iterator<Item = Aabb> + '_ {
        self.triangles.iter().map(|tri| {
            let mut b = Aabb::EMPTY;
            for corner in tri {
                b.expand(self.vertices[*corner as usize]);
            }
            b
        })
    }

    fn tree(&self) -> &Bvh {
        self.broadphase
            .get_or_init(|| Bvh::build(self.triangle_boxes().collect()))
    }

    /// The surface tag every triangle in this collider carries.
    #[must_use]
    pub fn surface(&self) -> Surface {
        self.surface
    }

    /// This collider's index within its world.
    #[must_use]
    pub fn collider(&self) -> u32 {
        self.collider
    }

    /// How many triangles survived construction.
    #[must_use]
    pub fn triangle_count(&self) -> usize {
        self.triangles.len()
    }

    /// One triangle's three world-space corners, or `None` if out of range. Mirrors
    /// `oag_vex::collision::CollisionMesh::triangle`; lets a test aim a ship at *real* track
    /// geometry to see whether a shipped wall's winding, scale and normal survive the
    /// response law.
    #[must_use]
    pub fn triangle(&self, triangle: usize) -> Option<[Vec3; 3]> {
        let [a, b, c] = *self.triangles.get(triangle)?;
        Some([
            *self.vertices.get(a as usize)?,
            *self.vertices.get(b as usize)?,
            *self.vertices.get(c as usize)?,
        ])
    }

    /// The box around every vertex, or [`Aabb::EMPTY`] when there are none.
    #[must_use]
    pub fn bounds(&self) -> Aabb {
        self.bounds
    }

    /// The hit report for a triangle the segment crosses: its crossing recomputed, so
    /// every caller reports the same numbers for the same triangle.
    fn hit(&self, ray: Ray, index: u32) -> RaycastHit {
        let p0 = ray.origin;
        let p1 = ray.end();
        let [a, b, c] = self.corners(index);
        let hit = segment_triangle(p0, p1, a, b, c).expect("the segment crosses it");
        RaycastHit {
            point: p0 + (p1 - p0) * hit.t,
            normal: hit.normal.normalize_or_zero(),
            distance: hit.t * ray.length,
            surface: self.surface,
            vertex_scalar: self.triangle_scalar(self.triangles[index as usize]),
            collider: self.collider,
            triangle: Some([a, b, c]),
        }
    }

    /// One triangle's corners by index into `triangles`, which the broadphase hands out.
    fn corners(&self, index: u32) -> [Vec3; 3] {
        let [a, b, c] = self.triangles[index as usize];
        [
            self.vertices[a as usize],
            self.vertices[b as usize],
            self.vertices[c as usize],
        ]
    }

    /// Mean of a triangle's three per-vertex scalars, `1.0` when the mesh carries no chunk 3
    /// (as the original). Summed left to right and divided once, so the operation order is
    /// fixed.
    fn triangle_scalar(&self, tri: [u32; 3]) -> f32 {
        if self.vertex_scalars.is_empty() {
            return 1.0;
        }

        let at = |index: u32| -> f32 {
            self.vertex_scalars
                .get(index as usize)
                .copied()
                .unwrap_or(1.0)
        };

        (at(tri[0]) + at(tri[1]) + at(tri[2])) / 3.0
    }
}

impl Raycaster for TriangleSoup {
    fn raycast(&self, ray: Ray, skip: Option<u32>, include_reset: bool) -> Option<RaycastHit> {
        if skip == Some(self.collider) {
            return None;
        }
        if !include_reset && self.surface.is_skipped_by_default() {
            return None;
        }

        let p0 = ray.origin;
        let p1 = ray.end();

        let segment = Aabb::from_segment(p0, p1);
        if !segment.overlaps(&self.bounds) {
            return None;
        }

        // The scan's rule is "first strictly nearer in ascending index", which is the lowest
        // index among the equally near; the BVH visits in tree order, so say that outright.
        let mut nearest: Option<(f32, u32)> = None;
        self.tree().visit(&segment, |index| {
            let [a, b, c] = self.corners(index);
            let Some(hit) = segment_triangle(p0, p1, a, b, c) else {
                return;
            };
            let nearer = match nearest {
                Some((t, at)) => hit.t < t || (hit.t == t && index < at),
                None => true,
            };
            if nearer {
                nearest = Some((hit.t, index));
            }
        });

        nearest.map(|(_, index)| self.hit(ray, index))
    }

    /// Every triangle the segment crosses, in **ascending triangle index**: the order
    /// `Collision_BoxAgainstMesh` walks its candidates, with `raycast`'s traversal and rejects
    /// minus the nearest-hit comparison. Nothing is de-duplicated: two coplanar triangles both
    /// crossed report twice, as in the original.
    fn raycast_all(
        &self,
        ray: Ray,
        skip: Option<u32>,
        include_reset: bool,
        out: &mut [Option<RaycastHit>],
    ) -> usize {
        if skip == Some(self.collider) {
            return 0;
        }
        if !include_reset && self.surface.is_skipped_by_default() {
            return 0;
        }

        let p0 = ray.origin;
        let p1 = ray.end();

        let segment = Aabb::from_segment(p0, p1);
        if !segment.overlaps(&self.bounds) {
            return 0;
        }

        let candidates = Indices::overlapping(self.tree(), &segment);

        let mut found = 0;
        for &index in candidates.as_slice() {
            if found == out.len() {
                break;
            }
            let [a, b, c] = self.corners(index);
            if segment_triangle(p0, p1, a, b, c).is_none() {
                continue;
            }
            out[found] = Some(self.hit(ray, index));
            found += 1;
        }

        found
    }
}

/// The colliders that stand still.
///
/// Ordered storage, not a map: iteration order feeds the nearest-hit comparison and so
/// simulation state, and a `HashMap`'s order is unstable even between runs
/// (`docs/architecture/determinism.md`).
///
/// # Broadphase
///
/// A circuit is a couple of hundred colliders of at most 32 triangles each (`05_Track`:
/// 201), so a query that asked each collider in turn spent most of its time on colliders
/// its segment's box does not reach, and the two-level walk that replaced it (colliders,
/// then each collider's own tree) still spent most of its time walking. One [`Bvh`] over
/// every triangle of every collider hands a query exactly the triangles whose box the
/// segment's box overlaps - the candidates each collider's own walk would have produced,
/// since a triangle's box lies inside its collider's - numbered so that ascending order is
/// ascending collider, then ascending triangle: the order the scan asked them in. The
/// narrowphase and every comparison are the scan's, so every answer is the scan's.
#[derive(Debug, Clone, Default)]
pub struct Fixed {
    colliders: Vec<TriangleSoup>,
    tie: Tie,
    /// Built on the first query after the last [`CollisionWorld::push`].
    broadphase: OnceLock<Flat>,
}

/// Every collider a segment query can reach: the ones that stand still, and the parts that move.
///
/// The still half is shared by every copy, so a copy is a few words and a race holds one by
/// value. The moving half is there only with the `moving-parts` feature, and only on a track that
/// has parts: its colliders come after the still ones in every order.
#[derive(Debug, Clone, Default)]
pub struct CollisionWorld {
    fixed: Arc<Fixed>,
    #[cfg(feature = "moving-parts")]
    moving: Option<Arc<moving::Moving>>,
}

/// Which collider a ray reports when two are hit at the same distance, as a track with a `Floor`
/// laid under its magstrip on the same corners has it.
///
/// Both engines keep the first hit they meet (a strictly smaller distance replaces it), so the
/// order their broadphase lists the colliders in decides
/// (`docs/formats/collision.md`, "A floor under a magstrip").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tie {
    /// The collider added first: Pulse, whose query lists ids in ascending order.
    #[default]
    FirstCollider,
    /// The collider added last: Wipeout HD, whose query lists them in descending order.
    LastCollider,
}

impl Tie {
    /// The collider's place in the order the query meets them.
    fn rank(self, collider: usize) -> usize {
        match self {
            Self::FirstCollider => collider,
            Self::LastCollider => usize::MAX - collider,
        }
    }

    /// Whether a later collider's hit replaces an earlier one's in an ascending walk.
    fn replaces(self, later: f32, earlier: f32) -> bool {
        later < earlier || (self == Self::LastCollider && later == earlier)
    }
}

/// Every triangle of a world in one tree. Item `i` is triangle `i - first[c]` of
/// collider `c`, where `first[c] <= i < first[c + 1]`.
#[derive(Debug, Clone)]
struct Flat {
    tree: Bvh,
    /// The collider of each item.
    collider: Vec<u32>,
    /// Each collider's first item.
    first: Vec<u32>,
    /// The [`Surface::Reset`] colliders, ascending.
    resets: Vec<u32>,
    /// Every triangle of the [`Self::resets`] colliders in a tree of their own.
    reset_tree: Bvh,
    /// `(collider, triangle)` of each [`Self::reset_tree`] item.
    reset_items: Vec<(u32, u32)>,
}

impl Flat {
    fn build(colliders: &[TriangleSoup]) -> Self {
        let mut boxes = Vec::new();
        let mut collider = Vec::new();
        let mut first = Vec::with_capacity(colliders.len());
        for (index, soup) in colliders.iter().enumerate() {
            first.push(boxes.len() as u32);
            boxes.extend(soup.triangle_boxes());
            collider.extend(core::iter::repeat_n(index as u32, soup.triangles.len()));
        }
        let resets = colliders
            .iter()
            .enumerate()
            .filter(|(_, soup)| soup.surface == Surface::Reset)
            .map(|(index, _)| index as u32)
            .collect::<Vec<u32>>();
        let mut reset_boxes = Vec::new();
        let mut reset_items = Vec::new();
        for &index in &resets {
            let soup = &colliders[index as usize];
            reset_boxes.extend(soup.triangle_boxes());
            reset_items.extend((0..soup.triangles.len() as u32).map(|triangle| (index, triangle)));
        }
        Self {
            tree: Bvh::build(boxes),
            collider,
            first,
            resets,
            reset_tree: Bvh::build(reset_boxes),
            reset_items,
        }
    }

    /// `(collider, triangle)` of an item.
    fn item(&self, item: u32) -> (usize, u32) {
        let collider = self.collider[item as usize] as usize;
        (collider, item - self.first[collider])
    }
}

impl CollisionWorld {
    /// An empty world, which every query misses.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a collider that stands still, keeping the index it was built with.
    pub fn push(&mut self, collider: TriangleSoup) {
        #[cfg(feature = "moving-parts")]
        debug_assert!(
            self.moving.is_none(),
            "the parts are numbered after the ground"
        );
        let fixed = Arc::make_mut(&mut self.fixed);
        fixed.colliders.push(collider);
        fixed.broadphase = OnceLock::new();
    }

    /// This world, resolving equal distances by `tie`.
    #[must_use]
    pub fn with_tie(mut self, tie: Tie) -> Self {
        Arc::make_mut(&mut self.fixed).tie = tie;
        self
    }

    /// This world with `parts` that move, as they stand at tick 0. They take the collider indices
    /// after the still ones, in order.
    #[cfg(feature = "moving-parts")]
    #[must_use]
    pub fn with_parts(mut self, parts: Vec<moving::Part>) -> Self {
        let taken = self.colliders().iter().map(|soup| soup.collider + 1).max();
        self.moving = (!parts.is_empty())
            .then(|| Arc::new(moving::Moving::new(parts, taken.unwrap_or_default())));
        self
    }

    /// Puts every part where it stands at `tick`. `starts` holds the tick each trigger went off,
    /// for the parts that wait for one.
    #[cfg(feature = "moving-parts")]
    pub fn move_parts_to(&mut self, tick: u64, starts: &[Option<u64>]) {
        if let Some(moving) = &mut self.moving {
            Arc::make_mut(moving).move_to(tick, starts);
        }
    }

    /// The parts that move, in collider order.
    #[cfg(feature = "moving-parts")]
    #[must_use]
    pub fn parts(&self) -> &[moving::Part] {
        self.moving.as_ref().map_or(&[], |moving| moving.parts())
    }

    /// This world without its moving walls and with its moving floors as they start, whatever the
    /// tick: what a driver's line and speed are planned on.
    #[must_use]
    pub fn for_plans(&self) -> Self {
        let still = Self {
            fixed: Arc::clone(&self.fixed),
            #[cfg(feature = "moving-parts")]
            moving: None,
        };
        #[cfg(feature = "moving-parts")]
        if let Some(moving) = &self.moving {
            return still.with_parts(moving.floors());
        }
        still
    }

    /// Hands `each` the triangles of the parts that may meet `bounds`, where they stand now.
    pub fn moving_triangles(&self, bounds: &Aabb, each: impl FnMut(Surface, [Vec3; 3])) {
        #[cfg(feature = "moving-parts")]
        if let Some(moving) = &self.moving {
            return moving.triangles(bounds, each);
        }
        let _ = (bounds, each);
    }

    /// The colliders that stand still, which every copy of this world shares.
    #[must_use]
    pub fn fixed(&self) -> &Arc<Fixed> {
        &self.fixed
    }

    /// The colliders that stand still, in query order.
    #[must_use]
    pub fn colliders(&self) -> &[TriangleSoup] {
        &self.fixed.colliders
    }

    /// The nearest hit along `ray` among the [`Surface::Reset`] colliders alone, ignoring every
    /// other class.
    #[must_use]
    pub fn nearest_reset(&self, ray: Ray, skip: Option<u32>) -> Option<RaycastHit> {
        let mut out = [None];
        self.nearest_reset_each(&[ray], skip, &mut out);
        out[0]
    }

    /// Whether any `Reset` triangle's box meets `bounds`: where none does, no ray inside
    /// `bounds` has a [`Self::nearest_reset`].
    #[must_use]
    #[inline]
    pub fn reset_near(&self, bounds: &Aabb) -> bool {
        #[cfg(feature = "moving-parts")]
        if let Some(moving) = &self.moving
            && moving.reset_near(bounds)
        {
            return true;
        }
        self.fixed.reset_near(bounds)
    }

    /// [`Self::nearest_reset`] of each ray in `rays`, into the matching slot of `out`.
    #[inline]
    pub fn nearest_reset_each(
        &self,
        rays: &[Ray],
        skip: Option<u32>,
        out: &mut [Option<RaycastHit>],
    ) {
        self.fixed.nearest_reset_each(rays, skip, out);
        #[cfg(feature = "moving-parts")]
        if let Some(moving) = &self.moving {
            for (ray, slot) in rays.iter().zip(out) {
                *slot = moving.nearer_reset(*slot, *ray, skip, self.fixed.tie);
            }
        }
    }
}

impl Fixed {
    /// The [`Surface::Reset`] colliders, in query order: a contact test asks them every tick
    /// and the track's other colliders never.
    fn reset_colliders(&self) -> impl Iterator<Item = &TriangleSoup> {
        let flat = self.flat();
        flat.resets
            .iter()
            .map(|&index| &self.colliders[index as usize])
    }

    fn flat(&self) -> &Flat {
        self.broadphase.get_or_init(|| Flat::build(&self.colliders))
    }

    /// Whether any `Reset` triangle's box meets `bounds`: where none does, no ray inside
    /// `bounds` has a [`CollisionWorld::nearest_reset`].
    fn reset_near(&self, bounds: &Aabb) -> bool {
        let mut near = false;
        self.flat().reset_tree.visit(bounds, |_| near = true);
        near
    }

    /// [`CollisionWorld::nearest_reset`] of each ray in `rays`: [`Self::nearest_reset_ascending`]'s
    /// answers, from one walk of the reset colliders' own tree over the union of the rays' boxes,
    /// folded as [`Raycaster::raycast`] folds (see [`Nearest`]). A candidate is folded into each
    /// ray whose own box overlaps it, the candidates that ray's own walk would visit; a
    /// collider's box holds its triangles' boxes, so the box reject each collider made first
    /// removes no candidate the walk would hand out.
    fn nearest_reset_each(&self, rays: &[Ray], skip: Option<u32>, out: &mut [Option<RaycastHit>]) {
        const MOST: usize = 12;
        let rays = &rays[..rays.len().min(out.len())];
        let foldable = rays
            .iter()
            .all(|ray| ray.length >= 0.0 && ray.length.is_finite());
        if rays.len() > MOST || !foldable {
            for (ray, slot) in rays.iter().zip(out) {
                *slot = self.nearest_reset_ascending(*ray, skip);
            }
            return;
        }
        let mut ends = [(Vec3::ZERO, Vec3::ZERO); MOST];
        let mut segments = [Aabb::EMPTY; MOST];
        let mut union = Aabb::EMPTY;
        for (index, ray) in rays.iter().enumerate() {
            ends[index] = (ray.origin, ray.end());
            segments[index] = Aabb::from_segment(ray.origin, ray.end());
            union.expand(segments[index].min);
            union.expand(segments[index].max);
        }
        let flat = self.flat();
        let boxes = flat.reset_tree.boxes();
        let mut nearest: [Option<Nearest>; MOST] = [None; MOST];
        let mut unordered = [false; MOST];
        flat.reset_tree.visit(&union, |item| {
            let (collider, triangle) = flat.reset_items[item as usize];
            let soup = &self.colliders[collider as usize];
            if skip == Some(soup.collider) {
                return;
            }
            let item_box = &boxes[item as usize];
            let mut corners = None;
            for (index, ray) in rays.iter().enumerate() {
                if !segments[index].overlaps(item_box) {
                    continue;
                }
                let [a, b, c] = *corners.get_or_insert_with(|| soup.corners(triangle));
                let (p0, p1) = ends[index];
                let Some(hit) = segment_triangle(p0, p1, a, b, c) else {
                    continue;
                };
                if hit.t.is_nan() {
                    unordered[index] = true;
                    continue;
                }
                let candidate = Nearest {
                    distance: hit.t * ray.length,
                    rank: self.tie.rank(collider as usize),
                    collider: collider as usize,
                    t: hit.t,
                    triangle,
                };
                if nearest[index].is_none_or(|best| candidate.before(&best)) {
                    nearest[index] = Some(candidate);
                }
            }
        });
        for (index, (ray, slot)) in rays.iter().zip(out).enumerate() {
            *slot = if unordered[index] {
                self.nearest_reset_ascending(*ray, skip)
            } else {
                nearest[index].map(|best| self.colliders[best.collider].hit(*ray, best.triangle))
            };
        }
    }

    /// [`CollisionWorld::nearest_reset`] as the scan asks it: each reset collider in ascending order,
    /// its own nearest hit, and the strictly smaller distance across them (the world's [`Tie`]
    /// on equal ones). The reference, and the fallback for a ray the fold does not cover.
    fn nearest_reset_ascending(&self, ray: Ray, skip: Option<u32>) -> Option<RaycastHit> {
        let mut nearest: Option<RaycastHit> = None;
        for collider in self.reset_colliders() {
            // `include_reset` is set because the collider would otherwise skip itself.
            let Some(hit) = collider.raycast(ray, skip, true) else {
                continue;
            };
            if nearest.is_none_or(|best| self.tie.replaces(hit.distance, best.distance)) {
                nearest = Some(hit);
            }
        }
        nearest
    }

    /// The narrowphase of [`Raycaster::raycast_all`] over candidate items, in their order.
    #[inline]
    fn hits_among(
        &self,
        candidates: impl Iterator<Item = u32>,
        ray: Ray,
        skip: Option<u32>,
        include_reset: bool,
        out: &mut [Option<RaycastHit>],
    ) -> usize {
        let p0 = ray.origin;
        let p1 = ray.end();
        let flat = self.flat();
        let mut found = 0;
        for item in candidates {
            if found == out.len() {
                break;
            }
            let (collider, triangle) = flat.item(item);
            let soup = &self.colliders[collider];
            if !Self::asks(soup, skip, include_reset) {
                continue;
            }
            let [a, b, c] = soup.corners(triangle);
            if segment_triangle(p0, p1, a, b, c).is_none() {
                continue;
            }
            out[found] = Some(soup.hit(ray, triangle));
            found += 1;
        }
        found
    }

    /// Whether a query with these arguments asks this collider at all: the two rejects
    /// each [`TriangleSoup`] query makes before its walk.
    fn asks(soup: &TriangleSoup, skip: Option<u32>, include_reset: bool) -> bool {
        skip != Some(soup.collider) && (include_reset || !soup.surface.is_skipped_by_default())
    }

    /// [`Raycaster::raycast`] as the scan asks it: candidates in ascending collider, then
    /// triangle, each collider's nearest by the strictly smaller `t` (the lower triangle on a
    /// tie), then across colliders the strictly smaller distance (the world's [`Tie`] on equal
    /// ones).
    /// The unordered fold answers the same; this is its reference and its fallback for a ray
    /// the fold's argument does not cover.
    fn raycast_ascending(
        &self,
        ray: Ray,
        skip: Option<u32>,
        include_reset: bool,
    ) -> Option<RaycastHit> {
        let p0 = ray.origin;
        let p1 = ray.end();
        let segment = Aabb::from_segment(p0, p1);
        let flat = self.flat();
        let candidates = Indices::overlapping(&flat.tree, &segment);

        let mut nearest: Option<RaycastHit> = None;
        // The collider being walked and its nearest `(t, triangle)` so far.
        let mut walking: Option<(usize, Option<(f32, u32)>)> = None;
        let settle = |walking: Option<(usize, Option<(f32, u32)>)>,
                      nearest: &mut Option<RaycastHit>| {
            let Some((collider, Some((_, triangle)))) = walking else {
                return;
            };
            let hit = self.colliders[collider].hit(ray, triangle);
            let nearer = match nearest {
                Some(best) => self.tie.replaces(hit.distance, best.distance),
                None => true,
            };
            if nearer {
                *nearest = Some(hit);
            }
        };
        for &item in candidates.as_slice() {
            let (collider, triangle) = flat.item(item);
            let soup = &self.colliders[collider];
            if !Self::asks(soup, skip, include_reset) {
                continue;
            }
            if walking.is_none_or(|(at, _)| at != collider) {
                settle(walking, &mut nearest);
                walking = Some((collider, None));
            }
            let [a, b, c] = soup.corners(triangle);
            let Some(hit) = segment_triangle(p0, p1, a, b, c) else {
                continue;
            };
            if let Some((_, best)) = &mut walking {
                let nearer = match *best {
                    Some((t, at)) => hit.t < t || (hit.t == t && triangle < at),
                    None => true,
                };
                if nearer {
                    *best = Some((hit.t, triangle));
                }
            }
        }
        settle(walking, &mut nearest);

        nearest
    }
}

/// One candidate of [`Fixed`]'s nearest hit.
///
/// The scan picks each collider's least `(t, triangle)`, then the least `(distance, collider)`
/// of those. For a finite length that is not negative, `distance = t * length` never decreases
/// as `t` grows (rounding is monotone), so a collider's least `t` is also its least distance,
/// and the scan's answer is the least `(distance, rank, t, triangle)` over every candidate,
/// where the rank is the collider's under the world's [`Tie`]: a total order on non-`NaN`
/// values, which no visiting order can change.
#[derive(Clone, Copy)]
struct Nearest {
    distance: f32,
    rank: usize,
    collider: usize,
    t: f32,
    triangle: u32,
}

impl Nearest {
    fn before(&self, other: &Self) -> bool {
        if self.distance != other.distance {
            return self.distance < other.distance;
        }
        if self.rank != other.rank {
            return self.rank < other.rank;
        }
        if self.t != other.t {
            return self.t < other.t;
        }
        self.triangle < other.triangle
    }
}

impl Raycaster for Fixed {
    /// Nearest hit across every collider. Self-skipping and the [`Surface::Reset`] exclusion
    /// are each collider's business; the original applies both at the broadphase, the same
    /// thing one level up.
    ///
    /// The scan's two comparisons, kept apart: within a collider the strictly smaller `t`,
    /// the lower triangle on a tie ([`TriangleSoup::raycast`]); across colliders the
    /// strictly smaller distance, the world's [`Tie`] on equal ones.
    fn raycast(&self, ray: Ray, skip: Option<u32>, include_reset: bool) -> Option<RaycastHit> {
        let _span = crate::tick_span::enter(crate::tick_span::Part::Collision);
        // `t * length` is monotone in `t` only for a finite length that is not negative; any
        // other ray takes the scan's own order.
        if !(ray.length >= 0.0 && ray.length.is_finite()) {
            return self.raycast_ascending(ray, skip, include_reset);
        }
        let p0 = ray.origin;
        let p1 = ray.end();
        let segment = Aabb::from_segment(p0, p1);
        let flat = self.flat();
        let mut nearest: Option<Nearest> = None;
        let mut unordered = false;
        flat.tree.visit(&segment, |item| {
            let (collider, triangle) = flat.item(item);
            let soup = &self.colliders[collider];
            if !Self::asks(soup, skip, include_reset) {
                return;
            }
            let [a, b, c] = soup.corners(triangle);
            let Some(hit) = segment_triangle(p0, p1, a, b, c) else {
                return;
            };
            if hit.t.is_nan() {
                unordered = true;
                return;
            }
            let candidate = Nearest {
                distance: hit.t * ray.length,
                rank: self.tie.rank(collider),
                collider,
                t: hit.t,
                triangle,
            };
            if nearest.is_none_or(|best| candidate.before(&best)) {
                nearest = Some(candidate);
            }
        });
        if unordered {
            return self.raycast_ascending(ray, skip, include_reset);
        }
        nearest.map(|best| self.colliders[best.collider].hit(ray, best.triangle))
    }

    /// One walk over the union of the rays' boxes, each candidate folded into the nearest hit
    /// of every ray whose own box overlaps the candidate's: the candidates each ray's own walk
    /// would visit, since a box that overlaps a segment's box overlaps any box holding it, and
    /// the fold no visiting order changes ([`Nearest`]).
    fn raycast_each(
        &self,
        rays: &[Ray],
        skip: Option<u32>,
        include_reset: bool,
        out: &mut [Option<RaycastHit>],
    ) {
        const MOST: usize = 8;
        let rays = &rays[..rays.len().min(out.len())];
        let foldable = rays
            .iter()
            .all(|ray| ray.length >= 0.0 && ray.length.is_finite());
        if rays.len() < 2 || rays.len() > MOST || !foldable {
            for (ray, slot) in rays.iter().zip(out) {
                *slot = self.raycast(*ray, skip, include_reset);
            }
            return;
        }
        let mut ends = [(Vec3::ZERO, Vec3::ZERO); MOST];
        let mut segments = [Aabb::EMPTY; MOST];
        let mut union = Aabb::EMPTY;
        for (index, ray) in rays.iter().enumerate() {
            ends[index] = (ray.origin, ray.end());
            segments[index] = Aabb::from_segment(ray.origin, ray.end());
            union.expand(segments[index].min);
            union.expand(segments[index].max);
        }
        let flat = self.flat();
        let boxes = flat.tree.boxes();
        let mut nearest: [Option<Nearest>; MOST] = [None; MOST];
        let mut unordered = [false; MOST];
        flat.tree.visit(&union, |item| {
            let (collider, triangle) = flat.item(item);
            let soup = &self.colliders[collider];
            if !Self::asks(soup, skip, include_reset) {
                return;
            }
            let item_box = &boxes[item as usize];
            let mut corners = None;
            for (index, ray) in rays.iter().enumerate() {
                if !segments[index].overlaps(item_box) {
                    continue;
                }
                let [a, b, c] = *corners.get_or_insert_with(|| soup.corners(triangle));
                let (p0, p1) = ends[index];
                let Some(hit) = segment_triangle(p0, p1, a, b, c) else {
                    continue;
                };
                if hit.t.is_nan() {
                    unordered[index] = true;
                    continue;
                }
                let candidate = Nearest {
                    distance: hit.t * ray.length,
                    rank: self.tie.rank(collider),
                    collider,
                    t: hit.t,
                    triangle,
                };
                if nearest[index].is_none_or(|best| candidate.before(&best)) {
                    nearest[index] = Some(candidate);
                }
            }
        });
        for (index, (ray, slot)) in rays.iter().zip(out).enumerate() {
            *slot = if unordered[index] {
                self.raycast_ascending(*ray, skip, include_reset)
            } else {
                nearest[index].map(|best| self.colliders[best.collider].hit(*ray, best.triangle))
            };
        }
    }

    /// Every hit across every collider, in **ascending collider index** and, within one,
    /// ascending triangle index: the order [`Self::raycast`] already walks, which
    /// `crates/gameplay`'s loader keeps stable for a track.
    fn raycast_all(
        &self,
        ray: Ray,
        skip: Option<u32>,
        include_reset: bool,
        out: &mut [Option<RaycastHit>],
    ) -> usize {
        let segment = Aabb::from_segment(ray.origin, ray.end());
        let candidates = Indices::overlapping(&self.flat().tree, &segment);
        self.hits_among(
            candidates.as_slice().iter().copied(),
            ray,
            skip,
            include_reset,
            out,
        )
    }

    /// One walk for a batch: a triangle whose box overlaps a segment inside `bounds` overlaps
    /// `bounds`, so these candidates hold every ray's own.
    fn region(&self, bounds: &Aabb) -> Region {
        Region(Some(Indices::overlapping(&self.flat().tree, bounds)))
    }

    /// The region's candidates cut down to this segment's are the ones
    /// [`Indices::overlapping`] returns for it, still ascending.
    fn raycast_all_in(
        &self,
        region: &Region,
        ray: Ray,
        skip: Option<u32>,
        include_reset: bool,
        out: &mut [Option<RaycastHit>],
    ) -> usize {
        let Some(candidates) = &region.0 else {
            return self.raycast_all(ray, skip, include_reset, out);
        };
        let segment = Aabb::from_segment(ray.origin, ray.end());
        let boxes = self.flat().tree.boxes();
        let own = candidates
            .as_slice()
            .iter()
            .copied()
            .filter(|&item| segment.overlaps(&boxes[item as usize]));
        self.hits_among(own, ray, skip, include_reset, out)
    }
}

/// The still half's answers, and the moving half's folded in where there is one.
impl Raycaster for CollisionWorld {
    #[inline]
    fn raycast(&self, ray: Ray, skip: Option<u32>, include_reset: bool) -> Option<RaycastHit> {
        #[cfg(feature = "moving-parts")]
        if let Some(moving) = &self.moving {
            let nearest = self.fixed.raycast(ray, skip, include_reset);
            return moving.nearer(nearest, ray, skip, include_reset, self.fixed.tie);
        }
        self.fixed.raycast(ray, skip, include_reset)
    }

    #[inline]
    fn raycast_each(
        &self,
        rays: &[Ray],
        skip: Option<u32>,
        include_reset: bool,
        out: &mut [Option<RaycastHit>],
    ) {
        self.fixed.raycast_each(rays, skip, include_reset, out);
        #[cfg(feature = "moving-parts")]
        if let Some(moving) = &self.moving {
            for (ray, slot) in rays.iter().zip(out) {
                *slot = moving.nearer(*slot, *ray, skip, include_reset, self.fixed.tie);
            }
        }
    }

    #[inline]
    fn raycast_all(
        &self,
        ray: Ray,
        skip: Option<u32>,
        include_reset: bool,
        out: &mut [Option<RaycastHit>],
    ) -> usize {
        #[cfg(feature = "moving-parts")]
        if let Some(moving) = &self.moving {
            let found = self.fixed.raycast_all(ray, skip, include_reset, out);
            return moving.append_all(ray, skip, include_reset, out, found);
        }
        self.fixed.raycast_all(ray, skip, include_reset, out)
    }

    /// The still half's candidates: the moving one is asked by each ray.
    #[inline]
    fn region(&self, bounds: &Aabb) -> Region {
        self.fixed.region(bounds)
    }

    #[inline]
    fn raycast_all_in(
        &self,
        region: &Region,
        ray: Ray,
        skip: Option<u32>,
        include_reset: bool,
        out: &mut [Option<RaycastHit>],
    ) -> usize {
        #[cfg(feature = "moving-parts")]
        if let Some(moving) = &self.moving {
            let found = (self.fixed).raycast_all_in(region, ray, skip, include_reset, out);
            return moving.append_all(ray, skip, include_reset, out, found);
        }
        (self.fixed).raycast_all_in(region, ray, skip, include_reset, out)
    }

    #[cfg(feature = "moving-parts")]
    #[inline]
    fn moves(&self) -> bool {
        self.moving.is_some()
    }

    #[cfg(feature = "moving-parts")]
    fn moves_near(&self, bounds: &Aabb) -> bool {
        self.moving
            .as_ref()
            .is_some_and(|moving| moving.near(bounds))
    }

    #[cfg(feature = "moving-parts")]
    fn motion(&self, collider: u32, point: Vec3) -> Option<moving::Motion> {
        self.moving.as_ref()?.motion(collider, point)
    }

    #[cfg(feature = "moving-parts")]
    fn came_through(&self, from: Vec3, to: Vec3, skip: Option<u32>) -> Option<RaycastHit> {
        self.moving.as_ref()?.came_through(from, to, skip)
    }

    #[cfg(feature = "moving-parts")]
    fn stands_between(&self, from: Vec3, to: Vec3, skip: Option<u32>) -> Option<RaycastHit> {
        moving::nearest_faced(&*self.fixed, moving::toward(from, to)?, skip)
    }
}

#[cfg(test)]
mod tests;
