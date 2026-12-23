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

/// Ticks left out of the second mean: an emulator translates the code as it first runs.
const WARM_UP: usize = 120;

fn report_times(out: &mut dyn FnMut(&str), took: &[f64], hashing: f64) {
    let mean = |part: &[f64]| part.iter().sum::<f64>() / part.len() as f64 * 1e3;
    let mut sorted = took.to_vec();
    sorted.sort_by(f64::total_cmp);
    let (worst_at, worst) = took
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .expect("the run has ticks");
    out(&format!(
        "# {CRAFT} craft: mean tick {:.3} ms ({:.3} ms after {WARM_UP}), median {:.3} ms, \
         99th percentile {:.3} ms, worst {:.3} ms at tick {worst_at}, mean hash {:.3} ms",
        mean(took),
        mean(&took[WARM_UP..]),
        sorted[sorted.len() / 2] * 1e3,
        sorted[sorted.len() * 99 / 100] * 1e3,
        worst * 1e3,
        hashing * 1e3,
    ));
    out(&format!(
        "# ticks over 4 ms: {}, over 16.7 ms: {}",
        took.iter().filter(|&&t| t > 0.004).count(),
        took.iter().filter(|&&t| t > 0.0167).count(),
    ));
}

/// The whole run, as lines written to `out`. `clock` returns seconds; lines that carry a
/// time or a fact about one machine start with `#`, so the rest must match between two.
pub fn run(out: &mut dyn FnMut(&str), clock: &dyn Fn() -> f64) {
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

    let suites = [
        (
            "physics_probe",
            committed::physics_probe::check as fn() -> _,
        ),
        ("gameplay_rocket", committed::gameplay_rocket::check),
        ("gameplay_volley", committed::gameplay_volley::check),
    ];
    for (name, check) in suites {
        let start = clock();
        for (ticks, ok, last, trajectory) in check() {
            let verdict = if ok { "MATCH" } else { "DIFFERS" };
            out(&format!(
                "committed {name} ticks {ticks} {verdict} {last:016x} {trajectory:016x}"
            ));
        }
        out(&format!("# {name} took {:.3} s", clock() - start));
    }

    let mut race = Race::new();
    let mut took = Vec::with_capacity(TICKS as usize);
    let mut hashing = 0.0_f64;
    for tick in 0..TICKS {
        let before = clock();
        race.tick();
        let between = clock();
        let hash = race.hash();
        let after = clock();
        took.push(between - before);
        hashing += after - between;
        out(&format!("tick {tick} {hash:016x}"));
    }
    for line in race.summary() {
        out(&line);
    }
    let e = race.events;
    out(&format!(
        "events: wall craft-ticks {}, craft contacts {}, rockets ended {}, on a craft {}",
        e.wall, e.pairs, e.rockets_ended, e.rockets_on_craft
    ));
    report_times(out, &took, hashing / f64::from(TICKS));
}
