//! Which road a craft is on where a circuit passes over or beside itself, and so whether it
//! faces back down the track (`docs/gameplay/wrong-way.md`).
//!
//! Each circuit is flown sample by sample along the ring and along every route off it, at
//! several places across the road and heights over it, always facing the road's own way. The
//! nearest sample of the whole track then points the other way in some places
//! ([`Census::nearest_back`]); the road the craft is tracked on never does.
//!
//! **`#[ignore]`d and never run in CI**: it needs the discs and packages. Run with
//! `just test-data`.

use oag_core::math::Vec3;
use oag_race::Course;
use oag_raceplay::{self as race, Spline, catalogue};
use oag_vex::track::Sample;
use oag_vex::{track, vex};

/// Where across the road the craft flies, as a share of its half-width on that side.
const LATERAL: [f32; 3] = [-0.8, 0.0, 0.8];
/// How high over the road, in track units: hovering, and off a crest.
const HEIGHTS: [f32; 2] = [4.0, 20.0];
/// The whole track is searched at one pose in this many.
const NEAREST_STRIDE: usize = 2;
/// Samples between two poses: 2 to 5 units, about a tick at racing speed.
const POSE_STRIDE: usize = 3;
/// The speed a stretch is timed at, in track units a second: a slow corner, so a stretch
/// lasts longer here than in most races.
const SPEED: f32 = 100.0;

/// A stretch of one flight on which a test held.
#[derive(Debug, Clone, Copy)]
struct Place {
    from: Vec3,
    lateral: f32,
    height: f32,
    seconds: f32,
}

/// How often a test held over every flight, and the longest stretch of it.
#[derive(Debug, Default)]
struct Tally {
    poses: usize,
    longest: Option<Place>,
}

impl Tally {
    fn seconds(&self) -> f32 {
        self.longest.map_or(0.0, |place| place.seconds)
    }

    /// Notes one pose; `run` is the stretch the flight is in.
    fn note(&mut self, held: bool, run: &mut Option<Place>, here: Place) {
        if !held {
            *run = None;
            return;
        }
        self.poses += 1;
        let place = run.get_or_insert(Place {
            seconds: 0.0,
            ..here
        });
        place.seconds += here.seconds;
        if place.seconds > self.seconds() {
            self.longest = *run;
        }
    }
}

impl std::fmt::Display for Tally {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} poses", self.poses)?;
        let Some(place) = self.longest else {
            return Ok(());
        };
        let Place {
            from,
            lateral,
            height,
            seconds,
        } = place;
        write!(
            f,
            ", {seconds:.2} s from {from:.1}, {lateral} across, {height} up"
        )
    }
}

#[derive(Debug, Default)]
struct Census {
    poses: usize,
    /// The nearest sample of the whole track reads a craft flown its own way as facing back.
    nearest_back: Tally,
    /// The road the craft is tracked on does.
    tracked_back: Tally,
    /// The road the craft is tracked on does not read a craft turned round as facing back.
    turned_missed: Tally,
}

const BACK: f32 = oag_raceplay::WRONG_WAY_DOT;

fn vec(v: [f32; 3]) -> Vec3 {
    Vec3::from_array(v)
}

fn fly(census: &mut Census, spline: &Spline, course: &Course, road: &[Sample]) {
    for lateral in LATERAL {
        for height in HEIGHTS {
            // The craft came from somewhere: its first fix is on its own road.
            let mut hint = course.locate(vec(road[0].pos), None).map(|l| l.index);
            let (mut near, mut tracked, mut turned) = (None, None, None);
            let mut last = None;
            for (k, pair) in road.windows(2).step_by(POSE_STRIDE).enumerate() {
                let sample = &pair[0];
                // The way the road runs, off its own points: `tangent` is authored, and turned
                // round at a point of `cathedral`.
                let Some(forward) = (vec(pair[1].pos) - vec(sample.pos)).try_normalize() else {
                    continue;
                };
                let side = if lateral < 0.0 {
                    sample.half_width_left
                } else {
                    sample.half_width_right
                };
                let up = (-vec(sample.down)).normalize_or_zero();
                let at = vec(sample.pos) + vec(sample.lateral) * (side * lateral) + up * height;
                let along = course
                    .travel_direction(at, hint)
                    .expect("a course has a direction everywhere");
                hint = course.locate(at, hint).map(|l| l.index);
                let here = Place {
                    from: at,
                    lateral,
                    height,
                    seconds: last.map_or(0.0, |last: Vec3| last.distance(at)) / SPEED,
                };
                last = Some(at);
                census.poses += 1;
                let dot = forward.dot(along);
                census.tracked_back.note(dot < BACK, &mut tracked, here);
                census.turned_missed.note(-dot >= BACK, &mut turned, here);
                if k % NEAREST_STRIDE == 0 {
                    let (_, sample, _) = spline.nearest(at).expect("a track has samples");
                    let tangent = vec(sample.tangent).normalize_or_zero();
                    let here = Place {
                        seconds: here.seconds * NEAREST_STRIDE as f32,
                        ..here
                    };
                    census
                        .nearest_back
                        .note(forward.dot(tangent) < BACK, &mut near, here);
                }
            }
        }
    }
}

