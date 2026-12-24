//! The HD lineage's Missile ribbons in a race: each of a missile's two heads lays a
//! short straight stub and a helix, both [`oag_fx::fat_line`] elements, a node a
//! tick while the missile flies, and they age out after it. The law is
//! `oag_fx::fat_line`'s; this is the pools, the ownership and the assets.
//!
//! Render-side state, like [`crate::rocket_smoke`]'s: nothing here reaches
//! [`oag_gameplay::World`] or a state hash. Only a title whose
//! [`oag_title::weapons::WeaponModels::missile_trail`] is set and whose texture and
//! ramp load draws it: HD, 2048 and Omega.

#[cfg(feature = "view")]
use crate::RaceView;
#[cfg(feature = "view")]
use crate::SimRace;
use oag_core::math::Vec3;
use oag_fx::exhaust::FlareTexture;
use oag_fx::fat_line::{Ribbon, Spec};
#[cfg(feature = "view")]
use oag_fx::leach_strip::Phase;
use oag_fx::rocket_smoke::OpacityRamp;
use oag_mesh::mesh::GpuVertex;
use oag_title::weapons::{FatLineSpec, HeadOrbit, MissileTrail, WeaponModels};
use oag_weapons::projectile::{MAX_FLIGHT_SECONDS, MAX_PROJECTILES};

use crate::Race;
use crate::rocket_smoke::rocket_rows;
use crate::weapon_poses::missile_flare_anchors;

/// Elements in each of the two pools a missile draws from: `RibbonEffects` pools
/// `+0x50` (stubs) and `+0x68` (helices) both hold six
/// (`docs/ghidra/functions/ps3-hdfury-eu/missile-ribbon.md`). A missile fired
/// while a pool is full flies without that element, as the original's acquire
/// fails.
pub const POOL: usize = 6;

/// What the Missile's ribbons draw with: the material's texture, the opacity
/// ramp the helix's alpha reads, and the title's element config the scene sizes
/// its buffer from.
#[derive(Debug, Clone)]
pub struct MissileSmokeAssets {
    pub texture: FlareTexture,
    pub ramp: OpacityRamp,
    /// The title's config, with [`MissileTrail::blast_streak`] cleared where its texture
    /// did not load.
    pub trail: MissileTrail,
    /// The explosion's streak texture ([`MissileTrail::blast_streak`]); it loads, or
    /// fails, apart from the ribbons' own.
    pub streak_texture: Option<FlareTexture>,
    /// The LeachBeam launch element's texture ([`MissileTrail::leach_launch`]).
    pub launch_texture: Option<FlareTexture>,
}

/// Reads the title's [`WeaponModels::missile_trail`] texture, taking the ramp the
/// Rocket's load already read (one global table in the original), and reporting
/// what it found or why nothing draws.
pub(crate) fn load(
    archives: &mut oag_assets::Archives,
    models: &WeaponModels,
    ramp: Option<&OpacityRamp>,
    report: &mut Vec<String>,
) -> Option<MissileSmokeAssets> {
    let mut trail = models.missile_trail?;
    let platform = archives.layout.platform;
    let mut decode = |name: &str| {
        archives
            .read_name(name)
            .ok()
            .and_then(|blob| crate::load::magstrip_wake::decode(&blob, platform))
    };
    let texture = decode(trail.texture);
    let Some((texture, ramp)) = texture.zip(ramp.cloned()) else {
        report.push(format!(
            "missile ribbons: {} or the opacity ramp missing or unreadable - nothing draws",
            trail.texture
        ));
        return None;
    };
    report.push(format!(
        "missile ribbons: {} {}x{}",
        trail.texture, texture.width, texture.height
    ));
    let streak_texture = trail.blast_streak.and_then(|streak| {
        let decoded = decode(streak.texture);
        match &decoded {
            Some(texture) => report.push(format!(
                "missile explosion streaks: {} {}x{}, {} elements",
                streak.texture, texture.width, texture.height, streak.pool
            )),
            None => report.push(format!(
                "missile explosion streaks: {} missing or unreadable - they do not draw",
                streak.texture
            )),
        }
        decoded
    });
    if streak_texture.is_none() {
        trail.blast_streak = None;
    }
    let launch_texture = trail.leach_launch.and_then(|launch| {
        let decoded = decode(launch.texture);
        match &decoded {
            Some(texture) => report.push(format!(
                "leach launch element: {} {}x{}",
                launch.texture, texture.width, texture.height
            )),
            None => report.push(format!(
                "leach launch element: {} missing or unreadable - it does not draw",
                launch.texture
            )),
        }
        decoded
    });
    if launch_texture.is_none() {
        trail.leach_launch = None;
    }
    Some(MissileSmokeAssets {
        texture,
        ramp,
        trail,
        streak_texture,
        launch_texture,
    })
}

