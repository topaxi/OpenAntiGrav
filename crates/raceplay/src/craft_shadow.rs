//! The half of [`oag_mesh::craft_shadow`] that needs the collision world: where each craft's
//! shadow falls, and how far the road stands under each point of it.
//!
//! **Presentation, not simulation.** Nothing here writes `World`, nothing here
//! is hashed, and a shadow that placed itself differently on two machines
//! would move no state - which is why the query runs at draw time from the
//! pose the tick left behind, rather than being recorded during the step. See
//! `docs/architecture/determinism.md`.

use oag_core::math::{Mat4, Vec3};
use oag_mesh::craft_shadow::{
    Cast, FADE_REACH, HullScratch, Placement, conform_to_floor_with, fade, hull_triangles_with,
};
use oag_mesh::mesh::GpuVertex;
use oag_physics::collide::{Aabb, Ray, RaycastHit, Raycaster, Surface};
use oag_vex::shadow_occluder::Occluder;

use crate::RaceSim;

mod floor;

/// How many hits one downward cast may return.
///
/// The cast has to see past a non-hoverable surface rather than stopping at
/// it: a craft beside a wall gets the *wall* from a nearest-hit query, and its
/// shadow would stand up the wall's face. Four is the same order
/// `oag_physics::wall`'s own per-probe buffer uses, and one cast down through
/// the road never approaches it.
const MAX_HITS: usize = 4;

/// How far past the ground's own height the original throws a craft's shadow, in units
/// (`docs/ghidra/functions/psp-pure-usa/shadow-occluder.md`, "The law").
const THROW_PAST: f32 = 10.0;

/// How far from a point the cast of [`RaceSim::floor_above`] can reach.
const FLOOR_SPAN: f32 = 2.0;

/// What [`RaceSim::cast_hull`] works in, kept from hull to hull and tick to tick.
#[derive(Debug, Default)]
pub struct CastScratch {
    /// The projected hull's part, for a caller that leaves the shadow on its plane.
    pub hull: HullScratch,
    floor: floor::FloorPatch,
}

/// The cast that asks how far the road stands above `at` along the unit `normal`.
fn floor_ray(at: Vec3, normal: Vec3) -> Ray {
    Ray::new(at + normal, -normal, 3.0)
}

/// The direction the `shadow` locator of the circuit in `track_blob` throws every craft's
/// shadow, with its darkness written into each of `hulls`; `None` for a circuit with no locator
/// (every Pulse one), where the shadow falls along [`oag_pulse::shadow::WORLD_AXIS`] at each
/// hull's own darkness (`docs/rendering/shadows.md`, "Pure's craft").
pub fn take_locator(
    hulls: &mut [Option<Occluder>],
    track_blob: &[u8],
    report: &mut Vec<String>,
) -> Option<[f32; 3]> {
    if hulls.iter().all(Option::is_none) {
        return None;
    }
    let light = oag_vex::track_shadow::ShadowLight::of_model(track_blob)?;
    for hull in hulls.iter_mut().flatten() {
        hull.darkness = light.darkness;
    }
    report.push(format!(
        "craft shadows: {:.2} dark along {:?}, the circuit's own",
        light.darkness, light.direction
    ));
    Some(light.direction)
}

/// How far along the unit `along` (pointing down) a craft `ride` high throws its shadow.
fn throw_reach(ride: f32, along: Vec3) -> f32 {
    (ride + THROW_PAST) / -along.y
}

