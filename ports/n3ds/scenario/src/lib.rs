//! What both machines run: eight craft on a made-up closed circuit, flown by the AI
//! drivers, with craft contacts and rockets, hashed every tick.
//!
//! Composed from the simulation crates, **not** `oag_raceplay`'s race tick: no course or lap
//! law (the lap counter here is the driver's line index), no pads, pickups, shields taken
//! from walls, countdown or cues. No disc.

use oag_ai::{Context, Driver, Field, Line, Pilot, Rival, Tuning};
use oag_core::hash::StateHasher;
use oag_core::math::{Vec3, atan2, quat_from_axis_angle, sin_cos};
use oag_gameplay::world::World;
use oag_physics::{CollisionWorld, Environment, Surface, TriangleSoup, probe};
use oag_tables::weapons::{Weapon, WeaponStats};
use oag_weapons::projectile;

/// The committed determinism scenarios of the main tree (`build.rs`).
pub mod committed {
    include!(concat!(env!("OUT_DIR"), "/committed.rs"));
}

pub const TICK: f32 = 1.0 / 60.0;
pub const SEED: u64 = 0xC0FFEE;
pub const CRAFT: usize = 8;
pub const TICKS: u32 = 3_600;
const POINTS: usize = 1024;
const HALF_WIDTH: f32 = 30.0;
/// Above the fixture hull's ride height, or the craft hover over it.
const WALL_HEIGHT: f32 = 60.0;

/// What happened in a run, so a reader knows which paths the hashes cover.
#[derive(Debug, Clone, Copy, Default)]
pub struct Events {
    /// Craft-ticks with a wall contact that was not a floor's.
    pub wall: u32,
    /// Craft pairs pushed apart, per tick.
    pub pairs: u32,
    pub rockets_ended: u32,
    pub rockets_on_craft: u32,
}

pub struct Race {
    pub events: Events,
    pub world: Box<World>,
    geometry: CollisionWorld,
    line: Line,
    points: Vec<Vec3>,
    stats: WeaponStats,
    tuning: Tuning,
}

/// A closed flat ring with a wobbling radius, so there are corners both ways.
fn centre_line() -> Vec<Vec3> {
    (0..POINTS)
        .map(|i| {
            let a = i as f32 / POINTS as f32 * std::f32::consts::TAU;
            let (s, c) = sin_cos(a);
            let radius = 2000.0 + 60.0 * sin_cos(a * 3.0).0;
            Vec3::new(c * radius, 0.0, s * radius)
        })
        .collect()
}

fn across(points: &[Vec3], i: usize) -> (Vec3, Vec3) {
    let n = points.len();
    let tangent = (points[(i + 1) % n] - points[(i + n - 1) % n]).normalize_or_zero();
    (tangent, tangent.cross(Vec3::Y).normalize_or_zero())
}

fn geometry(points: &[Vec3]) -> CollisionWorld {
    let n = points.len() as u32;
    let mut floor = Vec::new();
    let mut left = Vec::new();
    let mut right = Vec::new();
    for i in 0..points.len() {
        let (_, side) = across(points, i);
        let (a, b) = (points[i] - side * HALF_WIDTH, points[i] + side * HALF_WIDTH);
        floor.extend([a.to_array(), b.to_array()]);
        left.extend([a.to_array(), (a + Vec3::Y * WALL_HEIGHT).to_array()]);
        right.extend([b.to_array(), (b + Vec3::Y * WALL_HEIGHT).to_array()]);
    }
    // Two triangles a segment; `flip` turns the winding so that each face looks inwards.
    let strip = |flip: bool| -> Vec<[u32; 3]> {
        (0..n)
            .flat_map(|i| {
                let (p, q, r, s) = (i * 2, i * 2 + 1, (i + 1) % n * 2, (i + 1) % n * 2 + 1);
                if flip {
                    [[p, r, q], [q, r, s]]
                } else {
                    [[p, q, r], [q, s, r]]
                }
            })
            .collect()
    };
    let mut world = CollisionWorld::new();
    let parts = [
        (floor, strip(false), Surface::Floor),
        (left, strip(true), Surface::Wall),
        (right, strip(false), Surface::Wall),
    ];
    for (collider, (vertices, triangles, surface)) in parts.into_iter().enumerate() {
        world.push(TriangleSoup::new(
            vertices,
            triangles,
            Vec::new(),
            surface,
            collider as u32,
        ));
    }
    world
}