/// The two heads at `age` seconds, on the orbit [`HeadOrbit`] describes.
fn orbit_anchors(
    orbit: HeadOrbit,
    position: Vec3,
    right: Vec3,
    up: Vec3,
    age: f32,
) -> (Vec3, Vec3) {
    let radius = orbit.radius * (age / orbit.ramp).min(1.0);
    let (sin, cos) = (age * orbit.rate).sin_cos();
    let offset = right * (radius * sin) + up * (radius * cos);
    (position + offset, position - offset)
}

/// Where a missile flying at `position` has its two heads, `flight` seconds in.
fn head_anchors(
    trail: &MissileTrail,
    projectile: &oag_weapons::projectile::Projectile,
    position: Vec3,
    right: Vec3,
    up: Vec3,
    flight: f32,
) -> (Vec3, Vec3) {
    match trail.head_orbit {
        Some(orbit) => orbit_anchors(orbit, position, right, up, flight),
        None => missile_flare_anchors(position, projectile.velocity, flight),
    }
}

pub(crate) fn spec(spec: FatLineSpec) -> Spec {
    Spec {
        width: spec.width,
        lifetime: spec.lifetime,
        u_per_unit: spec.u_per_unit,
        chains: spec.chains as usize,
        capacity: spec.capacity as usize,
        phase_step: spec.phase_step,
        radius: spec.radius,
        ramp: spec.ramp,
    }
}

/// The pool slots a missile's two heads took, `(stub, helix)` each; `None` where
/// the pool was full.
type HeadRibbons = [(Option<usize>, Option<usize>); 2];

/// Which ribbons a projectile slot's missile owns, keyed by the age it was last
/// seen at so a new missile in a reused slot is told from the old one.
#[derive(Debug, Clone, Copy)]
struct Owner {
    age: f32,
    heads: HeadRibbons,
}

/// The two pools, and which missile owns each element.
#[derive(Debug, Clone)]
pub(crate) struct Smoke {
    trail: MissileTrail,
    stubs: [Option<Ribbon>; POOL],
    helices: [Option<Ribbon>; POOL],
    owners: [Option<Owner>; MAX_PROJECTILES],
    /// The LeachBeam's launch element, the pool of one
    /// ([`MissileTrail::leach_launch`]).
    launch: Option<Ribbon>,
}

fn acquire(pool: &mut [Option<Ribbon>; POOL], spec: Spec, colour: [f32; 3]) -> Option<usize> {
    let free = pool.iter().position(Option::is_none)?;
    pool[free] = Some(Ribbon::new(spec).tinted(colour));
    Some(free)
}

impl Smoke {
    pub(crate) fn new(trail: MissileTrail) -> Self {
        Self {
            trail,
            stubs: std::array::from_fn(|_| None),
            helices: std::array::from_fn(|_| None),
            owners: [None; MAX_PROJECTILES],
            launch: None,
        }
    }

    /// Live elements, owned or ageing out.
    #[must_use]
    pub(crate) fn live(&self) -> usize {
        self.stubs.iter().flatten().count() + self.helices.iter().flatten().count()
    }

