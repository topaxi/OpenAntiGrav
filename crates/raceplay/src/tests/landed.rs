//! A craft that comes down on another stretch of the track takes its place, its driver and its
//! way back there; one still on its own road keeps them (`docs/gameplay/lap-counting.md`,
//! "A craft that lands on another road").

use super::*;
use oag_gameplay::PlayerInputs;
use oag_race::course::RoadPoint;
use oag_vex::track::SplinePoint;

use crate::breadcrumbs::Breadcrumbs;

/// Ticks of racing before a fall, past the countdown.
const SETTLE: usize = 500;
/// The second a fallen craft has to be on its new road's place.
const SOON: usize = 60;
/// How high over the lower road a fall is let go.
const LET_GO: f32 = 25.0;

/// A track that laps [`oag_trackfile::fixture::oval`]'s plan twice before it closes, once at
/// each height: from the start line the first lap is at `heights[0]`, the second at
/// `heights[1]`, and they change over on the far side, well apart.
#[derive(Debug, Clone, Copy)]
struct TwoLaps {
    heights: [f32; 2],
    /// How far out to the side the second lap runs.
    beside: f32,
    /// Quarter turns the first lap's road is rolled about its direction.
    rolled: usize,
}

impl TwoLaps {
    fn over(heights: [f32; 2]) -> Self {
        Self {
            heights,
            beside: 0.0,
            rolled: 0,
        }
    }

    fn track(self) -> oag_trackfile::Track {
        let mut track = oag_trackfile::fixture::oval();
        let plan = track.ai.paths[0].points.clone();
        let n = plan.len();
        let change = n * 3 / 8..n * 5 / 8;
        let mut points: Vec<SplinePoint> = (0..2 * n)
            .map(|k| {
                let (lap, i) = (k / n, k % n);
                let t = ((i.max(change.start) - change.start) as f32 / change.len() as f32)
                    .clamp(0.0, 1.0);
                let (from, to) = (self.heights[lap], self.heights[1 - lap]);
                let swing = 4.0 * t * (1.0 - t) * 120.0;
                let out = lap as f32 * (self.beside + swing);
                let mut point = plan[i];
                let at = Vec3::from_array(point.pos) + Vec3::from_array(point.lateral) * out;
                point.pos = [at.x, from + (to - from) * t * t * (3.0 - 2.0 * t), at.z];
                point.progress = k as f32 / (2 * n) as f32;
                if lap == 0 {
                    for _ in 0..self.rolled {
                        let (down, lateral) = (point.down, point.lateral);
                        point.lateral = down.map(|v| -v);
                        point.down = lateral;
                    }
                }
                point
            })
            .collect();
        for k in 0..points.len() {
            let (next, last) = ((k + 1) % (2 * n), (k + 2 * n - 1) % (2 * n));
            let along = Vec3::from_array(points[next].pos) - Vec3::from_array(points[last].pos);
            points[k].tangent = along.normalize().to_array();
        }
        let edge = |point: &SplinePoint, side: f32| {
            Vec3::from_array(point.pos)
                + Vec3::from_array(point.lateral) * (side * point.half_width_left)
        };
        let floor = &mut track.nodes[0].geometry.meshes[0];
        floor.vertices.clear();
        floor.triangles.clear();
        for k in 0..points.len() {
            let (a, b) = (&points[k], &points[(k + 1) % (2 * n)]);
            let at = floor.vertices.len() as u16;
            let quad = [edge(a, -1.0), edge(a, 1.0), edge(b, -1.0), edge(b, 1.0)];
            floor.vertices.extend(quad.map(|v| v.to_array()));
            floor.triangles.push([at, at + 1, at + 2]);
            floor.triangles.push([at + 1, at + 3, at + 2]);
        }
        floor.vertex_scalars = vec![1.0; floor.vertices.len()];
        track
            .nodes
            .retain(|node| node.kind != oag_vex::collision::SurfaceKind::Wall);
        track.speedup_pads.clear();
        track.weapon_pads.clear();
        track.start.position[1] = self.heights[0];
        track.ai.paths[0].points = points;
        track
    }

    fn race(self) -> Race {
        crate::track_race::start(
            crate::track_race::setup(self.track(), crate::track_race::ship(), 7),
            ViewSetup::headless(),
            2,
        )
    }
}

fn settled(mut race: Race) -> Race {
    for _ in 0..SETTLE {
        race.tick(&PlayerInputs::none());
    }
    race
}

/// The ring point an eighth of the way round the plan on lap `lap`.
fn point_on(race: &Race, lap: usize) -> usize {
    let len = race.core.sim.course.as_ref().expect("a course").len();
    // The course's ring starts ahead of the first point, by less than the sixteenth added.
    len * lap / 2 + len / 16
}

