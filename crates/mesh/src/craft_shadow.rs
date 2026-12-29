//! A craft's `original`-tier shadow as geometry: the authored occluder hull projected onto the
//! road, and the placement and fade a shadow is cast with. No GPU: `oag_render::shadow` draws
//! it, and so does a port with its own renderer (`docs/rendering/shadows.md`).

use oag_core::math::{Mat4, Vec3};
use oag_vex::shadow_occluder::{Occluder, OutlineScratch};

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

/// Room for one hull's silhouette as cast, in triangles, before [`HullShape::lay_on`].
///
/// The most measured on a drawn craft hull is 74, on Pure; Pulse's reach 42 on PSP and 62 on
/// PS2, in up to 7 rings (`docs/rendering/shadows.md`, "Room for a full field's hulls").
/// The margin above that is **chosen, not measured**.
pub const MAX_CAST_TRIANGLES: usize = 96;

/// Room for one hull's vertices as [`HullShape::append_to`] writes them once laid on the road,
/// where each cast triangle is four.
pub const MAX_LAID_VERTICES: usize = MAX_CAST_TRIANGLES * 4 * 3;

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
    let mut shape = HullShape::default();
    let rings = shape.cast(cast);
    shape.append_to(cast.darkness(), out);
    rings
}

/// A hull's shadow as distinct points and the triangles over them, and the lists it is worked
/// out in: kept by a caller that casts every tick, so a warm one casts a hull without
/// allocating. [`Self::cast`] starts it anew.
#[derive(Debug, Default)]
pub struct HullShape {
    /// The surface's unit normal, every point's own.
    normal: Vec3,
    points: Vec<Vec3>,
    triangles: Vec<[u32; 3]>,
    outline: OutlineScratch,
    flat: Vec<[f32; 2]>,
    ears: Vec<[usize; 3]>,
    remaining: Vec<(usize, [f32; 2])>,
    /// The points as [`Self::lay_on`] found them.
    planar: Vec<Vec3>,
    /// The triangles as it found them.
    coarse: Vec<[u32; 3]>,
    /// Which point is the middle of the edge between two others, or [`UNASKED`].
    middles: Vec<u32>,
}

/// An edge no triangle has asked the middle of yet.
const UNASKED: u32 = u32::MAX;

impl HullShape {
    /// The shape's points, each once, in world space.
    #[must_use]
    pub fn points(&self) -> &[Vec3] {
        &self.points
    }

    /// The triangles over [`Self::points`].
    #[must_use]
    pub fn triangles(&self) -> &[[u32; 3]] {
        &self.triangles
    }

    /// Lays `cast` on the plane it lands on, as [`hull_triangles`] says, and returns how many
    /// rings it has.
    pub fn cast(&mut self, cast: &Cast) -> usize {
        let mut outline = std::mem::take(&mut self.outline);
        outline.forget();
        let rings = self.cast_again(cast, &mut outline);
        self.outline = outline;
        rings
    }