impl RaceSim {
    /// A sphere that holds the hull shadow of the craft in `slot` wherever the road under it is,
    /// for a view test: a craft just outside the picture can throw its shadow into it. `hull` is
    /// the radius of a sphere about the craft that holds its hull.
    #[must_use]
    pub fn hull_shadow_room(&self, axis: Vec3, slot: usize, hull: f32) -> (Vec3, f32) {
        let ship = &self.world.ships[slot];
        let position = ship.physics.body.position;
        let along = axis.normalize_or_zero();
        if along.y >= 0.0 {
            return (position, hull);
        }
        let reach = throw_reach(
            oag_physics::hover::target_height(
                &ship.handling,
                ship.physics.mag_lock_blend,
                ship.physics.slowdown_timer,
            ),
            along,
        );
        (
            position + along * (reach * 0.5),
            reach * 0.5 + hull * (1.0 + 1.0 / -along.y),
        )
    }

    /// The `blob` tier's placements. `Race::shadow_placements` with the craft's body read through `body`
    /// instead of the draw alpha: `ship_tick_body` for the placements of this tick
    /// exactly, which is what a cache of the hull gather is built from.
    #[must_use]
    pub fn shadow_placements_of(
        &self,
        body: impl Fn(usize) -> oag_physics::Body,
        wreck_gone: impl Fn(usize) -> bool,
    ) -> Vec<Placement> {
        let mut out = Vec::with_capacity(self.world.ship_count as usize);
        for slot in 0..self.world.ship_count as usize {
            let ship = &self.world.ships[slot];
            // A wreck the big blast squashed casts nothing.
            if !ship.in_world() || wreck_gone(slot) {
                continue;
            }
            // The body as this draw places it, so the blob stays under a hull
            // drawn between ticks - see `between_ticks`.
            let body = &body(slot);
            let up = body.up();
            // The craft's own hover target - the height its spring holds it
            // at, and so the height its shadow is full strength at. The disc's
            // number by way of `oag_physics::hover`; what is ours is the span
            // past it the shadow fades over.
            let ride = oag_physics::hover::target_height(
                &ship.handling,
                ship.physics.mag_lock_blend,
                ship.physics.slowdown_timer,
            );
            // Cast past the hover reach, because the shadow outlives contact:
            // a craft off a jump is well above anything the spring still
            // finds, and a cast that stopped there would cut the shadow off at
            // full strength.
            let reach = ride * FADE_REACH;
            // Cast along the craft's **own** down axis rather than world
            // gravity, the same choice `hover::probe` documents: it is what
            // makes a magstrip and an inverted section work at all.
            let ray = Ray::new(body.position, -up, reach);
            let Some(hit) = self.nearest_floor(ray) else {
                continue;
            };
            debug_assert!(matches!(hit.surface, Surface::Floor | Surface::MagFloor));
            let height = (body.position - hit.point).dot(up);
            let strength = fade(height, ride);
            if strength <= 0.0 {
                continue;
            }
            // The hull's own footprint, straight off `<Misc>` and **not**
            // through the `0.75` global `oag_physics::wall::hull_extent`
            // applies: that scale builds the collision box, and what casts a
            // shadow is the model a player sees. The two numbers agree on the
            // craft's size - Feisar's `<Misc>` length is 13.0 against a drawn
            // bounding radius of 6.45 - so the unscaled one is the one that
            // matches the hull on screen.
            out.push(Placement {
                contact: hit.point,
                normal: hit.normal,
                forward: body.forward(),
                half_length: ship.handling.dimensions.length * 0.5,
                half_width: ship.handling.dimensions.width * 0.5,
                strength,
                silhouette: slot,
            });
        }
        out
    }

