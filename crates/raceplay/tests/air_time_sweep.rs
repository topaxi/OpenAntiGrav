//! How long a craft stays in the air on every circuit, flown as a person may fly it, and where
//! the airborne clock would put it back while it is still over its road.
//!
//! Prints only. `#[ignore]`d, and returns early unless `OAG_SWEEP` is set:
//!
//! ```text
//! OAG_SWEEP=1 OAG_AIR_TITLES=2048 OAG_AIR_OUT=<file> \
//!     cargo nextest run --cargo-profile quick -p oag-raceplay air_time_sweep --run-ignored all --no-capture
//! ```
//!
//! This project's driver flies a lap alone through the player's input path. Each take-off is then
//! flown again from a second before the lip with thrust held: stick level, back or forward, a
//! Turbo from a second before the lip to half a second after it, a Barrel Roll, the steering let
//! go. The airborne and the distance trigger are off in the race flown (`OAG_AIR_RULES=title` keeps
//! them); a flight goes on until the craft is down again, and the sweep notes where our trigger and
//! each of the original's two rules would have fired (`docs/gameplay/leaving-the-track.md`,
//! "2048 waits eight seconds").
//! `OAG_AIR_CIRCUITS` and `OAG_AIR_CLASSES` narrow it, `OAG_AIR_TEAMS` names the craft.

use std::collections::VecDeque;
use std::io::Write as _;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use oag_core::math::Vec3;
use oag_gameplay::input::{Button, Input};
use oag_physics::collide::{Ray, Raycaster as _};
use oag_raceplay as race;

/// The longest lap flown, in ticks.
const LAP_TICKS: u64 = 14_000;
/// How long before the lip a flight starts.
const LEAD: u64 = 60;
/// The shortest flight that is a jump.
const JUMP_SECONDS: f32 = 0.6;
/// A craft up for this long never comes down.
const NEVER_DOWN_SECONDS: f32 = 14.0;
const DT: f32 = 1.0 / 60.0;

fn list(name: &str, default: &str) -> Vec<String> {
    std::env::var(name)
        .unwrap_or_else(|_| default.to_string())
        .split(',')
        .filter(|v| !v.is_empty())
        .map(str::to_string)
        .collect()
}

fn source_of(title: &str) -> Option<String> {
    let path = match title {
        "pulse" => oag_testdata::image("data/images/pulse-psp-eu.chd"),
        "hd" => oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso"),
        "2048" => oag_testdata::exact("data/extracted/vita/PCSF00007"),
        "omega" => oag_testdata::image("data/images/omega-ps4-eu.pkg"),
        other => panic!("{other} is no title"),
    };
    path.map(|path| path.display().to_string())
}

pub(crate) fn circuits(source: &str) -> Vec<(String, String)> {
    let opened = oag_source::title::open_source(source, Vec::new(), Vec::new())
        .unwrap_or_else(|e| panic!("{source}: {e:#}"));
    let title = opened.title;
    let mut archives = opened.archives;
    let mut names = vec![title.plugin_definition];
    names.extend(title.track_plugin_definition);
    let documents = race::catalogue::documents(&mut archives, &names);
    race::catalogue::all_tracks_of_kinds(&documents, title.race.circuit_kinds)
        .into_iter()
        .map(|track| (track.id.clone(), track.entry_name()))
        .filter(|(_, entry)| archives.locate(entry).is_some())
        .collect()
}

struct Job {
    title: String,
    source: String,
    id: String,
    entry: String,
    class: String,
    team: Option<String>,
}

/// Where the craft is against its road.
struct Place {
    index: usize,
    distance: f32,
    height: f32,
    lateral: f32,
    /// How far under the craft, straight down, the first floor is.
    floor: Option<f32>,
    upright: f32,
}

fn place(sim: &race::RaceSim) -> Place {
    let body = &sim.world.ships[0].physics.body;
    let at = body.position;
    let floor = sim
        .collision()
        .raycast(
            Ray {
                origin: at,
                direction: Vec3::NEG_Y,
                length: 600.0,
            },
            None,
            false,
        )
        .map(|hit| hit.point.distance(at));
    let Some((index, sample, distance)) = sim.spline().nearest(at) else {
        return Place {
            index: 0,
            distance: f32::NAN,
            height: f32::NAN,
            lateral: f32::NAN,
            floor,
            upright: f32::NAN,
        };
    };
    let up = -Vec3::from_array(sample.down).normalize_or_zero();
    let rel = at - Vec3::from_array(sample.pos);
    let across = rel.dot(Vec3::from_array(sample.lateral));
    let half = if across >= 0.0 {
        sample.half_width_right
    } else {
        sample.half_width_left
    };
    Place {
        index,
        distance,
        height: rel.dot(up),
        lateral: across / half.max(1e-3),
        floor,
        upright: (body.orientation * Vec3::Y).dot(up),
    }
}

