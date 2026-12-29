//! Opponents and what moves across their road: they see a gate shut by the time they would be
//! there, slow down so that they arrive as it opens, or take another way round that is open and
//! sooner (`docs/gameplay/ai.md`, "At a gate that is shut").
//!
//! **Ours**: no original moves collision. A driver knows what somebody who has raced the circuit
//! before knows, when each thing is where, and brakes with its own craft: this only ever takes
//! throttle away and puts airbrakes on.

use oag_ai::Line;
use oag_core::math::Vec3;
use oag_physics::collide::moving::{Part, Run, Way};
use oag_physics::collide::{Aabb, Raycaster};
use oag_physics::{CollisionWorld, Ray, ShipControls, Surface};

use super::on::with_room;
use super::shut::Shut;
use crate::RaceSim;
use crate::routes::RouteLine;

/// Ticks from one look at a part to the next. **Chosen**: a tenth of a second.
const STEP: u64 = 6;
/// Line samples from one look along the road to the next, about 6 units. **Chosen.**
const STRIDE: usize = 4;
/// How far across the line, and over it, the road has to be free. **Chosen**: a hull and a bit.
const ACROSS: [f32; 3] = [-4.0, 0.0, 4.0];
const OVER: [f32; 2] = [0.0, 2.0];
/// How far over and under the line its floor is looked for.
const FLOOR_OVER: f32 = 3.0;
const FLOOR_UNDER: f32 = 9.0;
/// How far before a gate a craft stops, in world units. **Chosen.**
const BEFORE: f32 = 22.0;
/// Ticks a gate has to be open for before a craft gets there and after it has gone. **Chosen.**
const EARLY: u64 = 12;
const LATE: u64 = 18;
/// What a driver counts on its airbrakes for, in units a second squared. **Chosen.**
const BRAKES: f32 = 45.0;
/// How far a craft keeps from the one that waits before it, and how near its lane it has to be.
/// **Chosen.**
const QUEUE: f32 = 24.0;
const LANE: f32 = 9.0;
/// The slowest a driver counts on being at a gate it goes for, in units a second. **Chosen.**
const PASSING: f32 = 60.0;
/// How near to its fork a driver still changes its mind, in world units. **Chosen**: at the nose
/// it would be steered into the wall between the two.
const NOSE: f32 = 330.0;
/// How many ticks sooner another way has to be. **Chosen.**
const SOONER: f32 = 45.0;
/// How many ticks a driver waits at a gate that only a trigger can still open before the race
/// treats it as stuck: 20 s. **Chosen.**
const PATIENCE: u32 = 1200;
/// How many ticks after a gate should have given way it does so too. **Chosen.**
const STILL_SHUT: u32 = 300;

/// The gates on each line a driver may follow: the ring's first, then the routes' in order.
#[derive(Debug, Default)]
pub(crate) struct Gates(Vec<OnLine>);

/// The gates of one line.
#[derive(Debug)]
struct OnLine {
    /// How far each sample is along the line.
    along: Vec<f32>,
    /// The line's length.
    length: f32,
    gates: Vec<Gate>,
}

/// A stretch of a line that a part takes away at times.
#[derive(Debug)]
struct Gate {
    /// The part, in the collision world's order.
    part: usize,
    /// The first sample of the stretch and the one after its last, both on the line.
    from: usize,
    to: usize,
    /// When it is shut.
    shut: Shut,
    /// When it is on its way back, counted from its last key.
    shut_back: Shut,
    /// Where its stretch begins, and which way the line goes there.
    mouth: (Vec3, Vec3),
}

/// What an animation has to be told so that a gate opens.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Order {
    /// Its place in [`super::Movers::runs`].
    pub(super) run: usize,
    pub(super) way: Way,
}

/// How the gate each craft is coming to holds it up: `None` where none does.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Held([Option<Hold>; oag_gameplay::MAX_SHIPS]);

