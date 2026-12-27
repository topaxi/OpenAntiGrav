//! One authored airbrake flap.
//!
//! Split out of `mesh.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py`; a move, with no behaviour change.

use oag_core::math::{Mat4, Vec3};
use oag_vex::vex;

use super::GpuVertex;

/// One authored airbrake flap: which vertices are its own, and what it hinges
/// about.
///
/// The flap is **not** a separate model. `Airbrake` (`0x3c5`) sits between a
/// `Transform` and a `Mesh` in `Ship.vex`, so its geometry is already in the
/// ship's buffers with everything else, and pulling it out into its own
/// `Drawable` would duplicate the ship's whole texture set for two meshes.
/// What it needs instead is for its own vertices to move, which is what
/// [`Self::vertices`] is for - see `Flap::deflect`.
#[derive(Debug, Clone, PartialEq)]
pub struct Flap {
    /// This flap's vertices, as a range into [`super::Model::vertices`].
    ///
    /// Contiguous because the builder appends one mesh node's vertices at a
    /// time and an `Airbrake`'s mesh children are consecutive: one on six
    /// teams, two on Feisar and Triakis (the flap, then its `underbrake_flash`),
    /// whose spans the builder joins. A child that did not follow its sibling
    /// would need a list here.
    pub vertices: std::ops::Range<u32>,
    /// The hinge's pose in model space: the enclosing `Transform`'s composed
    /// world matrix.
    ///
    /// The locator, not the flap. Its two instances are mirror images in X
    /// (`+1.5246` and `-1.5246` on Assegai), which is what makes the sides
    /// rotate oppositely without either angle being negated by hand.
    pub hinge: Mat4,
}

/// The model-space transform that swings a flap by `angle` radians about `hinge`
/// ([`Flap::deflect`]'s law, for a renderer that holds its flaps another way).
#[must_use]
pub fn swing_about(hinge: Mat4, angle: f32) -> Mat4 {
    // Stowed is the common case and has to be *exact*: `H * I * H^-1` is only identity to
    // about `1e-7`, which would leave a closed flap permanently a fraction of a unit off the
    // hull it was authored against.
    if angle == 0.0 {
        return Mat4::IDENTITY;
    }
    hinge * Mat4::from_rotation_x(angle) * hinge.inverse()
}

impl Flap {
    /// Records `node`'s vertices as part of an airbrake flap, when it is one.
    ///
    /// A flap is a `Mesh` whose parent is an `Airbrake` node, and its hinge is
    /// the `Airbrake`'s own parent: the locator `Transform` that carries the
    /// 4x4. `anchors` holds that pose (no ship authors an `Anim Transform`, so
    /// with no anchor above it `Anchored::local` *is* the world matrix).
    ///
    /// Left and right by the artists' own node names (`Airbrake_Left`,
    /// `Airbrake_Right`), not by the sign of a translation. `span` is the
    /// node's vertices in the model being built; a second mesh under the same
    /// `Airbrake` (Feisar's and Triakis's `underbrake_flash`) extends the
    /// first's span, since a builder appends a node at a time.
    ///
    /// Version-keyed through `classes.airbrake`, so a `.vex` version whose
    /// class id is unrecovered leaves a ship with no flaps.
    pub(super) fn collect(
        airbrakes: &mut [Option<Self>; 2],
        nodes: &[vex::Node],
        classes: vex::classes::Classes,
        anchors: &[vex::Anchored],
        node: &vex::Node,
        span: std::ops::Range<u32>,
    ) {
        if span.is_empty() {
            return;
        }
        let Some((side, hinge)) = Self::hinge_of(nodes, classes, anchors, node) else {
            return;
        };
        Self::record(&mut airbrakes[side], span, hinge);
    }

    /// The side (`0` left, `1` right) and hinge of a mesh under an `Airbrake` node.
    #[must_use]
    pub fn hinge_of(
        nodes: &[vex::Node],
        classes: vex::classes::Classes,
        anchors: &[vex::Anchored],
        node: &vex::Node,
    ) -> Option<(usize, Mat4)> {
        let brake = node.parent?;
        if Some(nodes.get(brake)?.class_id) != classes.airbrake {
            return None;
        }
        let hinge = nodes[brake].parent?;
        let side = side_of(&nodes[brake])?;
        Some((side, Mat4::from_cols_array(&anchors[hinge].local)))
    }

