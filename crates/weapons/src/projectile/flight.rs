//! One tick of flight for everything in the pool that flies: the surface probe,
//! the travel sweep, the bounce, the guidance and the reaping.
//!
//! This is [`Projectiles::advance`] alone, split from `projectile.rs` to stay
//! under the 1,000-line ratchet.

use super::missile::LaidCharge;
use super::{
    FALL_ACCELERATION, FlightLaws, FloorArms, Impact, ImpactSound, KMH_PER_UNIT_PER_SECOND,
    LaunchScale, MAX_FLIGHT_SECONDS, MAX_PROJECTILES, OwnCraftProbe, PlasmaFall, Projectile,
    Projectiles, RIDE_HEIGHT, RocketOpenAir, SweepHit, TriggerRadii, any_box_blocks, cannon,
    disruptor, launch_normal, mine, missile, nearest_hit, nearest_hull, plasma, rocket, shuriken,
};
use crate::Craft;
use oag_core::math::Vec3;
use oag_physics::cage::Containment;
use oag_physics::{Ray, Raycaster, Surface};
use oag_tables::weapons::Weapon;

impl Projectiles {
    /// Flies every projectile one tick and reports what stopped.
    ///
    /// The result is indexed by slot: `Some` where a projectile ended this tick.
    ///
    /// Each tick tests the swept segment, as [`oag_physics::reset::contact`] does:
    /// a rocket covers about twenty units a tick, so a point test would pass
    /// through a wall. Wall and hull are both tested and the nearer wins. The
    /// owner's own hull is excluded outright (a straight shot cannot come back),
    /// which removes the launch frame's self-hit without a grace period.
    ///
    /// `cage` is the track's collision cage where the title runs one (`None`
    /// elsewhere): a probe or a travel sweep that ends outside it is the
    /// original's collision code `4`, taken before the surface class.
    ///
    /// `laws` is how the title's weapons probe and write their velocity on a floor and in
    /// open air ([`FlightLaws`]; a bare [`FloorArms`] converts). `own_craft` is how a probe treats a craft's box
    /// ([`OwnCraftProbe`]). `plasma_release` is how fast a Plasma bolt leaves the node
    /// ([`LaunchScale`]).
    // One table block per weapon that flies at an authored speed, plus the cage and
    // the title's flight laws.
    #[allow(clippy::too_many_arguments)]
    pub fn advance<R: Raycaster + ?Sized, S: Craft>(
        &mut self,
        dt: f32,
        raycaster: &R,
        cage: Option<&dyn Containment>,
        ships: &[S],
        missile: Option<&oag_tables::weapons::MissileStats>,
        plasma: Option<&oag_tables::weapons::PlasmaStats>,
        disruptor: Option<&oag_tables::weapons::DisruptorStats>,
        trigger_radii: TriggerRadii,
        class: &str,
        laws: impl Into<FlightLaws>,
        own_craft: OwnCraftProbe,
        plasma_release: LaunchScale,
    ) -> [Option<Impact>; MAX_PROJECTILES] {
        let FlightLaws {
            floor_arms,
            probes,
            rocket_open_air,
            plasma_fall,
            missile_endings,
            bomb_reach: _,
        } = laws.into();
        let mut impacts = [None; MAX_PROJECTILES];
        // Looked up once: a string match on the class name, the same for every bolt.
        let disruptor_kmh = disruptor.and_then(|stats| stats.speed_for_named(class));
        // Where each projectile started this tick, for the rocket-versus-laid sweep
        // after the loop (the loop overwrites the position).
        let flying = self.occupied();
        let mut starts = [Vec3::ZERO; MAX_PROJECTILES];
        for index in flying.slots() {
            starts[index] = self.slots[index].position;
        }

        for index in flying.slots() {
            let projectile = &mut self.slots[index];
            let Some(kind) = projectile.kind else {
                continue;
            };
            let guided = kind == Weapon::Missile;

            // A charging bolt does not fly (Plasma only). `Plasmas_Update`
            // (`0x0886b490`) branches on `+0x4c`: charging entities take
            // `Plasma_UpdateCharge` (`0x0885c170`) and the countdown at `+0x50`.
            // No probe, sweep, hull test or ageing reaches it. See
            // [`plasma::CHARGE_SECONDS`].
            if projectile.charge > 0.0 {
                // Reseat, then count down, so the tick the hold ends still puts
                // the bolt where the craft is now.
                let ship = ships.get(projectile.owner as usize);
                let heading = ship.map(|ship| {
                    let (position, heading) = plasma::muzzle(ship);
                    projectile.position = position;
                    projectile.velocity = heading * projectile.velocity.length();
                    // `Plasma_Launch` writes `-craft+0xb10` as the ridden normal;
                    // seeded each held tick so the release tick has it whatever
                    // the table says.
                    projectile.surface = ship.launch_normal();
                    heading
                });
                projectile.charge = (projectile.charge - dt).max(0.0);
                // Sixty subtractions of f32 `1/60` from `1.0` leave `2.8e-7`, so the
                // countdown would end on the 61st tick. The original ends it on the
                // 60th update (`Plasma_Launch` at fire+59 counting the fire frame as
                // the first, two probe runs), its `dt` being a little over `1/60`.
                // Under half a tick left is the 60th.
                if projectile.charge < dt * 0.5 {
                    projectile.charge = 0.0;
                }
                // Release on the tick the countdown crosses zero: `Plasmas_Update`
                // takes `Plasma_Launch` instead of `Plasma_Update` on that tick
                // alone, and it re-reads the craft's current velocity,
                // `p->launch_kmh = length(craft_velocity) * 3.6f +
                // stats->launchspeed` (`docs/ghidra/functions/psp-pulse-usa/plasma.md`,
                // "the charge is real"). Without the `charge <= 0.0` guard the
                // launch speed was recomputed every charging tick, which
                // `crates/raceplay/tests/plasma_ground_truth.rs`'s
                // `a_plasma_fired_on_a_real_track_is_one_bolt_and_it_flies` caught.
                // `plasma` `None` (no weapon table) keeps the charging magnitude.
                if let (Some(ship), Some(heading), Some(stats)) = (ship, heading, plasma)
                    && projectile.charge <= 0.0
                {
                    let launch_kmh = ship.physics().body.linear_velocity.length()
                        * KMH_PER_UNIT_PER_SECOND
                        + stats.launch_speed;
                    projectile.launch_speed_kmh = launch_kmh;
                    // On Pulse the bolt leaves at 0.75 x the release speed and holds it
                    // until its first floor ride, as the Rocket does: `Plasma_Launch`
                    // takes the weapon-node matrix, which carries the craft's display
                    // scale. HD's node is orthonormalised first. See [`LaunchScale`].
                    projectile.velocity =
                        heading * (launch_kmh / KMH_PER_UNIT_PER_SECOND * plasma_release.scale());
                }
                continue;
            }

            // A mine or bomb does not fly: no probe, fall, sweep or guidance. It
            // sits, counts its authored fuse down and goes off on proximity or
            // expiry. See [`mine`].
            if matches!(kind, Weapon::Mine | Weapon::Bomb) {
                impacts[index] = mine::advance_laid(projectile, kind, dt, ships, trigger_radii);
                if impacts[index].is_some() {
                    *projectile = Projectile::default();
                }
                continue;
            }

            // The Disruptor flies on its own function, differing from the Rocket
            // in order, probe direction, ride height and hit test (see
            // [`disruptor`]). An aged-out bolt is reaped silently; the original's
            // wall explosion is presentation, noted on the evidence page.
            if kind == Weapon::Disruptor {
                impacts[index] =
                    disruptor::advance(projectile, dt, raycaster, ships, disruptor_kmh);
                if impacts[index].is_some() || projectile.lifetime <= 0.0 {
                    *projectile = Projectile::default();
                }
                continue;
            }

            // A missile's or plasma bolt's speed is pinned to its ramp each tick,
            // so the flight needs its age, derived from the lifetime (for the
            // Plasma, age since release: the charging branch returns first).
            let age = MAX_FLIGHT_SECONDS - projectile.lifetime;
            // `None` where the file authors a speed per class and this race's rung
            // is outside them: the weapon flies on its integrated velocity.
            // Unreachable on every measured disc.
            //
            // The Plasma shares [`missile::speed_kmh`]: `Missile_SpeedNow`
            // (`0x0885a038`) and `Plasma_SpeedForClass` (`0x0885c5a4`) read
            // separately agree (see [`missile::SPEED_RAMP_SECONDS`]). No launch
            // floor for the Plasma: that `vmax_s` is `Missile_Init`'s.
            let pinned_kmh = if guided {
                // HD's, Omega's and 2048's `Missile_Update` add `dt` to the age first, so
                // their speed step reads the ramp after this tick
                // (`docs/ghidra/functions/ps3-hdfury-eu/open-air-arms.md`, "The speed step").
                let ramp_age = if floor_arms == FloorArms::ParallelToFloor {
                    age + dt
                } else {
                    age
                };
                missile.and_then(|stats| {
                    Some(missile::speed_kmh(
                        projectile.launch_speed_kmh,
                        stats.speed_for_named(class)?,
                        ramp_age,
                    ))
                })
            } else if kind == Weapon::Plasma {
                // Under the parallel turn the bolt moves this tick on the velocity the last
                // tick wrote, so the ramp is read at the age after this tick's step: HD's
                // `Plasma_Update` adds `dt` to the age before it reads the speed
                // (`docs/ghidra/functions/ps3-hdfury-eu/plasma.md`, "On Moa Therma's bank").
                // Pure's `Plasma_Update` ages first too (`+0x58 += dt` at `0x0885e380`).
                let ramp_age = match floor_arms {
                    FloorArms::ParallelToFloor | FloorArms::LaunchNormal => age + dt,
                    FloorArms::SteerToRidePoint => age,
                };
                plasma.and_then(|stats| {
                    Some(missile::speed_kmh(
                        projectile.launch_speed_kmh,
                        stats.speed_for_named(class)?,
                        ramp_age,
                    ))
                })
            } else if kind == Weapon::Rocket && projectile.launch_speed_kmh > 0.0 {
                // The Rocket leaves slower than it cruises and is pinned on its
                // first surface hit: `Rocket_Update` renormalises to
                // `SpeedForClass / 3.6` on the probe-hit arm only, so this feeds
                // `speed_units_on_surface` below. The class speed rides in
                // `launch_speed_kmh`; a title that launches unscaled
                // ([`LaunchScale::Unscaled`]) already flies at it.
                Some(projectile.launch_speed_kmh)
            } else {
                None
            };

            let from = projectile.position;
            if floor_arms == FloorArms::LaunchNormal
                && matches!(kind, Weapon::Rocket | Weapon::Plasma)
            {
                let box_holds = matches!(
                    own_craft,
                    OwnCraftProbe::CraftBox | OwnCraftProbe::CraftBoxHolds
                );
                impacts[index] = launch_normal::advance(
                    projectile, kind, from, dt, raycaster, ships, box_holds, pinned_kmh,
                );
                if impacts[index].is_some() {
                    *projectile = Projectile::default();
                } else {
                    impacts[index] = expire(projectile, kind, missile_endings.life_seconds, dt);
                }
                continue;
            }
            let floor_arms = floor_arms.for_other_weapons();
            let mut to = from + projectile.velocity * dt;
            // The Plasma's `g_ride_height` is not the Rocket's literal `3.0`; see
            // [`plasma::RIDE_HEIGHT`].
            let ride_height = if kind == Weapon::Plasma {
                plasma::RIDE_HEIGHT
            } else {
                RIDE_HEIGHT
            };

            // The surface probe runs before the flight sweep, as in the original:
            // look along the ridden normal; conform if floor-like, fall if
            // nothing. Each title's lengths are its own ([`ProbeLengths`]).
            let probe_length = probes.for_weapon(kind);
            // The Cannon flies no probe at all: `Cannon_UpdateRound` (`0x0886593c`)
            // moves `position + velocity * dt` and sweeps that segment, with no
            // surface probe, no ride height and no fall. A probe along a seeded
            // world up snapped a round off the muzzle on any banked track.
            // A probe the box held runs no arm at all (Pure's weapons branch on the hit kind
            // themselves and have no case for a box, `psp-pure-usa/own-craft-box.md`).
            let mut held = false;
            let in_plasma_window = matches!(
                (kind, own_craft),
                (Weapon::Plasma, OwnCraftProbe::PlasmaWindow(window)) if age < window
            );
            // An unscaled release rides its ramp from the first tick: inside the window
            // there is no floor arm to re-pin it.
            if in_plasma_window
                && plasma_release == LaunchScale::Unscaled
                && let Some(kmh) = pinned_kmh
                && projectile.velocity.length_squared() > 0.0
            {
                projectile.velocity =
                    projectile.velocity.normalize() * missile::speed_units_on_surface(kmh);
                to = from + projectile.velocity * dt;
            }
            let probe = if kind == Weapon::Cannon || in_plasma_window {
                None
            } else {
                let segment_end = to - projectile.surface * probe_length;
                let mesh = Raycaster::raycast(
                    raycaster,
                    Ray::new(to, -projectile.surface, probe_length),
                    None,
                    false,
                );
                // A craft's box, the firer's or another's, hides the track from a probe that
                // crosses it first: the original's code `0x7f`, as open air. The cage below
                // still asks about the full segment's end, as the original does.
                let blocked =
                    matches!(
                        own_craft,
                        OwnCraftProbe::CraftBox | OwnCraftProbe::CraftBoxHolds
                    ) && any_box_blocks(ships, to, segment_end, mesh.map(|hit| hit.distance));
                held = blocked && own_craft == OwnCraftProbe::CraftBoxHolds;
                if blocked { None } else { mesh }
            };
            // `Collision_SweepSegment` (`0x0883198c`) asks the cage about the
            // probe's end after the mesh: the mesh hit's point when there is one,
            // else the full segment's end. Outside is code `4`, whatever the mesh
            // said, so a floor past the tube is a wall to a projectile. The Cannon
            // has no probe.
            let probe_escape = cage
                .filter(|_| kind != Weapon::Cannon && !held)
                .and_then(|cage| {
                    let end = probe.map_or(to - projectile.surface * probe_length, |hit| hit.point);
                    cage.outside(end).map(|(boundary, _)| boundary)
                });
            // The branch is on the surface class, the original's collision code.
            // `Collision_SweepSegment` (`0x0883198c`) returns `0` wall, `1` floor,
            // `3` mag floor, `4` outside the collision cage or `0x7f` nothing.
            // `Rocket_Update` (`0x0885d2a8`): `0x7f` falls, `0` and `4` detonate,
            // anything else rides. `Missile_Update` (`0x0885a918`) and
            // `Shuriken_Update` take `0`/`4` as nothing (no fall, no ride);
            // `Plasma_Update` detonates like the Rocket. See [`nearest_hit`] for
            // the sweep half.
            match probe {
                _ if held => {}
                // Outside the cage: the Rocket and Plasma go off at the boundary
                // point, spending no blast as on a wall; the Missile and Shuriken
                // do nothing this tick, neither riding nor falling.
                _ if probe_escape.is_some() => {
                    if let (Some(point), Weapon::Rocket | Weapon::Plasma) = (probe_escape, kind) {
                        impacts[index] = Some(Impact {
                            point,
                            kind,
                            owner: projectile.owner,
                            struck: None,
                            blast: false,
                            effect: None,
                            sound: ImpactSound::Ending,
                        });
                        *projectile = Projectile::default();
                        continue;
                    }
                }
                // A floor: sit at the ride height, adopt its normal, turn the
                // velocity parallel without changing speed, so a projectile
                // follows a rolling track instead of bouncing down it.
                Some(hit) if hit.surface.is_hoverable() => {
                    projectile.surface = hit.normal;
                    to = hit.point + hit.normal * ride_height;
                    // A missile or plasma bolt re-pins its speed here:
                    // `Missile_Update` and `Plasma_Update` (`0x0885c6cc`, `default:`
                    // arm, `plasma.md`) normalise and rescale on this branch, by a
                    // divide by 3.6 (the Missile's guidance multiplies by a bit
                    // pattern that is not quite 1/3.6); both roundings are the
                    // original's. It is the only branch that re-pins a Plasma
                    // (the `0x7f` arm does not rescale). A Shuriken has `None`
                    // here and keeps its velocity length. A Rocket re-pins to its
                    // class speed, the step from its 0.75 launch to cruise.
                    let speed = pinned_kmh.map_or_else(
                        || projectile.velocity.length(),
                        missile::speed_units_on_surface,
                    );
                    let steers = match kind {
                        Weapon::Rocket | Weapon::Missile | Weapon::Plasma => {
                            floor_arms == FloorArms::SteerToRidePoint
                        }
                        _ => false,
                    };
                    if steers {
                        // The Rocket and the Plasma steer toward the ride point:
                        // `Rocket_Update` sets velocity to `(ride point - from) / dt`,
                        // rescales to the class speed and re-integrates from `from`
                        // (`rocket-visuals.md`, 2026-10-01 second pass).
                        // `Plasma_Update`'s `default:` arm is the same two lines
                        // (`plasma.md`, "`Plasma_Update` is `Rocket_Update`'s floor
                        // follower"): it is not the parallel-to-the-floor turn below,
                        // which left a Plasma 0.8 unit off the original's line.
                        // `Missile_Update`'s probe floor arm is the same again
                        // (`missile.md`, "The probe's floor arm is the Rocket's steer").
                        let toward = (to - from) / dt;
                        if toward.length_squared() > 0.0 {
                            projectile.velocity = toward.normalize() * speed;
                            to = from + projectile.velocity * dt;
                        } else {
                            projectile.velocity = toward;
                        }
                    } else if kind == Weapon::Shuriken {
                        // `Shuriken_Update`'s probe floor arm stops at
                        // `(ride point - from) / dt`: no normalise, no rescale, so
                        // the blade's speed is whatever the step was
                        // (`shuriken.md`, "on a bank the blade's speed drifts"). HD's
                        // update writes the same (`projectile-floor-arms.md`).
                        projectile.velocity = (to - from) / dt;
                    } else {
                        let along =
                            projectile.velocity - hit.normal * projectile.velocity.dot(hit.normal);
                        // Aimed straight at the floor leaves nothing; keep the
                        // heading and let the sweep below resolve it.
                        if along.length_squared() > 1e-6 {
                            projectile.velocity = along.normalize() * speed;
                        }
                    }
                }
                // A wall within reach below: the Rocket and Plasma go off on it,
                // the bouncing weapons ignore it this tick. Neither spends a blast
                // on a wall: their craft sweeps (`Plasma_SweepCraftHit`
                // `0x0886afb8`, `Rocket_SweepCraftHit` `0x0886e7ac`) never reach
                // this probe, and the wall teardowns only play a cue, release the
                // trail and reap. See `docs/ghidra/functions/psp-pulse-usa/plasma.md`
                // ("the expiry settles a damage question") and `rocket-visuals.md`
                // ("what a rocket hit spends").
                Some(hit) => {
                    if matches!(kind, Weapon::Rocket | Weapon::Plasma) {
                        impacts[index] = Some(Impact {
                            point: hit.point,
                            kind,
                            owner: projectile.owner,
                            struck: None,
                            blast: false,
                            effect: None,
                            sound: ImpactSound::Ending,
                        });
                        *projectile = Projectile::default();
                        continue;
                    }
                }
                // Nothing under it: it falls, keeping its normal so it resumes
                // riding when the track returns.
                None if kind == Weapon::Plasma => {
                    // Pulse's `Plasma_Update` `0x7f` arm falls along the carried
                    // normal where its Rocket's falls along world Y (`plasma.md`,
                    // "`Plasma_Update` is `Rocket_Update`'s floor follower"); HD's
                    // falls along world Y. See [`PlasmaFall`].
                    let up = match plasma_fall {
                        PlasmaFall::AlongCarriedNormal => projectile.surface,
                        PlasmaFall::WorldY => Vec3::Y,
                    };
                    projectile.velocity -= up * (FALL_ACCELERATION * dt);
                    // HD's `Plasma_Update` pins the speed after every arm, the fall
                    // included (`projectile-floor-arms.md`). Pulse's re-pins on the
                    // floor arm alone.
                    if floor_arms == FloorArms::ParallelToFloor
                        && let Some(kmh) = pinned_kmh
                        && projectile.velocity.length_squared() > 0.0
                    {
                        projectile.velocity =
                            projectile.velocity.normalize() * missile::speed_units_on_surface(kmh);
                    }
                }
                // A Rocket that does not fall turns parallel to the normal it carries, at
                // its class speed; the position already moved on the old velocity.
                None if kind == Weapon::Rocket
                    && rocket_open_air == RocketOpenAir::TurnsAlongNormal =>
                {
                    let speed = pinned_kmh.map_or_else(
                        || projectile.velocity.length(),
                        missile::speed_units_on_surface,
                    );
                    let along = projectile.velocity
                        - projectile.surface * projectile.velocity.dot(projectile.surface);
                    if along.length_squared() > 1e-6 {
                        projectile.velocity = along.normalize() * speed;
                    }
                }
                None if kind != Weapon::Cannon => {
                    projectile.velocity -= Vec3::Y * FALL_ACCELERATION * dt;
                }
                None => {}
            }

            let step = to - from;
            let distance = step.length();

            // A zero step cannot hit anything and would normalise to NaN.
            let hit = if distance > 0.0 {
                // A Shuriken's own craft test runs after it moved ([`shuriken::passed`]).
                let hulls = if kind == Weapon::Shuriken { &[] } else { ships };
                nearest_hit(from, to, distance, raycaster, hulls, projectile.owner)
            } else {
                None
            };
            // HD's `Rocket_Update` and `Plasma_Update` branch on the sweep's wall
            // classes alone: a floor across the step runs no arm, so the shot keeps
            // the probe's end. Their craft test is a pass of its own, so a hull on the
            // step still counts (`projectile-floor-arms.md`).
            let hit = match hit {
                Some(floor)
                    if floor_arms == FloorArms::ParallelToFloor
                        && matches!(kind, Weapon::Rocket | Weapon::Plasma)
                        && floor.struck.is_none()
                        && floor.surface.is_some_and(Surface::is_hoverable) =>
                {
                    nearest_hull(from, to, distance, ships, projectile.owner)
                }
                hit => hit,
            };

            // The travel sweep asks the cage the same way: about the geometry hit
            // when the mesh found one, else about the segment's end. A hull hit
            // is a different ending and stays one.
            let sweep_escape = cage
                .and_then(|cage| match hit {
                    None => cage.outside(to),
                    Some(hit) if hit.struck.is_none() => cage.outside(hit.point),
                    Some(_) => None,
                })
                .map(|(boundary, _)| boundary);
            let mut bounced = false;
            match hit {
                // Outside the cage: every weapon that sweeps ends at the boundary
                // point as on a wall, with no bounce. The Rocket and Plasma spend no
                // blast; the Missile's `flags |= 0x14` teardown reaches the explosion
                // and no damage (`missile.md`, "The blast, and what does not reach
                // it") and plays its last wall's cue. The Shuriken's teardown is its
                // fuse's and spends its blast. The Cannon ends as on a wall.
                _ if let Some(point) = sweep_escape => {
                    impacts[index] = Some(Impact {
                        point,
                        kind,
                        owner: projectile.owner,
                        struck: None,
                        blast: matches!(kind, Weapon::Cannon | Weapon::Shuriken),
                        effect: None,
                        sound: missile_endings.wall.sound(kind),
                    });
                    *projectile = Projectile::default();
                    continue;
                }
                // A floor across the step is ridden, not struck: the original's
                // travel-segment switch takes a floor code to the same push-out
                // (`hit + normal * g_ride_height`) for all four weapons; only a wall
                // (`0`) or the cage (`4`, above) ends a flight. It carries a
                // projectile over a crest into the dip.
                //
                // What else the arm writes differs by weapon
                // (`rocket-visuals.md`, "By-catch in the flight arms"). Pulse's
                // Missile and Plasma only move: neither writes a normal or a
                // velocity (a Missile's guidance rewrites it, a Plasma's next probe
                // does). Its `Rocket_Update` and `Shuriken_Update` adopt the normal
                // and write `(next - prev) / dt` raw, which a rocket landing on a
                // ramp face carries upward. HD's Missile only moves and its
                // Shuriken writes raw too; its Rocket and Plasma never reach here.
                Some(hit)
                    if kind != Weapon::Cannon
                        && hit.struck.is_none()
                        && hit.surface.is_some_and(Surface::is_hoverable) =>
                {
                    projectile.position = hit.point + hit.normal * ride_height;
                    let writes_velocity = match floor_arms {
                        // `LaunchNormal` is mapped away above, before the probe.
                        FloorArms::SteerToRidePoint | FloorArms::LaunchNormal => {
                            matches!(kind, Weapon::Rocket | Weapon::Shuriken)
                        }
                        FloorArms::ParallelToFloor => kind == Weapon::Shuriken,
                    };
                    if writes_velocity {
                        projectile.surface = hit.normal;
                        projectile.velocity = (projectile.position - from) / dt;
                    }
                }
                Some(hit) => {
                    let SweepHit {
                        point,
                        struck,
                        normal,
                        ..
                    } = hit;
                    // A missile glances off a wall, a rocket dies on it: the
                    // missile counts wall hits at `self+0x6c`, mirrors velocity
                    // about the normal losslessly, pushes out along it, and
                    // detonates past [`missile::Endings::glances`]. A hull hit always detonates, hence
                    // `struck.is_none()`.
                    //
                    // A Shuriken bounces without a budget: `Shuriken_Bounce`
                    // (`0x088778ac`) is `v - 2(v.n)n` with no damping, so only its
                    // `fuse` ends it. Push-off: [`shuriken::BOUNCE_PUSH_OFF`].
                    // `bounces` is still counted for the visual side's bounce
                    // effect.
                    let push_off = match kind {
                        Weapon::Shuriken => shuriken::BOUNCE_PUSH_OFF,
                        Weapon::Cannon => cannon::BOUNCE_PUSH_OFF,
                        _ => missile::BOUNCE_PUSH_OFF,
                    };
                    let may_bounce = struck.is_none()
                        && match kind {
                            Weapon::Missile => projectile.bounces < missile_endings.glances,
                            Weapon::Shuriken => true,
                            // `Cannon_UpdateRound`'s third arm: a floor or mag floor
                            // is neither a wall (`0`/`4`) nor nothing (`0x7f`), so
                            // it reflects the velocity and nudges the round off.
                            Weapon::Cannon => hit.surface.is_some_and(Surface::is_hoverable),
                            _ => false,
                        };
                    if may_bounce {
                        projectile.bounces = projectile.bounces.saturating_add(1);
                        projectile.set_bounce_normal(if projectile.velocity.dot(normal) > 0.0 {
                            -normal
                        } else {
                            normal
                        });
                        projectile.velocity -= normal * (2.0 * projectile.velocity.dot(normal));
                        projectile.position = point + normal * push_off;
                        bounced = true;
                    } else {
                        // Plasma and Rocket split on `struck`: a wall found by this
                        // sweep (`struck: None`) spends no blast, as above. A craft
                        // found here belongs to the pool's own hull sweep
                        // (`Plasma_SweepCraftHit`, `Rocket_SweepCraftHit`; `*_HitCraft`
                        // and `*_ApplyBlastForce`), so `blast::apply_impacts` routes a
                        // `struck` impact to [`super::blast::blast_direct_hit`]. The
                        // Missile's wall teardown reaches neither its damage nor its
                        // push either.
                        impacts[index] = Some(Impact {
                            point,
                            kind,
                            owner: projectile.owner,
                            struck,
                            blast: struck.is_some()
                                || !matches!(
                                    kind,
                                    Weapon::Plasma | Weapon::Rocket | Weapon::Missile
                                ),
                            effect: None,
                            sound: if struck.is_some() {
                                ImpactSound::Ending
                            } else {
                                missile_endings.wall.sound(kind)
                            },
                        });
                        *projectile = Projectile::default();
                        continue;
                    }
                }
                None => projectile.position = to,
            }

            // Guidance runs last, writes only velocity and reads `from`:
            // `Missile_Update` steers off the position at the start of the tick,
            // so a correction lands a tick later. Skipped on a bounce.
            if let (Some(speed_kmh), Some(target), false) = (pinned_kmh, projectile.target, bounced)
                && let Some(ship) = ships.get(target as usize).filter(|s| s.active())
            {
                projectile.velocity = missile::steer(
                    projectile.velocity,
                    from,
                    ship.physics().body.position,
                    dt,
                    missile::speed_units_guided(speed_kmh),
                );
            }

            // The speed step: HD's, Omega's and 2048's `Missile_Update` end every arm by
            // rescaling the velocity to the ramp, the open-air fall included, so a Missile
            // over a gap still climbs to its class speed (same page, "The speed step").
            if guided
                && floor_arms == FloorArms::ParallelToFloor
                && let Some(kmh) = pinned_kmh
                && projectile.velocity.length_squared() > 0.0
            {
                projectile.velocity =
                    projectile.velocity.normalize() * (kmh * missile::SPEED_STEP_UNITS_PER_KMH);
            }

            // A blade hits the craft it passes and flies on. One whose fuse runs out on the
            // same tick ends on the next, as a slot holds one impact.
            if kind == Weapon::Shuriken
                && let Some(impact) = shuriken::passed(projectile, from, ships)
            {
                projectile.lifetime -= dt;
                impacts[index] = Some(impact);
                continue;
            }

            impacts[index] = expire(projectile, kind, missile_endings.life_seconds, dt);
        }

        self.sweep_rockets_through_laid(flying, &starts, trigger_radii, &mut impacts);
        self.sweep_missiles_through_laid(
            flying,
            &starts,
            trigger_radii,
            missile_endings.laid_charge,
            &mut impacts,
        );
        impacts
    }