/// What a gate does to a craft that comes to it too early.
#[derive(Debug, Clone, Copy)]
struct Hold {
    /// How fast it may go.
    ceiling: f32,
    /// Whether nothing opens the gate unless somebody starts it.
    for_good: bool,
    /// What would open it then, where anything does.
    opens: Option<Order>,
}

impl Held {
    /// What would open the gate that holds craft `slot` up, where nothing opens it by itself.
    pub(super) fn order(&self, slot: usize) -> Option<Order> {
        self.0[slot].and_then(|hold| hold.opens)
    }

    /// How fast craft `slot` may go: `None` as it likes.
    pub(crate) fn of(&self, slot: usize) -> Option<f32> {
        self.0[slot].map(|hold| hold.ceiling)
    }
}

/// A craft on its way to a gate.
#[derive(Clone, Copy)]
struct Coming {
    slot: usize,
    part: usize,
    /// How far the gate is, along the craft's line.
    distance: f32,
    speed: f32,
    position: Vec3,
    forward: Vec3,
    /// What the gate does to it, if it is shut for it.
    hold: Option<Hold>,
}

impl Gates {
    /// Looks along every line for what moves across it.
    pub(super) fn on(
        collision: &CollisionWorld,
        ways: &[Aabb],
        ring: &Line,
        routes: &[RouteLine],
    ) -> Self {
        if ways.is_empty() {
            return Self::default();
        }
        let lines = std::iter::once(ring).chain(routes.iter().map(|route| &route.line));
        Self(
            lines
                .map(|line| OnLine::of(collision, ways, line))
                .collect(),
        )
    }

    fn any(&self) -> bool {
        self.0.iter().any(|line| !line.gates.is_empty())
    }
}

impl OnLine {
    fn of(collision: &CollisionWorld, ways: &[Aabb], line: &Line) -> Self {
        let mut along = Vec::with_capacity(line.len());
        let mut length = 0.0;
        for index in 0..line.len() {
            along.push(length);
            length += line
                .point(index)
                .distance(line.point((index + 1) % line.len()));
        }
        let mut gates = Vec::new();
        for (index, (part, way)) in collision.parts().iter().zip(ways).enumerate() {
            let way = with_room(way);
            let inside = |at: usize| {
                let point = line.point(at % line.len());
                way.overlaps(&Aabb::from_segment(point, point))
            };
            for (from, to) in runs(line.len(), inside) {
                gates.extend(Gate::on(collision, part, index, line, from, to));
            }
        }
        Self {
            along,
            length,
            gates,
        }
    }

    /// How far it is along the line from one sample on to another.
    fn ahead(&self, from: usize, to: usize) -> f32 {
        let way = self.along[to % self.along.len()] - self.along[from % self.along.len()];
        if way < 0.0 { way + self.length } else { way }
    }
}

/// The stretches of a ring of `length` samples where `inside` holds, each as its first sample and
/// the one after its last, which may lie past the end.
fn runs(length: usize, inside: impl Fn(usize) -> bool) -> Vec<(usize, usize)> {
    let Some(outside) = (0..length).find(|&at| !inside(at)) else {
        return Vec::new();
    };
    let mut runs = Vec::new();
    let mut from = None;
    for at in outside..=outside + length {
        match (from, inside(at)) {
            (None, true) => from = Some(at),
            (Some(start), false) => {
                runs.push((start, at));
                from = None;
            }
            _ => {}
        }
    }
    runs
}