    /// A hull's flap hinges and where each side's mesh rests (the centre of its batches'
    /// bounds), for a reader that places a flap without building a [`super::Model`].
    #[must_use]
    pub fn sites(data: &[u8]) -> [Option<(Mat4, Vec3)>; 2] {
        let mut sites: [Option<(Mat4, Vec3, f32)>; 2] = [None, None];
        let (Ok(nodes), Ok(classes)) = (vex::nodes(data), vex::classes_of(data)) else {
            return [None, None];
        };
        let world = vex::world_transforms(data, &nodes);
        let anchors = vex::anim_anchors(data, &nodes);
        for (index, node) in nodes.iter().enumerate() {
            if Some(node.class_id) != classes.mesh {
                continue;
            }
            let Some((side, hinge)) = Self::hinge_of(&nodes, classes, &anchors, node) else {
                continue;
            };
            let place = Mat4::from_cols_array(&world[index]);
            let Some(centre) = Self::centre_of(&data[node.payload()], place) else {
                continue;
            };
            let site = sites[side].get_or_insert((hinge, Vec3::ZERO, 0.0));
            site.1 += centre;
            site.2 += 1.0;
        }
        sites.map(|site| site.map(|(hinge, sum, many)| (hinge, sum / many)))
    }

    /// The centre of a mesh's batch bounds under `place`.
    #[must_use]
    pub fn centre_of(payload: &[u8], place: Mat4) -> Option<Vec3> {
        let (mut low, mut high) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for list in [0, 1] {
            for span in vex::mesh_batch_spans(payload, list).ok()? {
                low = low.min(Vec3::from(span.batch.bounds.0));
                high = high.max(Vec3::from(span.batch.bounds.1));
            }
        }
        (low.x <= high.x).then(|| place.transform_point3((low + high) * 0.5))
    }

    /// Whether a flap resting at `have` with no hinge is still in its hinge's own space: it
    /// lands nearer `want`, the race hull's flap, once carried through `hinge`.
    #[must_use]
    pub fn seats(hinge: Mat4, have: Vec3, want: Vec3) -> bool {
        (hinge.transform_point3(have) - want).length() < (have - want).length()
    }

    /// Adds `span` to `slot`: the flap's first vertices, or an extension of
    /// them when it begins where they end (a second mesh under the same flap,
    /// since a builder appends one mesh at a time).
    pub(super) fn record(slot: &mut Option<Self>, span: std::ops::Range<u32>, hinge: Mat4) {
        match slot {
            Some(flap) if flap.vertices.end == span.start => flap.vertices.end = span.end,
            slot => {
                *slot = Some(Self {
                    vertices: span,
                    hinge,
                })
            }
        }
    }

    /// The model-space transform that swings this flap by `angle` radians.
    ///
    /// `hinge * R * hinge^-1`, because the builder has already baked every
    /// ancestor transform into the vertices ([`super::build_with_textures`]
    /// composes the tree through `vex::world_transforms`). Rotating the
    /// baked vertices directly would swing them about the model's origin
    /// instead of the hinge, which on Assegai is 6.2 units behind it.
    ///
    /// # The axis is recovered, from a live read
    ///
    /// The `Airbrake` node's payload is **zero bytes** and its class
    /// descriptor carries no handler, so the file does not say which way the
    /// flap turns and class-id dispatch has no per-class function to read it
    /// out of. What that search missed is a per-instance handler reached
    /// indirectly (the same shape `Exhaust_Update` has - no direct callers
    /// either): a live PPSSPP session with a read watchpoint on the graphics
    /// deflection state found `Airbrake_Update`, whose raw VFPU disassembly
    /// builds `(1,0,0,0)`/`(0,cos,sin,0)`/`(0,-sin,cos,0)`/`(0,0,0,1)` -
    /// local X, row-major. Confidence 90; see
    /// `docs/ghidra/functions/psp-pulse-usa/ship-parts.md`'s "recovered from
    /// a live read" section for the disassembly and the watchpoint counts.
    /// The mirrored hinges still take care of the sign, and everything else
    /// was already recovered - the hinge pose, the deflection in radians and
    /// both rates.
    #[must_use]
    pub fn deflect(&self, angle: f32) -> Mat4 {
        swing_about(self.hinge, angle)
    }