    /// Whether the launch element is alive, owned or ageing out.
    #[must_use]
    pub(crate) fn launch_live(&self) -> bool {
        self.launch.is_some()
    }
}

impl Race {
    /// The two heads of a flying missile drawn at `position`, as the ribbons place them.
    pub(crate) fn missile_head_points(
        &self,
        projectile: &oag_weapons::projectile::Projectile,
        position: Vec3,
    ) -> impl Iterator<Item = Vec3> {
        let forward = projectile.velocity.normalize_or_zero();
        let (right, up) = rocket_rows(forward, projectile.surface);
        let flight = MAX_FLIGHT_SECONDS - projectile.lifetime;
        let (a, b) = match self.view.missile_smoke.as_ref() {
            Some(smoke) => head_anchors(&smoke.trail, projectile, position, right, up, flight),
            None => missile_flare_anchors(position, projectile.velocity, flight),
        };
        [a, b].into_iter()
    }

    /// Every live element's triangle list, built for a camera at `eye`, alphas
    /// from `ramp`. Empty where the title draws no Missile ribbons.
    #[must_use]
    pub fn missile_smoke_vertices(&self, eye: Vec3, ramp: &OpacityRamp) -> Vec<GpuVertex> {
        let mut out = Vec::new();
        if let Some(smoke) = &self.view.missile_smoke {
            for ribbon in smoke.stubs.iter().chain(&smoke.helices).flatten() {
                ribbon.extend_vertices(&mut out, eye, ramp);
            }
        }
        out
    }

    /// The LeachBeam launch element's triangle list for a camera at `eye`. Empty where the
    /// title draws none.
    #[must_use]
    pub(crate) fn leach_launch_vertices(&self, eye: Vec3, ramp: &OpacityRamp) -> Vec<GpuVertex> {
        let mut out = Vec::new();
        if let Some(ribbon) = self
            .view
            .missile_smoke
            .as_ref()
            .and_then(|s| s.launch.as_ref())
        {
            ribbon.extend_vertices(&mut out, eye, ramp);
        }
        out
    }

    /// Whether the LeachBeam launch element is alive.
    #[must_use]
    pub fn leach_launch_live(&self) -> bool {
        self.view
            .missile_smoke
            .as_ref()
            .is_some_and(Smoke::launch_live)
    }

    /// How many elements are alive, owned or ageing out.
    #[must_use]
    pub fn missile_smoke_live(&self) -> usize {
        self.view.missile_smoke.as_ref().map_or(0, Smoke::live)
    }
}

#[cfg(feature = "view")]
impl Race {
    /// `LeachBeam_Update`'s state 2 (`0x811e9984`): while the ball flies, the first
    /// [`oag_fx::leach_strip::BALL_SECONDS`] of a beam, a node at the ball's place, which
    /// is `1 - 2.5 age` of the way along the strip from the target (0) to the shooter (1).
    /// Nothing is laid where the title draws no strip to put the ball on.
    pub(crate) fn push_leach_launch(&mut self) {
        let Some(launch) = self
            .view
            .missile_smoke
            .as_ref()
            .and_then(|smoke| smoke.trail.leach_launch)
        else {
            return;
        };
        let mut points = Vec::new();
        for beam in self.core.sim.world.leach_beams.iter().flatten() {
            if beam.kind == oag_weapons::projectile::leach_beam::Kind::Locked
                && matches!(oag_fx::leach_strip::Phase::at(beam.age), Phase::Ball)
            {
                let fraction = 1.0 - beam.age / oag_fx::leach_strip::BALL_SECONDS;
                points.extend(self.leach_ball_on_strip(*beam, fraction));
            }
        }
        let Some(smoke) = self.view.missile_smoke.as_mut() else {
            return;
        };
        for point in points {
            let ribbon = smoke
                .launch
                .get_or_insert_with(|| Ribbon::new(spec(launch.line)));
            ribbon.push(point, Vec3::Z, Vec3::Y, launch.scale);
        }
    }
}