    /// A rocket flying through a laid mine or bomb sets it off and is spent,
    /// quietly on both sides.
    ///
    /// **Recovered.** `Rocket_SweepProjectiles` (`0x0886f154`), third call in
    /// `RocketPool_Update`'s loop, tests the rocket's segment against every live
    /// mine (the Mine's `trigger_radius`) and bomb (the Bomb's) and raises the
    /// destroy bit on both; neither teardown spends anything. See
    /// `docs/ghidra/functions/psp-pulse-usa/rocket-visuals.md` ("What a rocket
    /// hit spends") and `mine.md`'s 2026-09-16 section. A rocket already ended
    /// this tick is not swept.
    fn sweep_rockets_through_laid(
        &mut self,
        flying: super::Occupied,
        starts: &[Vec3; MAX_PROJECTILES],
        trigger_radii: TriggerRadii,
        impacts: &mut [Option<Impact>; MAX_PROJECTILES],
    ) {
        for rocket in flying.slots() {
            if self.slots[rocket].kind != Some(Weapon::Rocket) || impacts[rocket].is_some() {
                continue;
            }
            let from = starts[rocket];
            let to = self.slots[rocket].position;
            let met = self.slots.iter().enumerate().find_map(|(laid, slot)| {
                let kind = slot.kind?;
                if !matches!(kind, Weapon::Mine | Weapon::Bomb) || impacts[laid].is_some() {
                    return None;
                }
                let radius = trigger_radii.get(kind)?;
                super::geometry::segment_sphere(from, to, slot.position, radius)
                    .map(|_| (laid, kind, slot.position, slot.owner))
            });
            if let Some((laid, kind, centre, owner)) = met {
                impacts[laid] = Some(Impact {
                    point: centre,
                    kind,
                    owner,
                    struck: None,
                    blast: false,
                    effect: None,
                    sound: ImpactSound::Ending,
                });
                self.slots[laid] = Projectile::default();
                self.slots[rocket] = Projectile::default();
            }
        }
    }