    /// This flap's vertices swung by `angle` radians, into `out` (cleared
    /// first), and where in `vertices` they belong - `None` when the flap's
    /// range is not inside `vertices`.
    ///
    /// **The one swing both draws of a flap use.** The hull's base draw
    /// (`Drawable::deflect_airbrakes`) and the extra pass's copy of the same
    /// vertices (`shine::write`) call this, because the original draws both
    /// under the *same node matrix*: in three recorded GE lists the flap's
    /// `TEXMAPMODE` 2 PRIM carries a world matrix equal, to the last digit, to
    /// its ordinary twin's and different from `shipShape`'s. Positions and
    /// normals are rotated from `vertices` as given - never from a previous
    /// frame - so a second caller reproduces the first bit for bit.
    pub fn swung(
        &self,
        vertices: &[GpuVertex],
        angle: f32,
        out: &mut Vec<GpuVertex>,
    ) -> Option<std::ops::Range<usize>> {
        let span = self.vertices.start as usize..self.vertices.end as usize;
        let base = vertices.get(span.clone())?;
        let swing = self.deflect(angle);
        out.clear();
        out.extend(base.iter().map(|v| moved(&swing, v)));
        Some(span)
    }

    /// Seats a flap whose vertices are in its hinge's own space: bakes `hinge`
    /// into them and records it as this flap's hinge, so the flap sits where
    /// the race model's does at rest and [`Self::swung`] turns it about the
    /// same pivot.
    ///
    /// For a hull whose file carries the flap with no locator above it: every
    /// Pulse `ship_FE.vex` hangs `AirBrake_Left`/`AirBrake_Right` straight
    /// under its turntable `Anim Transform`, so the builder had no hinge to
    /// bake and left the flap at the model origin, mid-hull. Positions and
    /// normals go through the same [`moved`] a swing uses. A no-op when the
    /// flap already has a hinge (the race hull's), so a second call cannot
    /// place it twice.
    pub fn seat(&mut self, vertices: &mut [GpuVertex], hinge: Mat4) {
        if self.hinge != Mat4::IDENTITY {
            return;
        }
        let span = self.vertices.start as usize..self.vertices.end as usize;
        if let Some(own) = vertices.get_mut(span) {
            for v in own {
                *v = moved(&hinge, v);
            }
        }
        self.hinge = hinge;
    }