    /// Where each craft's authored hull throws its shadow along the world direction `axis`: the
    /// first hoverable surface that way, which is the road under the craft on level ground, what
    /// lies below a wall it flies on, and nothing inside a loop.
    ///
    /// **At full strength whatever the height**, as the original draws it: its volume ends
    /// [`THROW_PAST`] beyond the craft's height over the road and has no fade
    /// (`docs/ghidra/functions/psp-pure-usa/shadow-occluder.md`, "The craft's hull"). That height
    /// is taken as the craft's ride height, **chosen, not measured** for a craft in the air.
    #[must_use]
    pub fn hull_placements_of(
        &self,
        axis: Vec3,
        body: impl Fn(usize) -> oag_physics::Body,
        wreck_gone: impl Fn(usize) -> bool,
    ) -> Vec<Placement> {
        let along = axis.normalize_or_zero();
        if along.y >= 0.0 {
            return Vec::new();
        }
        (0..self.world.ship_count as usize)
            .filter(|&slot| self.world.ships[slot].in_world() && !wreck_gone(slot))
            .filter_map(|slot| {
                let handling = &self.world.ships[slot].handling;
                let physics = &self.world.ships[slot].physics;
                let body = body(slot);
                let ride = oag_physics::hover::target_height(
                    handling,
                    physics.mag_lock_blend,
                    physics.slowdown_timer,
                );
                let hit = self.nearest_floor(Ray::new(
                    body.position,
                    along,
                    throw_reach(ride, along),
                ))?;
                Some(Placement {
                    contact: hit.point,
                    normal: hit.normal,
                    forward: body.forward(),
                    half_length: handling.dimensions.length * 0.5,
                    half_width: handling.dimensions.width * 0.5,
                    strength: 1.0,
                    silhouette: slot,
                })
            })
            .collect()
    }

    /// The nearest hoverable surface along `ray`: a wall in front of it is seen past.
    fn nearest_floor(&self, ray: Ray) -> Option<RaycastHit> {
        // `None` for the skip: no craft is a collider in this world, so there is no self-hit
        // to avoid.
        let mut hits = [None; MAX_HITS];
        let found = self.collision.raycast_all(ray, None, false, &mut hits);
        // `raycast_all` returns storage order, not a distance sort.
        hits.into_iter()
            .flatten()
            .take(found)
            .filter(|hit| hit.surface.is_hoverable())
            .min_by(|a, b| a.distance.total_cmp(&b.distance))
    }

    /// How far the circuit's own nearest hoverable floor stands above `at`,
    /// measured along `normal` - negative when it lies below.
    ///
    /// Looks a unit above and two below, which is what bounds [`oag_mesh::craft_shadow::conform_to_floor`]. `None` where no floor is in that
    /// span. The question a shadow polygon asks of the road it is laid over:
    /// anything positive is the road in front of it.
    #[must_use]
    pub fn floor_above(&self, at: Vec3, normal: Vec3) -> Option<f32> {
        let n = normal.normalize_or_zero();
        self.nearest_floor(floor_ray(at, n))
            .map(|hit| (hit.point - at).dot(n))
    }

    /// One placed craft's authored hull, cast from the craft at `model` along `axis` and laid
    /// on the road there, appended to `out`. `placement` is one of [`Self::hull_placements_of`]'s.
    pub fn cast_hull(
        &self,
        hull: &Occluder,
        model: Mat4,
        axis: Vec3,
        placement: &Placement,
        out: &mut Vec<GpuVertex>,
        scratch: &mut CastScratch,
    ) {
        let CastScratch {
            hull: scratch,
            floor,
        } = scratch;
        let first = out.len();
        hull_triangles_with(
            &Cast {
                hull,
                model,
                axis,
                contact: placement.contact,
                normal: placement.normal,
                strength: placement.strength,
            },
            out,
            scratch,
        );
        // One walk for the whole hull: every cast below stands within a few units of it.
        let mut bounds = Aabb::EMPTY;
        for vertex in &out[first..] {
            let at = Vec3::from_array(vertex.position);
            bounds.expand(at - Vec3::splat(FLOOR_SPAN));
            bounds.expand(at + Vec3::splat(FLOOR_SPAN));
        }
        floor.gather(&self.collision, &bounds);
        conform_to_floor_with(
            out,
            first,
            |at, normal| {
                let n = normal.normalize_or_zero();
                let met = floor.nearest_floor(floor_ray(at, n))?;
                Some((met - at).dot(n))
            },
            scratch,
        );
    }
}