impl Gate {
    /// The gate `part` is on the stretch from `from` to `to`; `None` where it never takes the
    /// road away.
    fn on(
        collision: &CollisionWorld,
        part: &Part,
        index: usize,
        line: &Line,
        from: usize,
        to: usize,
    ) -> Option<Self> {
        let path = part.path();
        let looks: Vec<u64> = (0..=path.ticks().div_ceil(STEP))
            .map(|look| (look * STEP).min(path.ticks()))
            .collect();
        let places: Vec<usize> = (from..to).step_by(STRIDE).collect();
        let point = |at: usize| line.point(at % line.len());
        let up = |at: usize| {
            let across = (line.corridor_at(at % line.len())).map_or(Vec3::X, |f| f.lateral);
            let up = across.cross(point(at + 1) - point(at)).normalize_or_zero();
            if up.y < 0.0 {
                (-up, across)
            } else {
                (up, across)
            }
        };
        // For each look, whether each place is taken.
        let taken: Vec<Vec<bool>> = if part.soup().surface() == Surface::Wall {
            looks
                .iter()
                .map(|&look| {
                    let places = places.iter();
                    places
                        .map(|&at| {
                            let (up, across) = up(at);
                            let (here, there) = (point(at), point(at + STRIDE));
                            let way = there - here;
                            let length = way.length();
                            ACROSS.iter().any(|&aside| {
                                OVER.iter().any(|&over| {
                                    let from = here + across * aside + up * over;
                                    let ray = Ray::new(from, way / length.max(1e-3), length);
                                    part.raycast_at(look, ray).is_some()
                                })
                            })
                        })
                        .collect()
                })
                .collect()
        } else {
            let under = |at: usize| {
                let (up, _) = up(at);
                Ray::new(point(at) + up * FLOOR_OVER, -up, FLOOR_OVER + FLOOR_UNDER)
            };
            // Only where the part is the floor at times and nothing else ever is.
            let carried: Vec<bool> = places
                .iter()
                .map(|&at| {
                    collision.fixed().raycast(under(at), None, false).is_none()
                        && looks
                            .iter()
                            .any(|&look| part.raycast_at(look, under(at)).is_some())
                })
                .collect();
            looks
                .iter()
                .map(|&look| {
                    let places = places.iter().zip(&carried);
                    places
                        .map(|(&at, &carried)| {
                            carried && part.raycast_at(look, under(at)).is_none()
                        })
                        .collect()
                })
                .collect()
        };
        let ever = |place: usize| taken.iter().any(|look| look[place]);
        let first = (0..places.len()).find(|&place| ever(place))?;
        let last = (0..places.len()).rfind(|&place| ever(place))?;
        let shut: Vec<bool> = taken.iter().map(|look| look.contains(&true)).collect();
        // A look before and after, since the part moves between two.
        let shut: Vec<bool> = (0..shut.len())
            .map(|look| shut[look.saturating_sub(1)..(look + 2).min(shut.len())].contains(&true))
            .collect();
        let shut = Shut::of(&shut, STEP, path, LATE);
        Some(Self {
            part: index,
            from: places[first] % line.len(),
            to: (places[last] + STRIDE) % line.len(),
            shut_back: if path.repeats() {
                Shut::default()
            } else {
                shut.backwards(path)
            },
            shut,
            mouth: {
                let at = places[first];
                (
                    point(at),
                    (point(at + STRIDE) - point(at)).normalize_or_zero(),
                )
            },
        })
    }

    /// What opens it for good: to the end of its animation where that is open, else back to the
    /// beginning. `None` for one that goes by the clock or is shut at both ends.
    fn order(&self, part: &Part) -> Option<Order> {
        let (run, path) = (part.trigger()?, part.path());
        let way = if self.shut.open(path, path.ticks(), 0) {
            Way::On
        } else if self.shut.open(path, 0, 0) {
            Way::Back
        } else {
            return None;
        };
        Some(Order { run, way })
    }

    /// Ticks to get over it, which is `long`, from where a craft waits.
    fn run_up(long: f32) -> u64 {
        ticks(BEFORE + long + BEFORE, PASSING) as u64 + LATE
    }

    /// Whether it stays open from one tick to another, as far as anybody can tell now.
    fn open(&self, part: &Part, runs: &[Run], from: u64, to: u64) -> bool {
        self.opens(part, runs, from, to.saturating_sub(from)) == Some(from)
    }