/// `path`'s samples, in travel order.
fn samples_of(spline: &Spline, path: u16) -> Vec<Sample> {
    (0..spline.len())
        .filter(|&i| spline.path_of(i) == Some(path))
        .filter_map(|i| spline.sample(i).copied())
        .collect()
}

fn census_of(blob: &[u8]) -> Option<Census> {
    let nodes = vex::nodes(blob).ok()?;
    let node = track::find_node(blob, &nodes)?;
    let ai = track::parse(&blob[node.payload()]).ok()?;
    let course = Course::from_track(&ai, None)?;
    let spline = Spline::from_track(&ai);
    let mut census = Census::default();
    let ring: Vec<Sample> = course
        .path_order()
        .iter()
        .flat_map(|&path| samples_of(&spline, path))
        .collect();
    fly(&mut census, &spline, &course, &ring);
    for route in course.routes() {
        let road: Vec<Sample> = std::iter::once(&route.pre_fork)
            .chain(&route.paths)
            .flat_map(|&path| samples_of(&spline, path))
            .collect();
        fly(&mut census, &spline, &course, &road);
    }
    Some(census)
}

/// The circuits of `title` that `archives` holds and `wanted` names, read once each.
fn sweep(
    archives: &mut oag_assets::Archives,
    title: &'static oag_title::Title,
    wanted: impl Fn(&str) -> bool,
) -> Vec<(String, Census)> {
    let mut names = vec![title.plugin_definition];
    names.extend(title.track_plugin_definition);
    let documents = catalogue::documents(archives, &names);
    let mut out = Vec::new();
    for circuit in catalogue::every_track(&documents) {
        if !wanted(&circuit.id) {
            continue;
        }
        let Ok(blob) = archives.read_name(&circuit.entry_name()) else {
            continue;
        };
        let census = census_of(&blob).unwrap_or_else(|| panic!("{}: no course", circuit.id));
        let [nearest, tracked, turned] = [
            &census.nearest_back,
            &census.tracked_back,
            &census.turned_missed,
        ];
        println!(
            "{:<20} nearest back {nearest}; tracked back {tracked}; turned missed {turned}",
            circuit.id
        );
        out.push((circuit.id, census));
    }
    out
}

/// What holds on every circuit: the tracked road never reads a craft flown its own way as
/// facing back, and reads one turned round so but for a stretch of about a second.
///
/// That stretch is Sebenco Climb's wide hairpin, at 0.8 of the half-width: the nearest point of
/// the centre line is then round the bend, where the road runs across the craft.
fn the_tracked_road_is_the_crafts_own(circuits: &[(String, Census)]) {
    the_tracked_road_errs_for_at_most(0.0, 1.5, circuits);
}

fn the_tracked_road_errs_for_at_most(back: f32, missed: f32, circuits: &[(String, Census)]) {
    for (id, census) in circuits {
        assert!(census.poses > 1_000, "{id}: only {} poses", census.poses);
        assert!(census.tracked_back.seconds() <= back, "{id}: {census:?}");
        assert!(census.turned_missed.seconds() <= missed, "{id}: {census:?}");
    }
}

/// 2048's own circuits; every other one it holds is a re-shipped HD or Fury circuit.
const OWN: [&str; 10] = [
    "square",
    "park",
    "tower",
    "mall",
    "bridge",
    "arena",
    "subway",
    "cathedral",
    "sol",
    "altima",
];