    /// Moves this flap's vertices from the hinge they were baked about onto `hinge`, which
    /// becomes the one a swing turns about. Positions, normals and tangents are carried.
    fn rehinge(&mut self, vertices: &mut [GpuVertex], hinge: Mat4) {
        let carry = hinge * self.hinge.inverse();
        let span = self.vertices.start as usize..self.vertices.end as usize;
        for v in vertices.get_mut(span).into_iter().flatten() {
            *v = moved(&carry, v);
            if v.tangent != 0 {
                let [x, y, z, w] = v.tangent.to_le_bytes();
                let unit = |b: u8| f32::from(b) / 255.0 * 2.0 - 1.0;
                let turned = carry.transform_vector3(Vec3::new(unit(x), unit(y), unit(z)));
                let byte = |c: f32| ((c * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
                v.tangent = u32::from_le_bytes([byte(turned.x), byte(turned.y), byte(turned.z), w]);
            }
        }
        self.hinge = hinge;
    }
}

impl super::Model {
    /// Gives this model's airbrake flaps `race`'s hinges and rest placement, side for side, and
    /// says how many sides it did (`0` to `2`).
    ///
    /// The front-end hull is the race hull's twin without the hinge locators, so its flaps
    /// carry no hinge. How their vertices were authored varies: Pulse's PSP files keep each flap
    /// in its hinge's own space ([`Flap::seat`] carries it through the race hinge, after which
    /// every vertex is within 0.002 units of the race flap's), and some PS2 files already hold the flap
    /// in model space, where moving it again would throw it off the hull. Which of the two a
    /// flap is comes from where its centroid lies against the race flap's, before and after
    /// the hinge; an already placed flap only adopts the hinge, so a swing turns about the right
    /// pivot. A side either model lacks is left as it is.
    pub fn seat_flaps_on(&mut self, race: &Self) -> usize {
        let mut seated = 0;
        for (own, theirs) in self.airbrakes.iter_mut().zip(&race.airbrakes) {
            let (Some(own), Some(theirs)) = (own, theirs) else {
                continue;
            };
            if own.hinge != Mat4::IDENTITY {
                continue;
            }
            let (Some(have), Some(want)) = (
                centroid(&self.vertices, &own.vertices),
                centroid(&race.vertices, &theirs.vertices),
            ) else {
                continue;
            };
            if Flap::seats(theirs.hinge, have, want) {
                own.seat(&mut self.vertices, theirs.hinge);
            } else {
                own.hinge = theirs.hinge;
            }
            seated += 1;
        }
        seated
    }

    /// Puts each flap on the hinge the hull's own `.vex` authors, carrying its vertices with it,
    /// and says how many sides it found (`0` to `2`).
    ///
    /// 2048's and Omega's `.rcsmodel` poses each flap node where the artists' scene happened to
    /// hold it, and the `.vex` locator under the `Airbrake` is the stowed hinge, as on HD
    /// ([`Flap::collect`]). Every hull agrees within a degree but Omega's shared Zone hull,
    /// whose nodes are pitched 45 degrees out: without this its flaps stay raised for the whole
    /// race (`docs/physics/grid-state.md`, "The Zone hull's flaps"). A side either file lacks is
    /// left as it is.
    pub fn seat_flaps_on_vex(&mut self, vex_blob: &[u8]) -> usize {
        let (Ok(nodes), Ok(classes)) = (vex::nodes(vex_blob), vex::classes_of(vex_blob)) else {
            return 0;
        };
        // World matrices, not [`vex::anim_anchors`]: the locator is an `Anim Transform`, which
        // anchoring leaves unbaked, and these vertices are already baked into model space.
        let world = vex::world_transforms(vex_blob, &nodes);
        let mut seated = 0;
        for brake in &nodes {
            if Some(brake.class_id) != classes.airbrake {
                continue;
            }
            let (Some(side), Some(hinge)) = (side_of(brake), brake.parent) else {
                continue;
            };
            let Some(flap) = &mut self.airbrakes[side] else {
                continue;
            };
            flap.rehinge(&mut self.vertices, Mat4::from_cols_array(&world[hinge]));
            seated += 1;
        }
        seated
    }
}

/// Which side an `Airbrake` node is, by the artists' own name. A Maya namespace
/// (`andy_ship:AirBrake_left`, PS2's Triakis race hull) is not part of the side.
fn side_of(brake: &vex::Node) -> Option<usize> {
    let name = brake.name.as_deref().unwrap_or_default();
    let name = name.rsplit(':').next().unwrap_or(name);
    if name.eq_ignore_ascii_case("Airbrake_Left") {
        Some(0)
    } else if name.eq_ignore_ascii_case("Airbrake_Right") {
        Some(1)
    } else {
        None
    }
}

/// The mean position of `span` of `vertices`, or `None` for an empty or out-of-range span.
fn centroid(vertices: &[GpuVertex], span: &std::ops::Range<u32>) -> Option<Vec3> {
    let own = vertices.get(span.start as usize..span.end as usize)?;
    (!own.is_empty()).then(|| {
        own.iter()
            .map(|v| Vec3::from_array(v.position))
            .sum::<Vec3>()
            / own.len() as f32
    })
}

/// `vertex` with its position and normal carried through `matrix`: the one
/// transform a swing ([`Flap::swung`]) and a seating ([`Flap::seat`]) share.
fn moved(matrix: &Mat4, vertex: &GpuVertex) -> GpuVertex {
    let mut out = *vertex;
    out.position = matrix
        .transform_point3(Vec3::from_array(vertex.position))
        .to_array();
    out.normal = matrix
        .transform_vector3(Vec3::from_array(vertex.normal))
        .to_array();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use oag_core::math::Vec3;

    /// A hinge a couple of units out to one side, tilted so the test cannot
    /// pass by accident on an axis-aligned matrix.
    fn flap(x: f32) -> Flap {
        Flap {
            vertices: 0..1,
            hinge: Mat4::from_translation(Vec3::new(x, -0.5, -6.0)) * Mat4::from_rotation_y(0.3),
        }
    }

    /// A stowed flap must be exactly where the builder put it.
    ///
    /// Exactly, not nearly: the rest position is written back every frame from
    /// the model's own vertices, so any drift here would be visible as a flap
    /// that never quite closes.
    #[test]
    fn a_zero_deflection_moves_nothing() {
        assert_eq!(flap(1.5).deflect(0.0), Mat4::IDENTITY);
    }

    /// The hinge itself is the one point that does not move.
    ///
    /// This is the whole reason `deflect` is `hinge * R * hinge^-1` rather than
    /// a bare rotation: the vertices arrive with every ancestor transform
    /// already baked in, so rotating them directly would swing the flap about
    /// the model's origin - six units away on a real ship - and tear it off the
    /// hull.
    #[test]
    fn the_hinge_point_stays_put() {
        let flap = flap(1.5);
        let pivot = flap.hinge.w_axis.truncate();
        let moved = flap.deflect(0.5).transform_point3(pivot);
        assert!(
            (moved - pivot).length() < 1e-5,
            "the hinge moved to {moved:?} from {pivot:?}"
        );
    }

    /// Mirrored hinges swing the two sides apart, with one angle for both.
    ///
    /// The sides are never negated by hand anywhere: `Race` feeds both flaps
    /// the same positive deflection and the opposition comes entirely from the
    /// locators being mirror images, which
    /// `tests/airbrake_flaps_ground_truth.rs` confirms on all eight teams.
    ///
    /// **The opposition is in `x` and only in `x`**, which is worth pinning
    /// rather than assuming - an earlier version of this test looked for it in
    /// `z` and failed. Conjugating by a reflection mirrors the whole motion, so
    /// two flaps swing *apart* sideways while rising and sweeping identically:
    /// exactly what a symmetric pair of airbrakes does, and not what a naive
    /// "negate the angle on one side" would give.
    #[test]
    fn mirrored_hinges_swing_the_two_sides_apart() {
        // The artists' mirror, as a conjugation, rather than a sign flip on the
        // translation alone: a real locator's rotation is mirrored too.
        let mirror = Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0));
        let left = flap(1.5);
        let right = Flap {
            vertices: left.vertices.clone(),
            hinge: mirror * left.hinge * mirror,
        };

        let point = Vec3::new(0.0, 0.0, -6.0);
        let moved_left = left.deflect(0.4).transform_point3(point) - point;
        let moved_right = right.deflect(0.4).transform_point3(point) - point;

        assert!(
            moved_left.x.abs() > 1e-3,
            "the fixture does not move sideways at all: {moved_left:?}"
        );
        assert!(
            moved_left.x.signum() != moved_right.x.signum(),
            "both sides swung the same way in x: {moved_left:?} and {moved_right:?}"
        );
        assert!(
            (moved_left.y - moved_right.y).abs() < 1e-5
                && (moved_left.z - moved_right.z).abs() < 1e-5,
            "a mirrored pair must rise and sweep alike: {moved_left:?} and {moved_right:?}"
        );
    }