    /// A Missile that reaches a laid Mine or Bomb sets it off, quietly.
    ///
    /// `docs/ghidra/functions/vita-2048-eu-v104/missile-endings.md`, "Laid charges": every
    /// charge within its own `trigger_radius` of where the Missile ended the tick goes, and so
    /// does one the tick's travel passed inside the radius. Whose charge it is does not matter.
    /// Under [`LaidCharge::Ends`] the Missile goes with a charge it reached and with a Mine it
    /// passed, but not with a Bomb it passed.
    fn sweep_missiles_through_laid(
        &mut self,
        flying: super::Occupied,
        starts: &[Vec3; MAX_PROJECTILES],
        trigger_radii: TriggerRadii,
        laid_charge: LaidCharge,
        impacts: &mut [Option<Impact>; MAX_PROJECTILES],
    ) {
        for missile in flying.slots() {
            let Projectile {
                kind: Some(Weapon::Missile),
                position: to,
                owner,
                ..
            } = self.slots[missile]
            else {
                continue;
            };
            let from = starts[missile];
            let heading = (to - from).normalize_or_zero();
            let mut spent = false;
            for laid in 0..MAX_PROJECTILES {
                let charge = self.slots[laid];
                let Some(kind @ (Weapon::Mine | Weapon::Bomb)) = charge.kind else {
                    continue;
                };
                let Some(radius) = trigger_radii.get(kind) else {
                    continue;
                };
                let ahead = charge.position - to;
                let reached = ahead.length_squared() <= radius * radius;
                let passed = heading.dot(ahead) < 0.0
                    && heading.dot(charge.position - from) > 0.0
                    && (ahead - heading * heading.dot(ahead)).length() < radius;
                if !reached && !passed {
                    continue;
                }
                spent |= laid_charge == LaidCharge::Ends && (reached || kind == Weapon::Mine);
                impacts[laid] = Some(Impact {
                    point: charge.position,
                    kind,
                    owner: charge.owner,
                    struck: None,
                    blast: false,
                    effect: None,
                    sound: ImpactSound::Ending,
                });
                self.slots[laid] = Projectile::default();
            }
            if spent {
                impacts[missile] = Some(Impact {
                    point: to,
                    kind: Weapon::Missile,
                    owner,
                    struck: None,
                    blast: false,
                    effect: None,
                    sound: ImpactSound::Silent,
                });
                self.slots[missile] = Projectile::default();
            }
        }
    }
}