#[cfg(feature = "view")]
impl RaceView {
    /// One tick of every missile's ribbons: `Missile`'s update pushes a node into
    /// each of its four elements at the two heads' places, then
    /// `RibbonEffects_UpdatePools` ages every element and frees the empty ones.
    ///
    /// The heads sit on [`missile_flare_anchors`] and the basis is the velocity's
    /// ([`rocket_rows`]): **chosen, not measured**, as the head model's own placement
    /// is (`Race::missile_head_model_matrices`); the original's stores its two
    /// matrices at `missile + 0xf0` and `+0x130` (`0x0011e640`, unread).
    pub(crate) fn advance_missile_smoke(&mut self, core: &SimRace) {
        let dt = core.sim.dt;
        let Some(smoke) = self.missile_smoke.as_mut() else {
            return;
        };
        let (stub, helix) = (spec(smoke.trail.stub), spec(smoke.trail.helix));
        for (slot, projectile) in core.sim.world.projectiles.slots.iter().enumerate() {
            if projectile.kind != Some(oag_tables::weapons::Weapon::Missile) {
                smoke.owners[slot] = None;
                continue;
            }
            let fresh = smoke.owners[slot].is_none_or(|owner| projectile.age < owner.age);
            if fresh {
                let mut heads: HeadRibbons = [(None, None); 2];
                for head in &mut heads {
                    *head = (
                        acquire(&mut smoke.stubs, stub, smoke.trail.colours[0]),
                        acquire(&mut smoke.helices, helix, smoke.trail.colours[1]),
                    );
                }
                smoke.owners[slot] = Some(Owner {
                    age: projectile.age,
                    heads,
                });
            }
            let Some(owner) = smoke.owners[slot].as_mut() else {
                continue;
            };
            owner.age = projectile.age;
            let Some(forward) = projectile.velocity.try_normalize() else {
                continue;
            };
            let (right, up) = rocket_rows(forward, projectile.surface);
            let flight = MAX_FLIGHT_SECONDS - projectile.lifetime;
            let (a, b) = head_anchors(
                &smoke.trail,
                projectile,
                projectile.position,
                right,
                up,
                flight,
            );
            for (head, anchor) in owner.heads.iter().zip([a, b]) {
                let (stub, helix) = *head;
                if let Some(ribbon) = stub.and_then(|i| smoke.stubs[i].as_mut()) {
                    ribbon.push(anchor, forward, up, 1.0);
                }
                if let Some(ribbon) = helix.and_then(|i| smoke.helices[i].as_mut()) {
                    ribbon.push(anchor, forward, up, 1.0);
                }
            }
        }
        if let Some(live) = smoke.launch.as_mut() {
            live.advance(dt);
            if live.is_empty() {
                smoke.launch = None;
            }
        }
        for pool in [&mut smoke.stubs, &mut smoke.helices] {
            for element in pool.iter_mut() {
                if let Some(live) = element.as_mut() {
                    live.advance(dt);
                    if live.is_empty() {
                        *element = None;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The heads ride opposite each other about the path, the radius opening from zero to
    /// its full value over the orbit's ramp.
    #[test]
    fn the_heads_orbit_opens_from_the_path() {
        let orbit = HeadOrbit {
            radius: 2.0,
            ramp: 0.5,
            rate: 15.0,
        };
        let at = |age| orbit_anchors(orbit, Vec3::ONE, Vec3::X, Vec3::Y, age);
        assert_eq!(at(0.0), (Vec3::ONE, Vec3::ONE));
        let (a, b) = at(0.25);
        assert!(((a - Vec3::ONE).length() - 1.0).abs() < 1e-6, "half open");
        assert!(((a + b) * 0.5 - Vec3::ONE).length() < 1e-6, "opposite");
        for age in [0.5, 2.0] {
            let (a, b) = at(age);
            assert!(((a - Vec3::ONE).length() - 2.0).abs() < 1e-5, "full");
            assert!((a - b).length() > 3.9);
        }
    }
}