    /// The first tick from `from` on at which it is open and stays so for `ticks`: `None` where
    /// that never comes unless somebody starts it.
    fn opens(&self, part: &Part, runs: &[Run], from: u64, ticks: u64) -> Option<u64> {
        let (path, elapsed) = (part.path(), part.elapsed(from, runs));
        let phase = path.phase(elapsed);
        // One that waits for its trigger stays as it is.
        if part.elapsed(from + 1, runs) == elapsed {
            return self.shut.open(path, phase, 0).then_some(from);
        }
        let back = part.run(runs).is_some_and(|run| run.way() == Way::Back);
        let wait = if back {
            (self.shut_back).opens(path, path.ticks() - phase, ticks)?
        } else {
            self.shut.opens(path, phase, ticks)?
        };
        Some(from + wait)
    }
}

/// Ticks to go `distance` at `speed`.
fn ticks(distance: f32, speed: f32) -> f32 {
    distance / speed * oag_core::TickRate::DEFAULT.hz() as f32
}

/// The fastest a craft may be `distance` before the place it has to be at `speed`.
fn braking(distance: f32, speed: f32) -> f32 {
    (speed * speed + 2.0 * BRAKES * distance.max(0.0)).sqrt()
}

impl RaceSim {
    /// Which gate each craft is coming to and how fast it may go for it, before anybody drives.
    pub(crate) fn watch_the_gates(&mut self) {
        self.movers.held = Held::default();
        if !self.movers.gates.any() {
            return;
        }
        let mut coming: Vec<Coming> = (0..usize::from(self.world.ship_count))
            .filter_map(|slot| self.coming_to(slot))
            .collect();
        // The first at the gate first, and the slot where two are level.
        coming.sort_by(|a, b| a.distance.total_cmp(&b.distance).then(a.slot.cmp(&b.slot)));
        for place in 0..coming.len() {
            let me = coming[place];
            let Some(mut hold) = me.hold else {
                continue;
            };
            for before in coming[..place].iter().filter(|other| other.part == me.part) {
                let away = before.position - me.position;
                let along = away.dot(me.forward);
                if along > 0.0 && (away - me.forward * along).length() < LANE {
                    let behind = braking(along - QUEUE, before.speed) * room(along - QUEUE);
                    hold.ceiling = hold.ceiling.min(behind);
                }
            }
            self.movers.held.0[me.slot] = Some(hold);
        }
    }

    /// Craft `slot` and the gate that holds it up most, or the nearest it is coming to.
    fn coming_to(&self, slot: usize) -> Option<Coming> {
        let ship = &self.world.ships[slot];
        if !ship.in_world() || ship.physics.craft_state != oag_physics::CraftState::Racing {
            return None;
        }
        let line = &self.movers.gates.0[usize::from(ship.driver.branching.route)];
        let (index, body) = (ship.driver.index as usize, &ship.physics.body);
        let speed = body.linear_velocity.dot(body.forward()).max(0.0);
        let look = speed * speed / (2.0 * BRAKES) + speed + 4.0 * BEFORE;
        let mut worst: Option<Coming> = None;
        for gate in &line.gates {
            let distance = line.ahead(index, gate.from);
            // Past it, or on the way over it.
            if distance > look {
                continue;
            }
            let here = Coming {
                slot,
                part: gate.part,
                distance,
                speed,
                position: body.position,
                forward: body.forward(),
                hold: self.hold(gate, distance, line.ahead(gate.from, gate.to), speed),
            };
            let slower = |a: &Coming, b: &Coming| match (a.hold, b.hold) {
                (Some(a), Some(b)) => a.ceiling < b.ceiling,
                (a, None) => a.is_some() || distance < b.distance,
                (None, Some(_)) => false,
            };
            if worst.as_ref().is_none_or(|worst| slower(&here, worst)) {
                worst = Some(here);
            }
        }
        worst
    }

