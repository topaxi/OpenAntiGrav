//! Hailstorm, as a guest: fired, the pickup throws one rocket up for every rival still racing;
//! each then turns over and chases its own rival down, wherever on the circuit it is, and
//! strikes it. Its five rules, each on commands a guest has:
//!
//! 1. **Handing it out.** `pickup_roll` makes every third Rocket a weapon pad deals a Hailstorm.
//! 2. **Firing.** `pickup-fire` (a person's press, or the engine's driver at its Turbo gate)
//!    spends it: `clear_pickup`, then the volley.
//! 3. **The volley.** One rocket per rival, fanned across the firer and climbing up its up axis
//!    for [`CLIMB_TICKS`], carried along at the firer's velocity. Then each turns onto its
//!    rival (`Craft::position`, the pose section), steering harder the longer it flies, and
//!    speeds up to [`HOME_SPEED`] over the rival's own speed. It flies through scenery, so it
//!    cannot miss: after [`HOME_TICKS`] it is on its rival regardless. Every rocket in the air
//!    is drawn each tick at its point (`fire_mod_effect_at`).
//! 4. **The hit.** A Rocket-like hit near, a Missile-like one far: damage (`shield_delta`),
//!    the blast's push (`blast_push`, which the engine drains with the blast's own stun) and up
//!    to [`EXTRA_STUN`] seconds more (`stun`), all lerped by how far ahead of the firer the
//!    rival was at the fire ([`FULL_STRENGTH_GAP`], capped there). A running Shield takes none.
//! 5. **No rival left.** A rival no longer racing: its rocket is dropped where it is.
//!
//! Every rocket lives in the state blob the host owns (hashed, snapshotted, replayed); nothing
//! survives a tick in this module's memory. The numbers are this test guest's own.
#![cfg_attr(not(test), no_std)]

use oag_ext::{Craft, Event, Extension, Observation, Pickup, Reply, Slot, Weapon};

const DT: f32 = 1.0 / 60.0;
/// One Rocket a pad deals in this many becomes a Hailstorm.
const ROLL_EVERY: u8 = 3;
/// The climb: ticks straight up and how fast, units a second.
pub const CLIMB_TICKS: u16 = 27;
const CLIMB_SPEED: f32 = 110.0;
/// How far the volley fans across the firer: the outermost rocket's lean off straight up,
/// radians.
const FAN: f32 = 0.45;
/// How much faster than its rival a rocket flies at full speed, units a second, and the
/// seconds of homing it takes to get there.
pub const HOME_SPEED: f32 = 260.0;
const HOME_RAMP: f32 = 0.6;
/// The longest a rocket homes before it lands on its rival regardless.
pub const HOME_TICKS: u16 = 240;
/// How sharply it turns: the share of the way to the rival's bearing it turns in a second,
/// at the start of homing and after a second of it.
const TURN: (f32, f32) = (2.5, 14.0);
/// A rocket this close to its rival's centre has struck it, units.
const HIT_RADIUS: f32 = 5.0;
/// The gap ahead of the firer, along the circuit, at which a hit is at full strength.
pub const FULL_STRENGTH_GAP: f32 = 300.0;
/// A hit's two ends, near and far: damage as a share of the rival's shield maximum, the
/// blast's reach and push. Of the order of a title's Rocket and Missile (a craft of mass 1
/// kicked about ten units a second), not any title's rows.
const DAMAGE: (f32, f32) = (0.1, 0.15);
const RADIUS: (f32, f32) = (30.0, 40.0);
const POWER: (f32, f32) = (20.0, 35.0);
/// Seconds of stun a full-strength hit adds over the blast's own.
pub const EXTRA_STUN: f32 = 0.7;
/// Rockets in the air at once: two full volleys.
pub const ROCKETS: usize = 30;
const SLOTS: usize = oag_ext::MAX_CRAFTS;
const ROCKET_EFFECT: &str = "rocket";

oag_ext::blob! {
    /// One rocket (30 bytes); `live` 0 is a free place.
    #[derive(Clone, Copy, Default)]
    pub struct Rocket {
        pub live: u8,
        pub owner: u8,
        pub target: u8,
        /// How hard it hits, 0 (a Rocket's) to 255 (a Missile's).
        pub strength: u8,
        /// Ticks since the fire.
        pub age: u16,
        pub position: [f32; 3],
        pub velocity: [f32; 3],
    }
}

oag_ext::blob! {
    /// Every rocket in the air.
    pub struct Sky {
        pub rockets: [Rocket; ROCKETS],
    }
}

pub struct Hailstorm;

fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale(a: [f32; 3], s: f32) -> [f32; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// The square root, by Newton's method from the exponent's halving: plain IEEE arithmetic,
/// the same bits on every engine (`core` has no `sqrt` for a `no_std` guest).
fn sqrt(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut y = f32::from_bits((x.to_bits() >> 1) + 0x1fbd_1df5);
    for _ in 0..4 {
        y = 0.5 * (y + x / y);
    }
    y
}

fn length(a: [f32; 3]) -> f32 {
    sqrt(dot(a, a))
}

/// `a` made one long, or `fallback` for a zero vector.
fn unit(a: [f32; 3], fallback: [f32; 3]) -> [f32; 3] {
    let l = length(a);
    if l > 0.0 { scale(a, 1.0 / l) } else { fallback }
}

/// Sine and cosine of a small angle (the fan's, at most [`FAN`]): two Taylor terms past the
/// first, well inside a thousandth there.
fn sin_cos(x: f32) -> (f32, f32) {
    let x2 = x * x;
    (
        x * (1.0 - x2 / 6.0 * (1.0 - x2 / 20.0)),
        1.0 - x2 / 2.0 * (1.0 - x2 / 12.0),
    )
}

fn lerp((a, b): (f32, f32), t: f32) -> f32 {
    a + (b - a) * t
}

/// How far round the race `craft` is, units.
fn race_distance(obs: &Observation<'_>, craft: &Craft<'_>) -> Option<f32> {
    Some(f32::from(craft.lap()) * obs.course_length() + craft.progress()?)
}

/// Spends `firer`'s Hailstorm: one rocket for every other racing craft, fanned across the
/// firer's right axis about its up axis, in free places of `sky`. Returns how many flew.
fn fire(obs: &Observation<'_>, firer: &Craft<'_>, sky: &mut Sky) -> usize {
    let up = firer.up();
    let right = unit(cross(firer.forward(), up), [1.0, 0.0, 0.0]);
    let from = race_distance(obs, firer);
    let mut targets = [0u8; SLOTS];
    let mut n = 0;
    for other in obs.crafts() {
        if other.slot() != firer.slot() && other.is_racing() && !other.in_transit() {
            targets[n] = other.slot().index() as u8;
            n += 1;
        }
    }
    let mut places = sky.rockets.iter_mut().filter(|rocket| rocket.live == 0);
    let mut launched = 0;
    for (k, &target) in targets[..n].iter().enumerate() {
        let Some(place) = places.next() else { break };
        launched += 1;
        let across = if n > 1 {
            (k as f32 / (n - 1) as f32) * 2.0 - 1.0
        } else {
            0.0
        };
        let (sin, cos) = sin_cos(across * FAN);
        let heading = unit(add(scale(up, cos), scale(right, sin)), up);
        let rival = Slot::new(usize::from(target)).and_then(|slot| obs.craft(slot));
        let gap = match (from, rival.as_ref().and_then(|r| race_distance(obs, r))) {
            (Some(from), Some(to)) => to - from,
            _ => 0.0,
        };
        let strength = (gap / FULL_STRENGTH_GAP).clamp(0.0, 1.0);
        *place = Rocket {
            live: 1,
            owner: firer.slot().index() as u8,
            target,
            strength: (strength * 255.0 + 0.5) as u8,
            age: 0,
            position: add(firer.position(), scale(up, 2.0)),
            // The climb carries the firer's velocity, and the homing starts from the sum.
            velocity: add(scale(heading, CLIMB_SPEED), firer.velocity()),
        };
    }
    launched
}

/// What the rockets that struck this tick hand each slot, summed: one `shield_delta` and one
/// `stun` a craft a tick.
#[derive(Clone, Copy, Default)]
struct Hits {
    damage: f32,
    stun: f32,
}

/// Moves `rocket` a tick; `Some` with the blast's centre once it strikes.
fn fly(rocket: &mut Rocket, aim: [f32; 3], aim_velocity: [f32; 3]) -> Option<[f32; 3]> {
    if rocket.age < CLIMB_TICKS {
        rocket.position = add(rocket.position, scale(rocket.velocity, DT));
        rocket.age += 1;
        return None;
    }
    let home = f32::from(rocket.age - CLIMB_TICKS) * DT;
    let ramp = (home / HOME_RAMP).min(1.0);
    let speed = length(aim_velocity) + CLIMB_SPEED + (HOME_SPEED - CLIMB_SPEED) * ramp;
    let turn = TURN.0 + (TURN.1 - TURN.0) * home.min(1.0);
    let bearing = unit(sub(aim, rocket.position), [0.0, 1.0, 0.0]);
    let heading = unit(rocket.velocity, bearing);
    let t = (turn * DT).min(1.0);
    let heading = unit(add(heading, scale(sub(bearing, heading), t)), bearing);
    rocket.velocity = scale(heading, speed);
    let step = scale(rocket.velocity, DT);
    let close = length(sub(aim, rocket.position)) <= length(step) + HIT_RADIUS;
    rocket.position = add(rocket.position, step);
    rocket.age = rocket.age.saturating_add(1);
    (close || rocket.age >= CLIMB_TICKS + HOME_TICKS).then_some(aim)
}

impl Extension for Hailstorm {
    type State = Sky;

    fn tick(obs: &Observation<'_>, sky: &mut Sky, reply: &mut Reply<'_>) {
        // Refused only past the command cap or outside their bounds, which this module never
        // reaches.
        let _ = reply.pickup_roll(Weapon::Rocket, ROLL_EVERY);
        for event in obs.events() {
            if let Event::PickupFire { slot } = event
                && let Some(firer) = obs.craft(slot)
                && firer.pickup() == Pickup::Ours
            {
                // Kept with no rival racing yet (a press on the start tick): nothing flew.
                if fire(obs, &firer, sky) > 0 {
                    let _ = reply.clear_pickup(&firer);
                }
            }
        }
        let mut hits = [Hits::default(); SLOTS];
        for rocket in sky.rockets.iter_mut().filter(|rocket| rocket.live != 0) {
            let rival = Slot::new(usize::from(rocket.target)).and_then(|slot| obs.craft(slot));
            let Some(rival) = rival.filter(|rival| rival.is_racing() && !rival.in_transit()) else {
                *rocket = Rocket::default();
                continue;
            };
            let Some(point) = fly(rocket, rival.position(), rival.velocity()) else {
                let drawer = Slot::new(usize::from(rocket.owner))
                    .and_then(|slot| obs.craft(slot))
                    .unwrap_or(rival);
                let _ = reply.fire_mod_effect_at(&drawer, ROCKET_EFFECT, rocket.position);
                continue;
            };
            let t = f32::from(rocket.strength) / 255.0;
            if !rival.is_shielded() {
                let radius = lerp(RADIUS, t);
                // The blast goes off where the rocket came in, so the push is along its flight.
                let from = sub(
                    point,
                    scale(unit(rocket.velocity, [0.0, 1.0, 0.0]), radius * 0.5),
                );
                let _ = reply.blast_push(&rival, from, radius, lerp(POWER, t));
                let hit = &mut hits[rival.slot().index()];
                hit.damage += lerp(DAMAGE, t) * rival.shield_max();
                hit.stun += EXTRA_STUN * t;
            }
            *rocket = Rocket::default();
        }
        for (index, hit) in hits.iter().enumerate() {
            let Some(rival) = Slot::new(index).and_then(|slot| obs.craft(slot)) else {
                continue;
            };
            if hit.damage > 0.0 {
                let _ = reply.shield_delta(&rival, -hit.damage.min(rival.shield_max()));
            }
            if hit.stun > 0.0 {
                let _ = reply.stun(&rival, hit.stun.min(oag_ext::MAX_STUN_SECONDS));
            }
        }
    }
}

oag_ext::export!(Hailstorm);

#[cfg(test)]
mod tests {
    use super::*;
    use oag_ext::Command;
    use oag_ext::test::{CraftRecord, Race};

    fn slot(index: usize) -> Slot {
        Slot::new(index).unwrap()
    }

    fn racing(pickup: Pickup) -> CraftRecord {
        CraftRecord {
            racing: true,
            pickup,
            shield: 100.0,
            shield_max: 100.0,
            ..CraftRecord::default()
        }
    }

    fn pose(position: [f32; 3]) -> oag_ext::Pose {
        oag_ext::Pose {
            position,
            forward: [1.0, 0.0, 0.0],
            up: [0.0, 1.0, 0.0],
            velocity: [0.0; 3],
        }
    }

    #[test]
    fn the_square_root_and_the_fan_are_close_enough() {
        for x in [1.0e-4_f32, 0.5, 2.0, 144.0, 9.0e6] {
            assert!((sqrt(x) - x.sqrt()).abs() <= x.sqrt() * 1.0e-6, "{x}");
        }
        let (s, c) = sin_cos(FAN);
        assert!((s - FAN.sin()).abs() < 1.0e-4 && (c - FAN.cos()).abs() < 1.0e-4);
    }

    #[test]
    fn a_fire_sends_one_rocket_at_each_rival_and_every_one_strikes() {
        let mut race = Race::<Hailstorm>::new()
            .with_craft(slot(0), racing(Pickup::Ours))
            .with_pose(slot(0), pose([0.0, 0.0, 0.0]));
        for (index, x) in [(1, 200.0), (2, 600.0), (3, -150.0)] {
            race = race
                .with_craft(slot(index), racing(Pickup::None))
                .with_pose(slot(index), pose([x, 0.0, 40.0]));
        }
        race.event(Event::PickupFire { slot: slot(0) });
        let first = race.tick();
        assert!(first.contains(&Command::ClearPickup { slot: slot(0) }));
        let mut struck = 0u32;
        for _ in 0..usize::from(CLIMB_TICKS + HOME_TICKS) {
            for command in race.tick() {
                if let Command::BlastPush { slot, .. } = command {
                    struck |= slot.bit();
                }
            }
        }
        assert_eq!(struck, 0b1110, "every rival struck once");
    }
}