/// Ages a projectile that flew this update and ends it where its own clock says: the
/// Missile's self-detonation, the Rocket's and the Cannon's silent reap, the Plasma's and the
/// Shuriken's expiry. The impact, if one is reported.
fn expire(projectile: &mut Projectile, kind: Weapon, missile_life: f32, dt: f32) -> Option<Impact> {
    projectile.lifetime -= dt;

    // A missile that hit nothing goes off where it is: the pool's second
    // pass tests the title's life against the age after the move (see
    // [`missile::Endings::life_seconds`]), strictly greater. `blast:
    // false`, see [`Impact::blast`].
    if kind == Weapon::Missile && MAX_FLIGHT_SECONDS - projectile.lifetime > missile_life {
        let impact = Impact {
            point: projectile.position,
            kind,
            owner: projectile.owner,
            struck: None,
            blast: false,
            effect: None,
            sound: ImpactSound::Ending,
        };
        *projectile = Projectile::default();
        return Some(impact);
    }

    // A rocket that hit nothing is reaped at five seconds, a Cannon round
    // at one, silently: `RocketPool_Update` tests `5.0 < age` and
    // `CannonPool_Update` `1.0 < age`, retiring through the wall-hit
    // teardown with no explosion or blast. See
    // [`rocket::LIFETIME_SECONDS`] and [`cannon::LIFETIME_SECONDS`].
    let own_lifetime = match kind {
        Weapon::Rocket => Some(rocket::LIFETIME_SECONDS),
        Weapon::Cannon => Some(cannon::LIFETIME_SECONDS),
        _ => None,
    };
    if own_lifetime.is_some_and(|limit| MAX_FLIGHT_SECONDS - projectile.lifetime > limit) {
        *projectile = Projectile::default();
        return None;
    }

    if projectile.lifetime <= 0.0 {
        // The Plasma alone detonates here, a recovered negative:
        // `Plasmas_Update` (`0x0886b490`) sets the same destroy bit at
        // `10.0 < age` as a wall, feeding the identical teardown
        // (`Psys_Release_q`, `Plasma_SpawnDetonation` `0x0886ac88`
        // `WO_PLASMA_FLASH`, `PLASMAHITWALL`). Read at instruction level
        // 2026-09-16, it touches no craft's shield or `entity+0x110`, and
        // `Weapon_PostBlastImpulse` (`0x0886794c`) has one caller
        // (`FUN_08867b50`, the Mine's, by `get_xrefs_to`). So `blast: false`;
        // see `Impact::blast` and `docs/ghidra/functions/psp-pulse-usa/plasma.md`
        // ("What is not verified") for the tension with the wall-hit
        // branch's `blast: true`, carried forward.
        //
        // The Shuriken's fuse does spend its blast: `ShurikenPool_Update`
        // (`0x0886ff38`) follows the teardown's effect with `FUN_088708d4`,
        // every craft but the thrower inside `blastradius` (`shuriken.md`,
        // "What a blade costs").
        if matches!(kind, Weapon::Plasma | Weapon::Shuriken) {
            let impact = Impact {
                point: projectile.position,
                kind,
                owner: projectile.owner,
                struck: None,
                blast: kind == Weapon::Shuriken,
                effect: None,
                sound: ImpactSound::Ending,
            };
            *projectile = Projectile::default();
            return Some(impact);
        }

        // Reaped, not detonated: nothing was struck. The cap is ours, that
        // there is one is not: `RocketPool_Update` reaps at `5.0 < age`
        // with no explosion (the Rocket and Cannon take that branch above
        // and never reach this). A missile detonated above. A mine or bomb
        // never gets here: its `timetodie` running out is a detonation
        // handled in [`mine::advance_laid`].
        *projectile = Projectile::default();
    }
    None
}