    /// What `gate`, which is `long`, does to a craft `distance` before it at `speed`.
    fn hold(&self, gate: &Gate, distance: f32, long: f32, speed: f32) -> Option<Hold> {
        let part = &self.collision.parts()[gate.part];
        let (runs, now) = (self.movers.runs(), self.world.tick);
        let pace = speed.max(PASSING);
        let arrives = now + ticks(distance, pace) as u64;
        let gone = now + ticks(distance + long + BEFORE, pace) as u64;
        if gate.open(
            part,
            runs,
            arrives.saturating_sub(EARLY).max(now),
            gone + LATE,
        ) {
            return None;
        }
        let stop = distance - BEFORE;
        let still = braking(stop, 0.0) * room(stop);
        // From the stopping place it takes a run-up; a craft that arrives as it opens needs less.
        let opens = gate.opens(part, runs, now, Gate::run_up(long));
        let to = |ceiling| Hold {
            ceiling,
            for_good: false,
            opens: None,
        };
        let Some(opens) = opens.map(|tick| tick - now) else {
            return Some(Hold {
                ceiling: still,
                for_good: true,
                opens: gate.order(part),
            });
        };
        if opens == 0 {
            // Open now and for long enough from here on, only not for the pace it has.
            return (stop > BEFORE).then_some(to(still));
        }
        let rate = oag_core::TickRate::DEFAULT.hz() as f32;
        Some(to(still.min(stop.max(0.0) / opens as f32 * rate)))
    }

    /// How long craft `slot` may stand still before the race treats it as stuck, where it waits at
    /// a gate that nobody opens: `None` where it does not.
    pub(crate) fn patience_at_a_gate(&self, slot: usize) -> Option<u32> {
        let hold = self.movers.held.0[slot].filter(|hold| hold.for_good)?;
        // One that gives way later than that is waited for, and a while longer.
        let gives_way = hold.opens.and_then(|order| self.movers.gives_way(order));
        Some(gives_way.map_or(PATIENCE, |ticks| PATIENCE.max(ticks + STILL_SHUT)))
    }

    /// What would open the gate a craft at `position` stands before, nearer than `near`, where it
    /// is shut and nothing opens it by itself.
    pub(super) fn shut_before(&self, position: Vec3, near: f32) -> Option<Order> {
        let (runs, now) = (self.movers.runs(), self.world.tick);
        self.movers.gates.0.iter().find_map(|line| {
            line.gates.iter().find_map(|gate| {
                let (mouth, along) = gate.mouth;
                let away = mouth - position;
                // Its nose may be in the stretch, up against what shuts it.
                if away.length() > near || away.dot(along) < -BEFORE {
                    return None;
                }
                let part = &self.collision.parts()[gate.part];
                let across = Gate::run_up(line.ahead(gate.from, gate.to));
                match gate.opens(part, runs, now, across) {
                    Some(_) => None,
                    None => gate.order(part),
                }
            })
        })
    }

    /// Takes the throttle away from a driver that is too fast for the gate it is coming to, and
    /// brakes. Whether a gate holds the craft up.
    pub(crate) fn hold_for_a_gate(&self, slot: usize, controls: &mut ShipControls) -> bool {
        let Some(ceiling) = self.movers.held.of(slot) else {
            return false;
        };
        let body = &self.world.ships[slot].physics.body;
        let speed = body.linear_velocity.dot(body.forward());
        let (thrust, brake) = if ceiling < 1.0 {
            (0.0, 1.0)
        } else {
            oag_ai::plan::longitudinal(speed, ceiling)
        };
        controls.thrust = controls.thrust.min(thrust);
        if brake > 0.0 {
            let aside = controls.airbrake_right - controls.airbrake_left;
            (controls.airbrake_left, controls.airbrake_right) =
                oag_ai::plan::airbrakes(brake, aside);
        }
        true
    }

    /// Whether something takes the road away at times on any line a driver may follow.
    pub(crate) fn any_gates(&self) -> bool {
        self.movers.gates.any()
    }