impl Race {
    #[must_use]
    pub fn new() -> Self {
        let points = centre_line();
        let line = Line::new(points.clone());
        let handling = probe::handling();
        let mut world = Box::new(World::new(SEED));
        world.ship_count = CRAFT as u8;
        for (slot, ship) in world.ships.iter_mut().take(CRAFT).enumerate() {
            let at = slot * 3;
            let (tangent, side) = across(&points, at);
            ship.active = true;
            ship.handling = handling;
            ship.physics = probe::start(&handling);
            ship.physics.body.position = points[at]
                + side * if slot % 2 == 0 { -4.0 } else { 4.0 }
                + Vec3::Y * handling.antigrav.ride_height;
            ship.physics.body.orientation =
                quat_from_axis_angle(Vec3::Y, atan2(-tangent.x, -tangent.z));
            ship.driver = Driver::for_slot(SEED, slot as u32);
            ship.driver.locate(&line, ship.physics.body.position);
        }
        Self {
            events: Events::default(),
            world,
            geometry: geometry(&points),
            line,
            points,
            stats: weapon_stats(),
            tuning: Tuning::default(),
        }
    }

    /// What `slot` sees of the craft nearest ahead and behind along the line.
    fn field(&self, slot: usize) -> Field {
        let me = &self.world.ships[slot];
        let mut field = Field::EMPTY;
        let n = self.points.len() as i32;
        for (other, ship) in self.world.ships[..CRAFT].iter().enumerate() {
            if other == slot {
                continue;
            }
            let mut steps = (ship.driver.index as i32 - me.driver.index as i32).rem_euclid(n);
            if steps > n / 2 {
                steps -= n;
            }
            let to = ship.physics.body.position - me.physics.body.position;
            let range = to.length();
            let rival = Rival {
                slot: other as u8,
                gap: steps as f32 * 10.0,
                offset: to.dot(me.physics.body.right()),
                closing: (me.physics.body.linear_velocity - ship.physics.body.linear_velocity)
                    .dot(me.physics.body.forward()),
                drift: 0.0,
                range,
                cos_bearing: to.normalize_or_zero().dot(me.physics.body.forward()),
            };
            let slot_of = if steps >= 0 {
                &mut field.ahead
            } else {
                &mut field.behind
            };
            if slot_of.is_none_or(|held| range < held.range) {
                *slot_of = Some(rival);
            }
        }
        field
    }