/// Puts craft `slot` back at `place` and lets it drive on there for a moment.
fn drive_on_from(race: &mut Race, slot: usize, place: Vec3) {
    race.core.sim.world.ships[slot].standing.course_index = None;
    let mut crumbs = Breadcrumbs::seeded(place);
    crumbs.lay(place, 200.0, 1.0, 0);
    race.core.sim.breadcrumbs[slot] = crumbs;
    race.reset(slot, None);
    for _ in 0..30 {
        race.tick(&PlayerInputs::none());
    }
}

/// How high a driver's line runs over the road.
const LINE_LIFT: f32 = 3.0;

/// The height of the road craft `slot` has its place on, and of the one its driver is on.
fn heights(race: &Race, slot: usize) -> (f32, f32) {
    let sim = &race.core.sim;
    let ship = &sim.world.ships[slot];
    let place = ship.standing.course_index.expect("a place") as usize;
    let course = sim.course.as_ref().expect("a course");
    let at = course.position(place).expect("a ring point");
    let driver = sim.line_of(slot).point(ship.driver.index as usize);
    (at.y, driver.y - LINE_LIFT)
}

/// Runs until craft `slot` is on the ground after a flight.
fn until_down(race: &mut Race, slot: usize) {
    let mut flew = false;
    for _ in 0..240 {
        race.tick(&PlayerInputs::none());
        let up = race.core.sim.world.ships[slot].physics.time_airborne > 0.0;
        if flew && !up {
            return;
        }
        flew |= up;
    }
    panic!("craft {slot} never came down");
}

/// Drops craft `slot` from lap `from` of `laps` onto the other lap under it.
fn fall(laps: TwoLaps, slot: usize, from: usize) -> Race {
    let mut race = settled(laps.race());
    let course = race.core.sim.course.clone().expect("a course");
    let place = course.position(point_on(&race, from)).expect("on the ring");
    assert_eq!(place.y, laps.heights[from], "the place is on lap {from}");
    drive_on_from(&mut race, slot, place);
    let upper = laps.heights[from];
    assert_eq!(
        heights(&race, slot),
        (upper, upper),
        "driving on lap {from}"
    );
    let put_back = race.core.sim.respawns[slot];
    let body = &mut race.core.sim.world.ships[slot].physics.body;
    body.position.y = laps.heights[1 - from] + LET_GO;
    until_down(&mut race, slot);
    assert_eq!(
        race.core.sim.respawns[slot], put_back,
        "it fell all the way"
    );
    race
}

/// A fall onto the lap `to`, and what the race says of the craft in the second after it.
fn is_followed_down(first_is_upper: bool) {
    let laps = TwoLaps::over(if first_is_upper {
        [60.0, 0.0]
    } else {
        [0.0, 60.0]
    });
    let from = usize::from(!first_is_upper);
    for slot in 0..2 {
        let mut race = fall(laps, slot, from);
        let position = race.core.sim.world.ships[slot].physics.body.position;
        assert_eq!(heights(&race, slot), (0.0, 0.0), "craft {slot} on landing");
        for _ in 0..SOON {
            race.tick(&PlayerInputs::none());
        }
        let ship = &race.core.sim.world.ships[slot];
        assert_eq!(heights(&race, slot), (0.0, 0.0), "craft {slot} driving on");
        let gone = ship.physics.body.position.distance(position);
        assert!(gone > 50.0, "craft {slot} drove {gone} units on");
        // The lap rules follow the person's craft down, and still no other.
        let followed = ship.standing.course_index.filter(|_| slot == 0);
        assert_eq!(race.core.sim.world.race[slot].course_index, followed);
    }
}

#[test]
fn a_craft_that_falls_to_a_later_stretch_is_placed_on_it() {
    is_followed_down(true);
}

#[test]
fn a_craft_that_falls_to_an_earlier_stretch_is_placed_on_it() {
    is_followed_down(false);
}

#[test]
fn a_put_back_right_after_a_landing_is_to_the_road_landed_on() {
    for slot in 0..2 {
        let mut race = fall(TwoLaps::over([60.0, 0.0]), slot, 0);
        race.reset(slot, None);
        let at = race.core.sim.world.ships[slot].physics.body.position;
        assert!(at.y < 30.0, "craft {slot} was put back at {at:?}");
    }
}

/// A craft on the ground of a [`TwoLaps`], placed on the first lap.
struct Grounded {
    race: Race,
    index: usize,
}

impl Grounded {
    fn on(laps: TwoLaps) -> Self {
        let mut race = laps.race();
        let index = point_on(&race, 0);
        race.core.sim.world.ships[0].standing.course_index = Some(index as u32);
        Self { race, index }
    }