/// One way of flying a jump. The stick back is the nose up (`steer_y = -stick_y`).
#[derive(Clone, Copy)]
struct Way {
    pitch: f32,
    turbo_at: Option<u64>,
    roll: bool,
    /// The driver goes on steering in the air, or the stick is left centred from the lip on.
    steered: bool,
}

impl std::fmt::Display for Way {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "stick {:+}", -self.pitch)?;
        if let Some(at) = self.turbo_at {
            write!(f, " turbo {}", i64::try_from(at).unwrap_or(0) - LEAD as i64)?;
        }
        if self.roll {
            write!(f, " roll")?;
        }
        if !self.steered {
            write!(f, " hands off")?;
        }
        Ok(())
    }
}

fn ways() -> Vec<Way> {
    let mut out = Vec::new();
    for turbo_at in std::iter::once(None).chain((0..=8).map(|n| Some(5 + 10 * n))) {
        for pitch in [0.0, -1.0, -0.5, 1.0] {
            for (roll, steered) in [(false, true), (false, false), (true, true)] {
                out.push(Way {
                    pitch,
                    turbo_at,
                    roll,
                    steered,
                });
            }
        }
    }
    out
}

fn snapshot(
    wants: &oag_physics::ShipControls,
    held: &mut Input,
    thrust: bool,
    pitch: f32,
    extra: Option<Button>,
) -> oag_gameplay::PlayerInputs {
    let mut mask = 0;
    if thrust {
        mask |= Button::Cross.bit();
    }
    if let Some(button) = extra {
        mask |= button.bit();
    }
    held.begin_frame(mask);
    oag_gameplay::PlayerInputs::single(oag_gameplay::InputSnapshot {
        buttons: *held,
        stick_x: wants.steer_x,
        stick_y: pitch,
        airbrake_left: wants.airbrake_left,
        airbrake_right: wants.airbrake_right,
    })
}

type Moment = (race::RaceSim, Option<oag_ai::Driver>, Input);