    pub fn tick(&mut self) {
        let mut controls = [oag_physics::ShipControls::default(); CRAFT];
        for (slot, out) in controls.iter_mut().enumerate() {
            let field = self.field(slot);
            let ship = &mut self.world.ships[slot];
            let pilot = Pilot::BALANCED;
            let mut context = Context::with_field(&self.line, &self.tuning, &pilot, &field);
            context.yaw_ceiling =
                Some(oag_ai::hull_yaw_ceiling(&ship.handling, &ship.physics.body));
            context.airbrakes = oag_ai::AirbrakeHull::of(&ship.handling, &ship.physics.body);
            *out = ship.driver.drive(&ship.physics, &context);
        }
        for (ship, controls) in self.world.ships[..CRAFT].iter_mut().zip(&controls) {
            let handling = ship.handling;
            let evaluated = oag_physics::step(
                &mut ship.physics,
                controls,
                &handling,
                &Environment::default(),
                &self.geometry,
                TICK,
            );
            self.events.wall += u32::from(evaluated.wall.contacts > evaluated.wall.floor_contacts);
        }
        for a in 0..CRAFT {
            for b in a + 1..CRAFT {
                let (head, tail) = self.world.ships.split_at_mut(b);
                let (x, y) = (&mut head[a], &mut tail[0]);
                let contact = oag_physics::pair::resolve(
                    &mut x.physics,
                    &x.handling.dimensions,
                    &mut y.physics,
                    &y.handling.dimensions,
                );
                self.events.pairs += u32::from(contact.is_some());
            }
        }
        if self.world.tick % 45 == 44 {
            let owner = self.world.rng.next_u32() as usize % CRAFT;
            let body = self.world.ships[owner].physics.body;
            let forward = body.forward();
            self.world.projectiles.spawn(
                Weapon::Rocket,
                body.position + forward * 4.0,
                forward * 500.0,
                owner as u8,
            );
        }
        let world = &mut *self.world;
        let impacts = projectile::step(
            &mut world.projectiles,
            &mut world.ships[..CRAFT],
            TICK,
            &self.geometry,
            None,
            Some(&self.stats),
            "VENOM",
            projectile::FloorArms::SteerToRidePoint,
            projectile::OwnCraftProbe::PlasmaWindow(0.04),
            projectile::LaunchScale::DisplayScaled,
            projectile::BlastPush::Posted,
            oag_physics::DamageRules::default(),
            &mut [],
        );
        for impact in impacts.iter().flatten() {
            self.events.rockets_ended += 1;
            self.events.rockets_on_craft += u32::from(impact.struck.is_some());
        }
        for slot in 0..CRAFT {
            let index = world.ships[slot].driver.index;
            let progress = index as f32 / POINTS as f32;
            let state = &mut world.race[slot];
            if state
                .progress
                .is_some_and(|before| before > 0.75 && progress < 0.25)
            {
                state.lap += 1;
            }
            state.progress = Some(progress);
        }
        world.tick += 1;
    }

    #[must_use]
    pub fn hash(&self) -> u64 {
        let mut hasher = StateHasher::new();
        oag_gameplay::hash::write_world(&mut hasher, &self.world);
        hasher.finish()
    }

    /// One line per craft, for a reader to see that the race is a race.
    #[must_use]
    pub fn summary(&self) -> Vec<String> {
        (0..CRAFT)
            .map(|slot| {
                let ship = &self.world.ships[slot];
                let p = ship.physics.body.position;
                format!(
                    "craft {slot} lap {} index {} shield {:.1} speed {:.1} height {:.2} pos {:08x} {:08x} {:08x}",
                    self.world.race[slot].lap,
                    ship.driver.index,
                    ship.physics.shield,
                    ship.physics.body.linear_velocity.length(),
                    p.y,
                    p.x.to_bits(),
                    p.y.to_bits(),
                    p.z.to_bits(),
                )
            })
            .collect()
    }
}

impl Default for Race {
    fn default() -> Self {
        Self::new()
    }
}

/// Invented numbers (ADR-0006), a Rocket alone.
fn weapon_stats() -> WeaponStats {
    oag_tables::weapons::parse(
        r#"<WeaponStats>
             <Weapon type="Global"><Stats slowdown_limit="0"/></Weapon>
             <Weapon type="Rocket"><Stats absorb="1" blastforce="20" blastradius="30"
               damage="10" slowdown_time="1" venomspeed="500" flashspeed="600"
               rapierspeed="700" phantomspeed="800" launchSpeed="0" spread="1"/></Weapon>
           </WeaponStats>"#,
    )
    .expect("the fixture parses")
}

/// The desktop's hashes of the run: the last tick's, and one folded over every tick's in
/// order. The host prints whether it still gets them.
pub const EXPECTED_FINAL: u64 = 0x2148_f3a7_1d0f_a3d1;
pub const EXPECTED_EVERY_TICK: u64 = 0xc448_4fca_e247_b067;

/// What one run of the race produced. Times are in seconds.
pub struct RaceRun {
    pub final_hash: u64,
    pub every_tick: u64,
    took: Vec<f64>,
    hashing: f64,
}

impl RaceRun {
    #[must_use]
    pub fn matches_desktop(&self) -> bool {
        (self.final_hash, self.every_tick) == (EXPECTED_FINAL, EXPECTED_EVERY_TICK)
    }