fn sweep_2048(wanted: impl Fn(&str) -> bool) -> Option<Vec<(String, Census)>> {
    let source = oag_testdata::exact("data/extracted/vita/PCSF00007")?;
    let mut archives = oag_2048::open(&source.display().to_string()).expect("mounting 2048");
    Some(sweep(&mut archives, oag_2048::TITLE, wanted))
}

/// 2048's own circuits, whose roads run over and beside each other: on `bridge` the nearest
/// sample of the whole track belongs to another road for whole seconds, and on `park`,
/// `cathedral` and `arena` for longer than the warning waits
/// ([`oag_hud::wrong_way::DELAY`]).
#[test]
#[ignore = "needs the decrypted 2048 packages in data/extracted/vita/"]
fn no_circuit_of_2048s_own_turns_a_craft_round() {
    let Some(circuits) = sweep_2048(|id| OWN.contains(&id)) else {
        return;
    };
    assert!(
        circuits.len() == OWN.len(),
        "only {} circuits",
        circuits.len()
    );
    for name in ["bridge", "park", "cathedral", "arena"] {
        let (_, census) = circuits
            .iter()
            .find(|(id, _)| id == name)
            .unwrap_or_else(|| panic!("no {name}"));
        assert!(census.nearest_back.seconds() > 0.5, "{name}: {census:?}");
    }
    the_tracked_road_is_the_crafts_own(&circuits);
}

/// The HD circuits 2048 re-ships, driven forwards.
#[test]
#[ignore = "needs the decrypted 2048 packages in data/extracted/vita/"]
fn no_hd_circuit_2048_ships_turns_a_craft_round() {
    let Some(circuits) = sweep_2048(|id| !OWN.contains(&id) && !id.ends_with("_R")) else {
        return;
    };
    assert!(circuits.len() >= 16, "only {} circuits", circuits.len());
    the_tracked_road_is_the_crafts_own(&circuits);
}

/// The same circuits reversed.
#[test]
#[ignore = "needs the decrypted 2048 packages in data/extracted/vita/"]
fn no_reversed_circuit_2048_ships_turns_a_craft_round() {
    let Some(circuits) = sweep_2048(|id| id.ends_with("_R")) else {
        return;
    };
    assert!(circuits.len() >= 12, "only {} circuits", circuits.len());
    the_tracked_road_is_the_crafts_own(&circuits);
}

#[test]
#[ignore = "needs the HD/Fury disc in data/images/"]
fn no_hd_circuit_turns_a_craft_round() {
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let mut archives = oag_hd::open(&image.display().to_string()).expect("mounting HD/Fury");
    let circuits = sweep(&mut archives, oag_hd::TITLE, |_| true);
    assert!(circuits.len() >= 16, "only {} circuits", circuits.len());
    the_tracked_road_is_the_crafts_own(&circuits);
}

#[test]
#[ignore = "needs the Omega packages in data/images/"]
fn no_omega_circuit_turns_a_craft_round() {
    let Some(image) = oag_testdata::image("omega-ps4-eu.pkg") else {
        return;
    };
    let mut archives = oag_omega::open(&image.display().to_string()).expect("mounting Omega");
    let circuits = sweep(&mut archives, oag_omega::TITLE, |_| true);
    assert!(circuits.len() >= 26, "only {} circuits", circuits.len());
    the_tracked_road_is_the_crafts_own(&circuits);
}

#[test]
#[ignore = "needs the Pulse disc in data/images/"]
fn no_pulse_circuit_turns_a_craft_round() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let mut archives = oag_pulse::open(&image.display().to_string()).expect("mounting Pulse");
    let circuits = sweep(&mut archives, oag_pulse::TITLE, |_| true);
    assert!(circuits.len() >= 24, "only {} circuits", circuits.len());
    the_tracked_road_is_the_crafts_own(&circuits);
}