fn fly(
    race: &mut race::Race,
    from: &Moment,
    way: Way,
    head: &str,
    lip: usize,
    turbo: f32,
) -> String {
    race.restore_sim(&from.0);
    let mut driver = from.1;
    let mut held = from.2;
    let (mut air, mut best, mut far, mut tick) = (0.0_f32, 0.0_f32, 0.0_f32, 0_u64);
    let mut flown = false;
    let mut ours = String::from("-\t-\t-\t-\t-\t-\t-\t-");
    let mut far_ticks = 0;
    // When the rule of the HD events and the rule of 2048's own would have put the craft back.
    let (mut hd, mut native) = (None, None);
    let mut far_hd = 0.0_f32;
    // The craft's place on the tick before the end: a put-back has moved it by then.
    let mut last = place(&race.core.sim);
    let mut peak = f32::MIN;
    let before = race.core.sim.respawns_of(0);
    let speed = race.core.sim.world.ships[0]
        .physics
        .body
        .linear_velocity
        .length();
    let end = loop {
        let mut wants = race.core.autopilot_wants(0, &mut driver);
        if tick >= LEAD && !way.steered {
            wants = oag_physics::ShipControls::default();
        }
        let in_air = tick.saturating_sub(LEAD);
        let tap = match (way.roll, in_air) {
            (true, 6..=8 | 18..=20) => Some(Button::Right),
            (true, 12..=14) => Some(Button::Left),
            _ => None,
        };
        if way.turbo_at == Some(tick) {
            race.core.sim.world.ships[0].physics.turbo_timer = turbo;
        }
        let pitch = if tick >= LEAD - 5 { way.pitch } else { 0.0 };
        let inputs = snapshot(&wants, &mut held, true, pitch, tap);
        race.tick_sim_only(&inputs);
        tick += 1;
        let sim = &mut race.core.sim;
        if sim.respawns_of(0) != before {
            break sim
                .last_respawn_cause_of(0)
                .map_or("?", race::RespawnCause::label)
                .to_string();
        }
        let physics = &mut sim.world.ships[0].physics;
        if physics.craft_state != oag_physics::CraftState::Racing {
            break "wrecked".to_string();
        }
        if physics.grounded > 0.0 {
            if air >= 0.3 && tick > LEAD {
                flown = true;
            }
            air = 0.0;
        } else {
            air += DT;
            best = best.max(air);
        }
        let here = place(sim);
        (far, far_ticks) = if here.distance > 200.0 {
            (far + DT, far_ticks + 1)
        } else {
            (0.0, 0)
        };
        peak = peak.max(here.height);
        // The rule every title runs today, which this race has switched off.
        if ours.starts_with('-') && (air > 4.0 || far_ticks >= 30) {
            ours = format!(
                "{}\t{air:.2}\t{}\t{:.0}\t{:.0}\t{:.2}\t{}\t{:.2}",
                if air > 4.0 { "air" } else { "distance" },
                here.index,
                here.distance,
                here.height,
                here.lateral,
                here.floor.map_or("none".into(), |d| format!("{d:.0}")),
                here.upright,
            );
        }
        far_hd = if here.distance > 300.0 {
            far_hd + DT
        } else {
            0.0
        };
        if hd.is_none() && air > 4.0 {
            hd = Some(("air", air));
        } else if hd.is_none() && far_hd > 0.7 {
            hd = Some(("distance", air));
        }
        if native.is_none() && air > 2.0 {
            native = if air > 8.0 {
                Some(("air", air))
            } else if far > 2.0 {
                Some(("distance", air))
            } else if here.upright < 0.0 {
                Some(("over", air))
            } else {
                None
            };
        }
        last = here;
        if flown {
            break "landed".to_string();
        }
        if air > NEVER_DOWN_SECONDS {
            break "never down".to_string();
        }
        if tick > LEAD + 90 && best < 0.3 {
            break "no jump".to_string();
        }
    };
    let fired = |rule: Option<(&str, f32)>| {
        rule.map_or("-".to_string(), |(cause, at)| format!("{cause} {at:.2}"))
    };
    format!(
        "FLIGHT\t{head}\t{lip}\t{}\t{speed:.0}\t{best:.2}\t{end}\t{}\t{:.2}\t{:.0}\t{}\t{peak:.0}\t{ours}\t{}\t{}",
        way,
        last.index,
        last.lateral,
        last.distance,
        last.floor.map_or("none".into(), |d| format!("{d:.0}")),
        fired(hd),
        fired(native),
    )
}