    /// The way round the fork `on_ring` (a ring sample) is before that craft `slot` had better
    /// take than `drawn`, because `drawn` has a gate that is shut for it: `Some(0)` for the ring,
    /// `Some(k + 1)` for a route. `original`: as [`Self::steer_branching`] offers routes. It is for
    /// the caller to say whether there is still time: [`Self::short_of_the_nose`].
    pub(crate) fn way_past_a_shut_gate(
        &self,
        slot: usize,
        on_ring: usize,
        drawn: u16,
        original: bool,
    ) -> Option<u16> {
        if !self.movers.gates.any() {
            return None;
        }
        let course = self.course.as_deref()?;
        let ring_length = course.len();
        let index = on_ring % ring_length;
        let path = course.path_of(index)?;
        let ways: Vec<(u16, &RouteLine)> = (1u16..)
            .zip(self.routes.iter())
            .filter(|(_, way)| way.pre_fork == path && (original || way.plan.is_some()))
            .collect();
        let on = |from: usize, to: usize| (to + ring_length - from) % ring_length;
        // Everybody is compared at the last place where two of the ways meet again.
        let meet = ways.iter().map(|(_, way)| on(index, way.merge)).max()?;
        let speed = {
            let body = &self.world.ships[slot].physics.body;
            body.linear_velocity.dot(body.forward()).max(PASSING)
        };
        let ring = self.time_to(0, index, (index + meet) % ring_length, speed);
        let others = ways.iter().map(|(number, way)| {
            let from = on(way.merge, index);
            let to = on(way.merge, (index + meet) % ring_length);
            (*number, self.time_to(*number, from, to, speed))
        });
        let ways: Vec<(u16, Trip)> = std::iter::once((0, ring)).chain(others).collect();
        let (_, taken) = *ways.iter().find(|(number, _)| *number == drawn)?;
        if taken.waits <= 0.0 {
            return None;
        }
        let (best, trip) = (ways.iter())
            .filter(|(_, trip)| trip.waits <= 0.0)
            .min_by(|a, b| a.1.ticks.total_cmp(&b.1.ticks))?;
        (trip.ticks + SOONER < taken.ticks).then_some(*best)
    }

    /// Whether ring sample `on_ring` is far enough before the split of `way` for a driver to change
    /// its mind.
    pub(crate) fn short_of_the_nose(&self, on_ring: usize, way: &RouteLine) -> bool {
        self.movers.gates.0.first().is_some_and(|ring| {
            let from = on_ring % ring.along.len();
            ring.ahead(from, way.merge + way.kept) >= NOSE
        })
    }

    /// How long line `line` takes from one of its samples on to another at `speed`, with the
    /// waits at its gates.
    fn time_to(&self, line: u16, from: usize, to: usize, speed: f32) -> Trip {
        let line = &self.movers.gates.0[usize::from(line)];
        let (runs, now) = (self.movers.runs(), self.world.tick);
        let length = match line.ahead(from, to) {
            // A whole round where both ends are one sample.
            0.0 => line.length,
            length => length,
        };
        let mut gates: Vec<(f32, &Gate)> = (line.gates.iter())
            .map(|gate| (line.ahead(from, gate.from), gate))
            .filter(|(distance, _)| *distance < length)
            .collect();
        gates.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut waits = 0.0;
        for (distance, gate) in gates {
            let part = &self.collision.parts()[gate.part];
            let arrives = now + (ticks(distance, speed) + waits) as u64;
            let across = ticks(line.ahead(gate.from, gate.to) + BEFORE, speed) as u64 + LATE;
            match gate.opens(part, runs, arrives, across) {
                Some(opens) => waits += (opens - arrives) as f32,
                None => waits = f32::INFINITY,
            }
        }
        Trip {
            ticks: ticks(length, speed) + waits,
            waits,
        }
    }
}

/// What a way round a fork costs.
#[derive(Debug, Clone, Copy)]
struct Trip {
    /// All of it, in ticks.
    ticks: f32,
    /// The part of it spent waiting.
    waits: f32,
}

/// Nothing at all once there is no way left, for a stopping speed that would only creep to it.
fn room(left: f32) -> f32 {
    if left > 0.0 { 1.0 } else { 0.0 }
}