#[test]
#[ignore = "needs the Pure disc in data/images/"]
fn no_pure_circuit_turns_a_craft_round() {
    let Some(image) = oag_testdata::image("pure-psp-eu.chd") else {
        return;
    };
    let mut archives = oag_pure::open(&image.display().to_string()).expect("mounting Pure");
    let circuits = sweep(&mut archives, oag_pure::TITLE, |_| true);
    assert!(circuits.len() >= 8, "only {} circuits", circuits.len());
    // Citta Nuova's hairpin does to four poses what Sebenco Climb's does to a craft turned
    // round: well inside the half second the warning waits.
    the_tracked_road_errs_for_at_most(0.2, 2.0, &circuits);
}

/// What one race said of its craft, over the ticks on which a craft flew nose first and was
/// further round the lap a second later: every "facing back" among them is false.
#[derive(Debug, Default)]
struct Flown {
    ticks: usize,
    /// The nearest sample of the whole track calls the craft turned.
    nearest_back: usize,
    /// The longest run of ticks of that, on one craft.
    nearest_run: usize,
    /// The race itself does ([`race::RaceSim::facing_back`]).
    facing_back: usize,
    facing_run: usize,
    /// The race did of a craft that was not flying its own way round: a spin, or a slide back.
    turned: usize,
}

/// Which craft are left in the race.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Field {
    Full,
    Lone,
}

fn flown(options: &race::Options, original: bool, field: Field, ticks: usize) -> Flown {
    const AHEAD: usize = 60;
    let loaded = race::load_sim(options).unwrap_or_else(|e| panic!("{:?}: {e:#}", options.track));
    let difficulty = loaded.setup.difficulty;
    let mut race = race::Race::start(loaded.setup, race::ViewSetup::headless(), loaded.modules);
    if original {
        assert!(race.core.sim.use_original_ai(None, difficulty.level()));
    }
    let count = race.core.sim.ship_count() as usize;
    let player = race.core.sim.world.human_slots().next().unwrap_or(0);
    let mut craft: Vec<usize> = (0..count).filter(|&slot| slot != player).collect();
    if field == Field::Lone {
        for slot in (0..count).filter(|&slot| slot != craft[0]) {
            race.core.sim.world.ships[slot].active = false;
        }
        craft.truncate(1);
    }
    #[derive(Clone, Copy)]
    struct Tick {
        distance: f32,
        nose_first: bool,
        nearest: bool,
        facing: bool,
    }
    let mut flights: Vec<Vec<Tick>> = vec![Vec::new(); craft.len()];
    let parked = oag_gameplay::PlayerInputs::none();
    for _ in 0..ticks {
        race.tick_sim_only(&parked);
        let sim = &race.core.sim;
        let course = sim.course().expect("a closed ring");
        for (&slot, flight) in craft.iter().zip(&mut flights) {
            let ship = &sim.world.ships[slot];
            let body = &ship.physics.body;
            let forward = body.forward();
            let (_, sample, _) = sim.spline().nearest(body.position).expect("samples");
            flight.push(Tick {
                distance: ship.standing.distance(course),
                nose_first: ship.physics.craft_state == oag_physics::CraftState::Racing
                    && body.linear_velocity.dot(forward) > 20.0,
                nearest: forward.dot(vec(sample.tangent).normalize_or_zero()) < BACK,
                facing: sim.facing_back(slot),
            });
        }
        if sim.world.primary_race().finished {
            break;
        }
    }
    let mut out = Flown::default();
    for flight in &flights {
        let (mut near, mut facing) = (0, 0);
        for pair in flight.windows(AHEAD) {
            let (now, later) = (pair[0], pair[AHEAD - 1]);
            let forwards = now.nose_first && later.distance > now.distance + 10.0;
            out.ticks += usize::from(forwards);
            out.turned += usize::from(now.facing && !forwards);
            near = if forwards && now.nearest { near + 1 } else { 0 };
            facing = if forwards && now.facing {
                facing + 1
            } else {
                0
            };
            out.nearest_back += near.min(1);
            out.facing_back += facing.min(1);
            out.nearest_run = out.nearest_run.max(near);
            out.facing_run = out.facing_run.max(facing);
        }
    }
    out
}

fn options_2048(circuit: &str) -> Option<race::Options> {
    let source = oag_testdata::exact("data/extracted/vita/PCSF00007")?;
    Some(race::Options {
        source: source.display().to_string(),
        track: Some(format!(
            r"Data\art\published\environments\{circuit}\track.vex"
        )),
        mode: oag_race::Mode::SingleRace,
        class: "VENOM".to_owned(),
        seed: Some(1),
        ..race::Options::default()
    })
}