    /// The times in milliseconds. The first tick stands apart: an emulator translates the
    /// code as it first runs, and caches are cold.
    #[must_use]
    pub fn times(&self) -> Times {
        let rest = &self.took[1..];
        let mut sorted = rest.to_vec();
        sorted.sort_by(f64::total_cmp);
        Times {
            first: self.took[0] * 1e3,
            mean: rest.iter().sum::<f64>() / rest.len() as f64 * 1e3,
            median: sorted[sorted.len() / 2] * 1e3,
            worst: sorted[sorted.len() - 1] * 1e3,
            over_budget: rest.iter().filter(|&&t| t > 1.0 / 60.0).count(),
            hash: self.hashing / self.took.len() as f64 * 1e3,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Times {
    pub first: f64,
    pub mean: f64,
    pub median: f64,
    pub worst: f64,
    /// Ticks after the first that took longer than a 60 Hz frame.
    pub over_budget: usize,
    pub hash: f64,
}

impl std::fmt::Display for Times {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "first tick {:.3} ms, then mean {:.3}, median {:.3}, worst {:.3} ms, {} over 16.7 ms; world hash {:.3} ms",
            self.first, self.mean, self.median, self.worst, self.over_budget, self.hash
        )
    }
}

/// What the machine does with a subnormal and with 0/0, and the size of the state.
pub fn facts(out: &mut dyn FnMut(&str)) {
    let tiny = std::hint::black_box(f32::MIN_POSITIVE) * std::hint::black_box(0.5_f32);
    let nan = std::hint::black_box(0.0_f32) / std::hint::black_box(0.0_f32);
    out(&format!(
        "# half of MIN_POSITIVE {:08x}, 0/0 {:08x}",
        tiny.to_bits(),
        nan.to_bits()
    ));
    out(&format!(
        "# size_of World {} bytes, pointer {} bits",
        size_of::<World>(),
        usize::BITS
    ));
}

/// The committed scenarios. Returns how many rows matched, out of how many.
pub fn committed_rows(out: &mut dyn FnMut(&str), clock: &dyn Fn() -> f64) -> (usize, usize) {
    let suites = [
        (
            "physics_probe",
            committed::physics_probe::check as fn() -> _,
        ),
        ("gameplay_rocket", committed::gameplay_rocket::check),
        ("gameplay_volley", committed::gameplay_volley::check),
    ];
    let (mut matched, mut rows) = (0, 0);
    for (name, check) in suites {
        let start = clock();
        for (ticks, ok, last, trajectory) in check() {
            matched += usize::from(ok);
            rows += 1;
            let verdict = if ok { "MATCH" } else { "DIFFERS" };
            out(&format!(
                "committed {name} ticks {ticks} {verdict} {last:016x} {trajectory:016x}"
            ));
        }
        out(&format!("# {name} took {:.3} s", clock() - start));
    }
    (matched, rows)
}

/// The race: a line a tick, then where the craft ended and what happened on the way.
pub fn race(out: &mut dyn FnMut(&str), clock: &dyn Fn() -> f64) -> RaceRun {
    let mut race = Race::new();
    let mut took = Vec::with_capacity(TICKS as usize);
    let mut hashing = 0.0_f64;
    let mut every_tick = StateHasher::new();
    let mut final_hash = 0;
    for tick in 0..TICKS {
        let before = clock();
        race.tick();
        let between = clock();
        final_hash = race.hash();
        let after = clock();
        took.push(between - before);
        hashing += after - between;
        every_tick.write_u64(final_hash);
        out(&format!("tick {tick} {final_hash:016x}"));
    }
    for line in race.summary() {
        out(&line);
    }
    let e = race.events;
    out(&format!(
        "events: wall craft-ticks {}, craft contacts {}, rockets ended {}, on a craft {}",
        e.wall, e.pairs, e.rockets_ended, e.rockets_on_craft
    ));
    let run = RaceRun {
        final_hash,
        every_tick: every_tick.finish(),
        took,
        hashing,
    };
    out(&format!("# {CRAFT} craft: {}", run.times()));
    run
}