    /// [`Self::cast`] for a caller that keeps an `outline` for each of its hulls, new or last
    /// used for this one ([`Occluder::outline_again`]).
    pub fn cast_again(&mut self, cast: &Cast, outline: &mut OutlineScratch) -> usize {
        self.points.clear();
        self.triangles.clear();
        let normal = cast.normal.normalize_or_zero();
        self.normal = normal;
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
        let lift = normal * LIFT;
        let (right, up) = normal.any_orthonormal_pair();
        let mut rings = 0;
        cast.hull.outline_again(local_axis.to_array(), outline);
        for ring in outline.rings() {
            let first = self.points.len();
            self.points.extend(ring.iter().map(|slot| {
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
            let projected = &mut self.points[first..];
            if projected.len() < 3 || projected.iter().any(|p| !p.is_finite()) {
                self.points.truncate(first);
                continue;
            }
            // **Ear clipping, not a fan**, and the difference is the whole picture.
            // A craft's silhouette is not convex - it has a long thin nose whose
            // outline doubles back on itself as a sliver - so a fan from the ring's
            // centroid produces overlapping and inverted triangles. Measured on
            // Assegai's own hull: a 22-edge ring enclosing 27 square units drew as
            // a crumpled star a couple of units across. Ear clipping fills exactly
            // the ring's interior, once.
            self.flat.clear();
            self.flat.extend(
                projected
                    .iter()
                    .map(|point| [point.dot(right), point.dot(up)]),
            );
            ear_clip(&self.flat, &mut self.ears, &mut self.remaining);
            for point in projected {
                *point += lift;
            }
            self.triangles.extend(
                self.ears
                    .iter()
                    .map(|ear| ear.map(|corner| (first + corner) as u32)),
            );
            rings += 1;
        }
        rings
    }

    /// Lays the cast shape on the road that is actually under it, rather than on
    /// the single plane the craft's own cast found.
    ///
    /// [`Self::cast`] projects every vertex onto one plane, the plane of the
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
    /// road?", and is asked once for each point. Each triangle is split once at its edge
    /// midpoints, because a flat triangle over a concave road is buried between its own
    /// vertices however well they are placed (a fitted triangle still measured
    /// 0.12 buried at its centre), and every point is then moved to [`LIFT`]
    /// above the road. A point `floor` has no answer for stays where it was; how
    /// far `floor` looks is its own bound, so that a deck overhead is not mistaken
    /// for the road.
    ///
    /// A shared edge's midpoint is the same point in both triangles it belongs to,
    /// so the surface it makes has no crack.
    pub fn lay_on(&mut self, mut floor: impl FnMut(Vec3, Vec3) -> Option<f32>) {
        let Self {
            normal,
            points,
            triangles,
            planar,
            coarse,
            middles,
            ..
        } = self;
        let normal = *normal;
        let mut place = |at: Vec3| match floor(at, normal) {
            Some(above) => at + normal * (above + LIFT),
            None => at,
        };
        std::mem::swap(points, planar);
        std::mem::swap(triangles, coarse);
        points.clear();
        triangles.clear();
        points.extend(planar.iter().map(|&at| place(at)));
        let distinct = planar.len();
        middles.clear();
        middles.resize(distinct * distinct, UNASKED);
        for &[a, b, c] in coarse.iter() {
            let [ab, bc, ca] = [(a, b), (b, c), (c, a)].map(|(from, to)| {
                let middle = &mut middles[from.min(to) as usize * distinct + from.max(to) as usize];
                if *middle == UNASKED {
                    *middle = points.len() as u32;
                    points.push(place(planar[from as usize].midpoint(planar[to as usize])));
                }
                *middle
            });
            triangles.extend([[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]]);
        }
    }

    /// Appends the triangles to `out`, three vertices each, black at `darkness`.
    pub fn append_to(&self, darkness: f32, out: &mut Vec<GpuVertex>) {
        let like = GpuVertex {
            normal: self.normal.to_array(),
            colour: [0.0, 0.0, 0.0, darkness],
            // Centre of the solid texture: coverage is 1 everywhere on it, so
            // the shape is the polygon rather than an image. See
            // `Pipeline::new`.
            texcoord: [0.5, 0.5],
            lit: DEPTH_PULL,
            ..bytemuck::Zeroable::zeroed()
        };
        out.extend(self.triangles.as_flattened().iter().map(|&at| GpuVertex {
            position: self.points[at as usize].to_array(),
            ..like
        }));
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
fn ear_clip(
    points: &[[f32; 2]],
    out: &mut Vec<[usize; 3]>,
    remaining: &mut Vec<(usize, [f32; 2])>,
) {
    out.clear();
    remaining.clear();
    if points.len() < 3 {
        return;
    }
    let cross = |o: [f32; 2], a: [f32; 2], b: [f32; 2]| {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    };
    let area: f32 = (0..points.len())
        .map(|i| {
            let a = points[i];
            let b = points[(i + 1) % points.len()];
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    // The ring's own winding: an ear is a corner that turns the same way the
    // polygon does, and the two windings do occur - a silhouette comes out
    // wound by the faces that produced it. Swapping the axes turns one into
    // the other: it negates every cross product and rounds none differently.
    let backward = area < 0.0;
    remaining.extend(
        points
            .iter()
            .map(|&[x, y]| if backward { [y, x] } else { [x, y] })
            .enumerate(),
    );
    while remaining.len() > 3 {
        let last = remaining.len() - 1;
        let mut ear = None;
        for at in 0..=last {
            let (previous, a) = remaining[if at == 0 { last } else { at - 1 }];
            let (current, b) = remaining[at];
            let (next, c) = remaining[if at == last { 0 } else { at + 1 }];
            // Convex in the polygon's own winding, and empty: no other vertex
            // of the ring inside the candidate ear.
            if cross(a, b, c) <= 0.0 {
                continue;
            }
            // Its long side first: most of the ring lies beyond that.
            let inside = remaining.iter().any(|&(other, p)| {
                cross(c, a, p) >= 0.0
                    && cross(a, b, p) >= 0.0
                    && cross(b, c, p) >= 0.0
                    && other != previous
                    && other != current
                    && other != next
            });
            if !inside {
                ear = Some((at, [previous, current, next]));
                break;
            }
        }
        let Some((at, ear)) = ear else {
            // No ear anywhere: fan what is left rather than leaving a hole.
            break;
        };
        out.push(ear);
        remaining.remove(at);
    }
    for at in 1..remaining.len().saturating_sub(1) {
        out.push([remaining[0].0, remaining[at].0, remaining[at + 1].0]);
    }
}

#[cfg(test)]
mod tests;