/// A full field races `bridge`: the nearest road calls craft turned that are flying their own
/// way round, and the race never does.
#[test]
#[ignore = "needs the decrypted 2048 packages in data/extracted/vita/"]
fn a_field_on_bridge_is_never_told_it_is_turned() {
    // About half the seeds never bring a craft onto a stretch where the nearest road runs back.
    let Some(options) = options_2048("bridge").map(|options| race::Options {
        seed: Some(7),
        ..options
    }) else {
        return;
    };
    let flown = flown(&options, false, Field::Full, 4_800);
    println!("{flown:?}");
    assert!(flown.ticks > 15_000, "{flown:?}");
    assert!(flown.nearest_back > 0, "the count cannot fire: {flown:?}");
    assert_eq!(flown.facing_back, 0, "{flown:?}");
}

/// How often each rule turns a craft round over whole races: both drivers, a full field and a
/// lone craft, on 2048's own circuits and Pulse's, and Pulse's Eliminators.
#[test]
#[ignore = "a scratch sweep: set OAG_SWEEP=1, read the rows"]
fn races_count_their_false_turns() {
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    let mut races: Vec<(String, race::Options)> = OWN
        .iter()
        .filter_map(|id| Some((format!("2048/{id}"), options_2048(id)?)))
        .collect();
    let pulse = oag_testdata::image("pulse-psp-eu.chd").map(|image| image.display().to_string());
    let options = |track: u32, mode, seed| {
        Some(race::Options {
            source: pulse.clone()?,
            track: Some(format!(r"Data\Environments\{track:02}_Track\track.vex")),
            mode,
            class: "VENOM".to_owned(),
            eliminator_kill_target: (mode == oag_race::Mode::Eliminator).then_some(5),
            seed: Some(seed),
            ..race::Options::default()
        })
    };
    for track in [1, 2, 3, 4, 5, 6, 7, 9, 10, 13, 14, 16] {
        races.extend(
            options(track, oag_race::Mode::SingleRace, 1).map(|o| (format!("pulse/{track:02}"), o)),
        );
    }
    let mut jobs: Vec<(String, race::Options, bool, Field, usize)> = Vec::new();
    for original in [false, true] {
        for (name, options) in &races {
            for field in [Field::Full, Field::Lone] {
                jobs.push((name.clone(), options.clone(), original, field, 9_000));
            }
        }
        for seed in 1..=48 {
            if let Some(o) = options(16, oag_race::Mode::Eliminator, seed) {
                jobs.push((
                    format!("elim/16 seed {seed}"),
                    o,
                    original,
                    Field::Full,
                    21_600,
                ));
            }
        }
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                while let Some((name, options, original, field, ticks)) =
                    jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                {
                    let flown = flown(options, *original, *field, *ticks);
                    println!("RACE {name} original={original} {field:?} {flown:?}");
                }
            });
        }
    });
}

/// Every title's own bank holds the warning's cue, under the name the title posts.
#[test]
#[ignore = "needs the discs and packages in data/"]
fn every_title_sounds_the_warning() {
    let sources = [
        oag_testdata::image("pulse-psp-eu.chd"),
        oag_testdata::image("pulse-ps2-eu.chd"),
        oag_testdata::image("pure-psp-eu.chd"),
        oag_testdata::image("hdfury-ps3-eu-dec.iso"),
        oag_testdata::exact("data/extracted/vita/PCSF00007"),
        oag_testdata::image("omega-ps4-eu.pkg"),
    ];
    for source in sources.into_iter().flatten() {
        let source = source.display().to_string();
        let loaded = race::load(&race::Options {
            source: source.clone(),
            class: "VENOM".to_owned(),
            mode: oag_race::Mode::TimeTrial,
            seed: Some(1),
            ..race::Options::default()
        })
        .unwrap_or_else(|e| panic!("{source}: {e:#}"));
        let sounds = &loaded.view.sounds;
        assert!(
            sounds.voices_available(oag_gameplay::cue::Cue::WrongWay),
            "{source}: {:?}",
            sounds.report
        );
    }
}