fn sweep(job: &Job) -> Vec<String> {
    let team = job.team.as_deref().unwrap_or("-");
    let head = format!("{}\t{}\t{}/{team}", job.title, job.id, job.class);
    let mut loaded = match race::load_sim(&race::Options {
        source: job.source.clone(),
        class: job.class.clone(),
        mode: oag_race::Mode::SingleRace,
        track: Some(job.entry.clone()),
        seed: Some(1),
        team: job.team.clone(),
        ..race::Options::default()
    }) {
        Ok(loaded) => loaded,
        Err(e) => return vec![format!("NOLOAD\t{head}\t{e:#}")],
    };
    // As a fired Turbo writes it.
    let turbo = loaded
        .setup
        .weapons
        .as_ref()
        .and_then(|weapons| weapons.simple(oag_tables::weapons::Weapon::Turbo))
        .map_or(0.0, |simple| simple.time);
    let triggers = loaded.setup.reset_triggers;
    // `OAG_AIR_RULES=title` flies under the title's own triggers, as a player does.
    if std::env::var("OAG_AIR_RULES").as_deref() != Ok("title") {
        loaded.setup.reset_triggers.airborne = triggers.airborne.enabled(false);
        loaded.setup.reset_triggers.distance = triggers.distance.enabled(false);
    }
    let mut race = race::Race::start(loaded.setup, race::ViewSetup::headless(), loaded.modules);
    for slot in 1..usize::from(race.core.sim.ship_count()) {
        race.core.sim.world.ships[slot].active = false;
    }
    let mut out = vec![format!(
        "LOAD\t{head}\tairborne {} s\tturbo {turbo} s\tsamples {}",
        triggers.airborne_seconds,
        race.core.sim.spline().len()
    )];
    let mut ring: VecDeque<Moment> = VecDeque::new();
    let mut driver = None;
    let mut held = Input::new();
    let mut lips: Vec<(usize, Moment)> = Vec::new();
    let (mut close, mut worst_close, mut worst_at) = (0_u64, 0_u64, 0_usize);
    let (mut longest, mut longest_at, mut backs) = (0.0_f32, 0_usize, Vec::new());
    let mut air_from = 0;
    let mut noted = false;
    let mut respawns = 0;
    let mut ticks = 0;
    for tick in 0..LAP_TICKS {
        ticks = tick;
        ring.push_back((race.snapshot_sim(), driver, held));
        // The lip is up to a jump's length back when the flight is found to be one.
        if ring.len() > 160 {
            ring.pop_front();
        }
        let wants = race.core.autopilot_wants(0, &mut driver);
        let inputs = snapshot(&wants, &mut held, wants.thrust > 0.3, wants.steer_y, None);
        race.tick_sim_only(&inputs);
        let sim = &race.core.sim;
        let physics = &sim.world.ships[0].physics;
        let air = physics.time_airborne;
        if sim.respawns_of(0) != respawns {
            respawns = sim.respawns_of(0);
            backs.push(format!(
                "{}@{}",
                sim.last_respawn_cause_of(0)
                    .map_or("?", race::RespawnCause::label),
                place(sim).index
            ));
            noted = true;
        }
        if physics.grounded > 0.0 {
            noted = false;
            close = 0;
            air_from = tick;
        } else {
            let here = place(sim);
            if air > longest {
                longest = air;
                longest_at = here.index;
            }
            close = if here.floor.is_some_and(|d| d < 6.0) {
                close + 1
            } else {
                0
            };
            if close > worst_close {
                worst_close = close;
                worst_at = here.index;
            }
            if air >= JUMP_SECONDS && !noted && tick > oag_race::COUNTDOWN_TICKS {
                noted = true;
                let back = usize::try_from(tick - air_from + LEAD).expect("ticks");
                if let Some(moment) = ring.len().checked_sub(back).and_then(|i| ring.get(i)) {
                    let lip = ring
                        .get(ring.len() - usize::try_from(tick - air_from).expect("ticks"))
                        .map_or(0, |m| place(&m.0).index);
                    if lips.iter().all(|(known, _)| known.abs_diff(lip) > 40) {
                        lips.push((lip, moment.clone()));
                    }
                }
            }
        }
        if sim.world.ships[0].standing.lap > 2 || sim.world.ships[0].standing.finished() {
            break;
        }
    }
    out.push(format!(
        "LAPS\t{head}\tticks {ticks}\tlap {}\tlongest air {longest:.2}@{longest_at}\t\
         off the probes over a floor under 6 units {:.2} s@{worst_at}\tjumps {}\tput back {backs:?}",
        race.core.sim.world.ships[0].standing.lap,
        worst_close as f32 * DT,
        lips.len(),
    ));
    for (lip, moment) in &lips {
        for way in ways() {
            out.push(fly(&mut race, moment, way, &head, *lip, turbo));
        }
    }
    out
}

/// A `FLIGHT` row per take-off and way of flying it: title, circuit, class and team, the lip's
/// sample, the way, the speed a second before the lip, the longest air time, how it ended, the
/// sample, lateral place (1 is the road's edge), distance and floor under the craft there, the
/// highest over the line; then the trigger that would have put the craft back first, with the air
/// time, sample, distance, height, lateral place, floor and how upright the craft is there; then
/// when the HD events' rule and when 2048's own would have fired.
#[test]
#[ignore = "a sweep: set OAG_SWEEP"]
fn air_time_sweep() {
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    let only = list("OAG_AIR_CIRCUITS", "");
    let mut jobs = Vec::new();
    for title in list("OAG_AIR_TITLES", "2048,omega,hd") {
        let Some(source) = source_of(&title) else {
            println!("MISSING\t{title}");
            continue;
        };
        for (id, entry) in circuits(&source) {
            if !only.is_empty() && !only.contains(&id) {
                continue;
            }
            for class in list("OAG_AIR_CLASSES", "VENOM,FLASH,RAPIER,PHANTOM") {
                for team in list("OAG_AIR_TEAMS", "-") {
                    jobs.push(Job {
                        title: title.clone(),
                        source: source.clone(),
                        id: id.clone(),
                        entry: entry.clone(),
                        class: class.clone(),
                        team: (team != "-").then_some(team),
                    });
                }
            }
        }
    }
    let threads: usize = list("OAG_AIR_THREADS", "6")[0].parse().expect("threads");
    let file = std::env::var_os("OAG_AIR_OUT")
        .map(|path| Mutex::new(std::fs::File::create(path).expect("the output file")));
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some(job) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let rows = sweep(job).join("\n");
                    match &file {
                        Some(file) => writeln!(file.lock().unwrap(), "{rows}").expect("a row"),
                        None => println!("{rows}"),
                    }
                }
            });
        }
    });
}