    fn vertex(position: [f32; 3], normal: [f32; 3]) -> GpuVertex {
        GpuVertex {
            quake: 0.0,
            position,
            normal,
            colour: [1.0; 4],
            texcoord: [0.0; 2],
            lightmap_texcoord: [0.0; 2],
            lit: 1.0,
            anim: 0,
            xform: 0,
            sun_mask: 1.0,
            slots: crate::mesh::slots::DEFAULT,
            specular_exponent: crate::mesh::DEFAULT_SPECULAR_EXPONENT,
            glow: 0.0,
            texcoord2: [0.0; 2],
            tangent: 0,
            depth_bias: 0.0,
        }
    }

    /// A flap authored in hinge space is carried through the hinge, normal included, and
    /// remembers the hinge; seating it again moves nothing.
    #[test]
    fn seating_carries_the_flap_through_its_hinge_once() {
        let hinge = Mat4::from_translation(Vec3::new(1.5, -0.5, -6.0)) * Mat4::from_rotation_x(3.0);
        let mut flap = Flap {
            vertices: 1..2,
            hinge: Mat4::IDENTITY,
        };
        let mut vertices = vec![
            vertex([9.0, 9.0, 9.0], [0.0, 1.0, 0.0]),
            vertex([0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
        ];
        flap.seat(&mut vertices, hinge);
        let want = hinge.transform_point3(Vec3::new(0.0, 0.0, 1.0));
        let got = Vec3::from_array(vertices[1].position);
        assert!((got - want).length() < 1e-5, "{got:?} is not {want:?}");
        let normal = Vec3::from_array(vertices[1].normal);
        assert!(
            normal.y < 0.0,
            "the 3 rad roll turns the normal over: {normal:?}"
        );
        assert_eq!(
            vertices[0].position,
            [9.0, 9.0, 9.0],
            "a vertex outside the span"
        );
        assert_eq!(flap.hinge, hinge);
        let once = vertices[1].position;
        flap.seat(&mut vertices, hinge);
        assert_eq!(
            vertices[1].position, once,
            "a seated flap is not placed twice"
        );
    }
}