    /// Stands the craft at `offset` from its place on the first lap: along the road's side, the
    /// world's up and its direction.
    fn stand_at(&mut self, offset: Vec3) {
        let sim = &mut self.race.core.sim;
        let course = sim.course.clone().expect("a course");
        let forward = course.tangent(self.index).expect("a ring");
        let side = forward.cross(Vec3::Y);
        let place = course.position(self.index).expect("a ring point");
        sim.world.ships[0].physics.body.position =
            place + side * offset.x + Vec3::Y * offset.y + forward * offset.z;
    }

    /// Whether the craft is taken off the first lap where it stands, as it touches down.
    fn moves_landing(&mut self) -> bool {
        let sim = &mut self.race.core.sim;
        // No tick of slot 0's own.
        sim.world.tick = 1;
        sim.follow_fallen_craft(&[true; MAX_SHIPS]);
        self.moved()
    }

    /// Whether it is within a quarter of a second of standing there.
    fn moves_standing(&mut self) -> bool {
        let sim = &mut self.race.core.sim;
        for _ in 0..15 {
            sim.world.tick += 1;
            sim.follow_fallen_craft(&[false; MAX_SHIPS]);
        }
        self.moved()
    }

    fn moved(&self) -> bool {
        let standing = self.race.core.sim.world.ships[0].standing;
        standing.course_index != Some(self.index as u32)
    }
}

fn lands_off(laps: TwoLaps, offset: Vec3) -> bool {
    let mut craft = Grounded::on(laps);
    craft.stand_at(offset);
    craft.moves_landing()
}

#[test]
fn a_craft_on_a_road_beside_its_own_keeps_its_place() {
    let beside = |heights| TwoLaps {
        beside: 45.0,
        ..TwoLaps::over(heights)
    };
    assert!(!lands_off(beside([0.0, 0.0]), Vec3::new(45.0, 6.0, 0.0)));
    // The same road far enough below is another matter.
    assert!(lands_off(beside([30.0, 0.0]), Vec3::new(45.0, -24.0, 0.0)));
}

/// A craft hovers about 6 over its road, so 18 is where the road above lets go.
#[test]
fn a_road_less_than_eighteen_below_is_not_told_from_ones_own() {
    let hovering_below = |gap: f32| lands_off(TwoLaps::over([gap, 0.0]), Vec3::Y * (6.0 - gap));
    assert!(!hovering_below(17.0));
    assert!(hovering_below(19.0));
}

/// On scenery, not a road: past the lower road's edge, and well over it on something between
/// the two.
#[test]
fn a_craft_that_lands_on_no_road_keeps_its_place() {
    let laps = TwoLaps::over([60.0, 0.0]);
    assert!(lands_off(laps, Vec3::new(15.0, -54.0, 0.0)));
    assert!(!lands_off(laps, Vec3::new(25.0, -54.0, 0.0)));
    assert!(!lands_off(laps, Vec3::new(-25.0, -54.0, 0.0)));
    assert!(!lands_off(laps, Vec3::Y * -35.0));
}

/// Near the edge of a road that stands on its side or hangs upside down, with the second lap's
/// centre line nearer to the craft than its own road's.
#[test]
fn a_craft_on_a_wall_or_a_ceiling_keeps_its_place() {
    let laps = |rolled, beside, height| TwoLaps {
        heights: [0.0, height],
        beside,
        rolled,
    };
    // The road stands on its side: its up is a side of the world, 6 of it is the hover.
    let wall = Vec3::new(-6.0, 15.0, 0.0);
    assert!(!lands_off(laps(1, -10.0, 9.0), wall));
    assert!(!lands_off(
        laps(3, 10.0, 9.0),
        wall * Vec3::new(-1.0, 1.0, 1.0)
    ));
    let ceiling = Vec3::new(15.0, -6.0, 0.0);
    assert!(!lands_off(laps(2, 15.0, -12.0), ceiling));
    // The same places with the road the right way up under them are off it.
    assert!(lands_off(laps(0, -10.0, 9.0), wall));
}

/// It touches something past the road's edge first and slides on without leaving the ground.
#[test]
fn a_craft_that_slides_onto_the_road_below_is_placed_on_it() {
    let mut craft = Grounded::on(TwoLaps::over([60.0, 0.0]));
    craft.stand_at(Vec3::new(25.0, -50.0, 0.0));
    assert!(!craft.moves_landing());
    assert!(!craft.moves_standing());
    craft.stand_at(Vec3::new(10.0, -54.0, 0.0));
    assert!(craft.moves_standing());
}

#[test]
fn a_craft_in_the_air_or_just_put_back_keeps_its_place() {
    let mut craft = Grounded::on(TwoLaps::over([60.0, 0.0]));
    craft.stand_at(Vec3::Y * -54.0);
    craft.race.core.sim.world.ships[0].physics.time_airborne = 0.5;
    assert!(!craft.moves_landing() && !craft.moves_standing());
    craft.race.core.sim.world.ships[0].physics.time_airborne = 0.0;
    craft.race.core.sim.respawn_cooldown[0] = 1;
    assert!(!craft.moves_landing() && !craft.moves_standing());
    craft.race.core.sim.respawn_cooldown[0] = 0;
    assert!(craft.moves_landing());
}

/// The course and the spline sample the ring and every route alike, which is what the law reads
/// a road's height and edges by.
fn every_point_has_its_sample(sim: &RaceSim) {
    let course = sim.course.as_ref().expect("a course");
    let ring = (0..course.len()).map(|i| (RoadPoint::Ring(i), course.position(i).unwrap()));
    let routes = course.routes().iter().enumerate().flat_map(|(route, r)| {
        let points = r.positions.iter().enumerate();
        points.map(move |(sample, &at)| (RoadPoint::Route { route, sample }, at))
    });
    for (point, at) in ring.chain(routes) {
        let sample = sim.sample_at(point).map(|s| Vec3::from_array(s.pos));
        assert_eq!(sample, Some(at), "{point:?}");
    }
}

#[test]
fn every_point_of_a_forked_track_has_its_sample() {
    let track = super::put_back_road::forked_oval();
    let setup = crate::track_race::setup(track, crate::track_race::ship(), 7);
    let race = crate::track_race::start(setup, ViewSetup::headless(), 1);
    assert_eq!(race.core.sim.course.as_ref().unwrap().routes().len(), 1);
    every_point_has_its_sample(&race.core.sim);
}

/// How far apart along the lap two ring points are.
fn apart(course: &Course, a: usize, b: usize) -> f32 {
    let gap = (course.progress_at(a).unwrap() - course.progress_at(b).unwrap()).abs();
    gap.min(course.length() - gap)
}

/// Every stretch of `course` that crosses over another, and the ring point under it.
fn crossings(course: &Course) -> Vec<(usize, usize)> {
    let mut found: Vec<(usize, usize)> = Vec::new();
    for upper in (0..course.len()).step_by(8) {
        if found
            .last()
            .is_some_and(|&(last, _)| apart(course, upper, last) < 100.0)
        {
            continue;
        }
        let at = course.position(upper).unwrap();
        let under = (0..course.len()).find(|&lower| {
            let off = at - course.position(lower).unwrap();
            let plan = Vec3::new(off.x, 0.0, off.z).length();
            plan < 10.0 && (40.0..130.0).contains(&off.y) && apart(course, upper, lower) > 300.0
        });
        found.extend(under.map(|lower| (upper, lower)));
    }
    found
}

/// Drops a craft from every crossing of the `bridge` in `source` onto the road below.
fn falls_at_bridges_crossings(name: &str, source: &str, entry: &str) {
    let start = super::put_back_road::circuit(name, source, entry);
    let mut race = start();
    every_point_has_its_sample(&race.core.sim);
    let course = race.core.sim.course.clone().expect("a course");
    let crossings = crossings(&course);
    println!("{name}: {} crossings", crossings.len());
    assert!(crossings.len() >= 2, "{name} crosses itself");
    for (upper, lower) in crossings {
        drive_on_from(&mut race, 0, course.position(upper).unwrap());
        let below = course.position(lower).unwrap();
        // Straight down: with its speed kept, some are thrown off the road again.
        let body = &mut race.core.sim.world.ships[0].physics.body;
        body.position = below + Vec3::Y * 15.0;
        body.linear_velocity = Vec3::ZERO;
        body.angular_velocity = Vec3::ZERO;
        until_down(&mut race, 0);
        let ship = &race.core.sim.world.ships[0];
        let place = ship.standing.course_index.unwrap() as usize;
        let at = ship.physics.body.position;
        let off = course.position(place).unwrap().distance(at);
        println!("{name}: from {upper} onto {lower}: placed at {place}, {off:.1} units away");
        assert!(apart(&course, place, lower) < 150.0 && off < 45.0);
    }
}

#[test]
#[ignore = "needs the decrypted 2048 packages in data/extracted/vita/"]
fn a_craft_that_falls_at_2048s_crossings_is_placed_on_the_road_below() {
    let Some(source) = oag_testdata::exact("data/extracted/vita/PCSF00007") else {
        return;
    };
    falls_at_bridges_crossings(
        "2048 bridge",
        &source.display().to_string(),
        r"Data\art\published\environments\bridge\track.vex",
    );
}

#[test]
#[ignore = "needs data/images/omega-ps4-eu.pkg"]
fn a_craft_that_falls_at_omegas_crossings_is_placed_on_the_road_below() {
    let Some(image) = oag_testdata::image("omega-ps4-eu.pkg") else {
        return;
    };
    falls_at_bridges_crossings(
        "omega bridge",
        &image.display().to_string(),
        r"data\environments2048\bridge\track.vex",
    );
}
