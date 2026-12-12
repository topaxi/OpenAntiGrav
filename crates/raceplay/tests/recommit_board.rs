//! Scratch board: how often, and when, our AI re-commits its side of a fork
//! (`RaceSim::recommit`), next to what the field's racing costs, on the circuits
//! `docs/ghidra/functions/psp-pulse-usa/ai-branch-choice.md` ("Re-commits on
//! `05_Track`, measured") and the parked state-2 port were judged on.
//!
//! `#[ignore]`d and gated on `OAG_SWEEP`, printing rather than asserting. Single
//! Race, VENOM (`OAG_CLASS`), the player parked with no input. Per circuit, AI level
//! (Elite and Novice) and seed (`OAG_SEEDS`, default 4), one `ROW` line for the
//! field of opponents and one for a lone opponent (slot 1, every other slot off):
//! wall-contact ticks, respawns, mean lap time, mean shield at each lap's end
//! (per-lap) and at the end of the run (end), re-commits per craft per lap, and
//! each re-commit's delay from the craft's last touchdown, flips, re-commits in
//! the air and at `05_Track`'s pre-merge spot, and each craft's shield loss by
//! source (walls charged, craft contact, weapons) and how many were eliminated
//! (an `ELIM` line each, with that craft's loss by source). Pure's race circuits
//! are flown with Pulse's craft, as the Pure campaign in Pulse races them.
//! `OAG_WEAPONS=off` (or `on`) overrides the weapons switch. `OAG_AI=original`
//! flies the original's driver at the level the game flies the difficulty at
//! (`OAG_LEVEL` overrides; `0` is `ai_contact_duration_board`'s setup).
//! `OAG_WALL_AFTER` sets the `wall after contact` window (default 60 ticks).
//! `OAG_CONTACTS=1` adds a `CONTACTS` line per run (craft-to-craft contact
//! episodes by length, by how they began and by corridor width, with what
//! each cost) and `OAG_CONTACT_LINES=1` a `CONTACT` line per episode;
//! `OAG_TRACE_PAIR=a,b,from,to` prints the pair's gap, offset, speeds and
//! throttles per tick; `OAG_REPORT=1` prints the loader report. `OAG_ONLY` narrows to
//! labels containing it; `OAG_EVENTS=1` prints every re-commit, every wall
//! episode of 30 ticks or more and every respawn with its cause, each with the ticks
//! since that craft's last craft contact.
//!
//! ```sh
//! OAG_SWEEP=1 OAG_REQUIRE_GAME_DATA=1 cargo nextest run --release -p oag-raceplay \
//!   --run-ignored all --no-capture recommit_board
//! ```

use oag_gameplay::PlayerInputs;
use oag_raceplay as race;

/// A whole race at VENOM is under 10,000 ticks; the run stops once every
/// measured craft has finished or left the race.
const TICKS: u64 = 16_000;

struct Circuit {
    label: &'static str,
    source: Option<std::path::PathBuf>,
    track: &'static str,
    /// Another title's source the craft fly from (the two-title race), or `None`.
    craft: Option<std::path::PathBuf>,
}

fn circuits() -> Vec<Circuit> {
    let pulse = oag_testdata::image("data/images/pulse-psp-usa.chd");
    let omega = oag_testdata::exact("data/images/omega-ps4-eu.pkg");
    let vita = oag_testdata::exact("data/extracted/vita/PCSF00007");
    let pure = oag_testdata::image("data/images/pure-psp-usa.chd");
    // Pure's circuits flown with Pulse's craft and handling, as the Pure campaign in Pulse
    // races them.
    let pure_on_pulse = |label, track| Circuit {
        label,
        source: pure.clone(),
        track,
        craft: pulse.clone(),
    };
    let mut circuits = vec![
        pure_on_pulse(
            "pure/blue-ridge",
            r"Data\Environments\07_Blue_Ridge\track.vex",
        ),
        pure_on_pulse("pure/sinucit", r"Data\Environments\08_Sinucit\track.vex"),
        pure_on_pulse("pure/vineta-k", r"Data\Environments\01_Vineta_K\track.vex"),
        pure_on_pulse(
            "pure/modesto",
            r"Data\Environments\03_Modesto_Heights\track.vex",
        ),
        pure_on_pulse(
            "pure/chenghou",
            r"Data\Environments\04_Chenghou_Project\track.vex",
        ),
        pure_on_pulse(
            "pure/citta-nuova",
            r"Data\Environments\09_Citta_Nuova_V\track.vex",
        ),
        pure_on_pulse(
            "pure/sebenco",
            r"Data\Environments\10_Sebenco_Climb\track.vex",
        ),
        pure_on_pulse("pure/sol-2", r"Data\Environments\12_Sol_2\track.vex"),
    ];
    circuits.extend(vec![
        Circuit {
            label: "pulse/05_Track",
            source: pulse.clone(),
            track: r"Data\Environments\05_Track\track.vex",
            craft: None,
        },
        Circuit {
            label: "pulse/01_Track",
            source: pulse,
            track: r"Data\Environments\01_Track\track.vex",
            craft: None,
        },
        Circuit {
            label: "omega/park",
            source: omega.clone(),
            track: r"Data\Environments2048\park\track.vex",
            craft: None,
        },
        Circuit {
            label: "omega/subway",
            source: omega,
            track: r"Data\Environments2048\subway\track.vex",
            craft: None,
        },
        Circuit {
            label: "2048/cathedral",
            source: vita.clone(),
            track: r"Data\art\published\environments\cathedral\track.vex",
            craft: None,
        },
        Circuit {
            label: "2048/bridge",
            source: vita,
            track: r"Data\art\published\environments\bridge\track.vex",
            craft: None,
        },
    ]);
    circuits
}

fn env_or<T: std::str::FromStr>(name: &str, default: T) -> T {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

/// One re-commit: the routes it moved between, the ticks since the craft last
/// touched down, and where.
struct Event {
    from: u16,
    to: u16,
    after_touchdown: Option<u64>,
    x: f32,
    /// Made while the craft was in the air.
    airborne: bool,
    /// Back onto the side the craft's previous re-commit left, within
    /// [`FLIP_TICKS`] of it.
    flip: bool,
    /// At `05_Track`'s pre-merge spot, where the original re-commits 9 times in
    /// 262 passages (`ai-branch-choice.md`, "Re-commits on `05_Track`").
    pre_merge: bool,
}

/// A re-commit back within this many ticks of the last one is a flip.
const FLIP_TICKS: u64 = 60;

#[derive(Default)]
struct Row {
    wall: u32,
    respawns: u32,
    laps: Vec<u64>,
    /// Shield at each completed lap's end, summed and counted per lap number.
    lap_shield: Vec<(f32, u32)>,
    end_shield: f32,
    recommits: u32,
    events: Vec<Event>,
    /// Shield lost per craft, by source: walls (charged), craft contact, weapons.
    wall_shield: f32,
    pair_shield: f32,
    weapon_shield: f32,
    /// Measured craft out of the race unfinished (destroyed).
    eliminated: u32,
    /// Closed contact episodes (`OAG_CONTACTS`).
    episodes: Vec<Episode>,
    /// Of [`Self::wall`], the ticks within [`wall_after_contact`] ticks of the
    /// same craft's last craft-to-craft contact.
    wall_after_contact: u32,
}

/// How soon after a craft contact a wall tick counts as following it: 60 ticks,
/// or `OAG_WALL_AFTER`.
fn wall_after_contact() -> u64 {
    env_or("OAG_WALL_AFTER", 60)
}

/// One run of craft-to-craft contact between a pair, ended by [`EPISODE_GAP`]
/// ticks without a touch.
#[derive(Clone, Copy, Default)]
struct Episode {
    a: usize,
    b: usize,
    /// Either side is the parked player.
    player: bool,
    first: u64,
    last: u64,
    ticks: u32,
    /// Shield the pair lost over the episode, summed over both.
    lost: f32,
    index: u32,
    /// Line-index lead of `a` over `b` at the first touch (positive: `a` ahead).
    lead: i32,
    /// Lateral offsets from the line at the first touch, and the corridor's width.
    lat_a: f32,
    lat_b: f32,
    width: f32,
    /// Speeds at the first touch, and the closing speed along the line.
    speed_a: f32,
    speed_b: f32,
    closing: f32,
}

const EPISODE_GAP: u64 = 30;

fn note_contacts(
    sim: &race::RaceSim,
    label: &str,
    tick: u64,
    player: usize,
    seen: &mut [f32],
    open: &mut std::collections::BTreeMap<(usize, usize), Episode>,
    row: &mut Row,
) {
    let count = seen.len();
    let now = sim.world.tick;
    let touching: Vec<(usize, oag_raceplay::ContactReport)> = (0..count)
        .filter_map(|slot| {
            sim.last_contact_of(slot)
                .filter(|c| c.craft && c.tick + 1 == now)
                .map(|c| (slot, c))
        })
        .collect();
    let mut lost = vec![0.0f32; count];
    for slot in 0..count {
        let total = sim.pair_shield_lost_of(slot);
        lost[slot] = total - seen[slot];
        seen[slot] = total;
    }
    for (i, (a, ca)) in touching.iter().enumerate() {
        for (b, cb) in &touching[i + 1..] {
            if ca.point != cb.point {
                continue;
            }
            let (a, b) = (*a, *b);
            let entry = open.entry((a, b)).or_insert_with(|| {
                let ship_a = &sim.world.ships[a];
                let ship_b = &sim.world.ships[b];
                let line = sim.line_of(a);
                let index = ship_a.driver.index as usize;
                let frame = line.corridor_at(index).unwrap_or_default();
                let at = line.point(index);
                let ahead = (line.point((index + 1) % line.len()) - at).normalize_or_zero();
                let lateral = |p: oag_core::math::Vec3| (p - at).dot(frame.lateral);
                let va = ship_a.physics.body.linear_velocity;
                let vb = ship_b.physics.body.linear_velocity;
                let n = line.len() as i32;
                let mut lead = ship_a.driver.index as i32 - ship_b.driver.index as i32;
                if lead > n / 2 {
                    lead -= n;
                } else if lead < -n / 2 {
                    lead += n;
                }
                // Closing speed: the one behind's speed along the line less the one ahead's.
                let (behind, front) = if lead >= 0 { (vb, va) } else { (va, vb) };
                Episode {
                    a,
                    b,
                    player: a == player || b == player,
                    first: tick,
                    last: tick,
                    index: ship_a.driver.index,
                    lead,
                    lat_a: lateral(ship_a.physics.body.position),
                    lat_b: lateral(ship_b.physics.body.position),
                    width: frame.right - frame.left,
                    speed_a: va.length(),
                    speed_b: vb.length(),
                    closing: (behind - front).dot(ahead),
                    ..Episode::default()
                }
            });
            entry.last = tick;
            entry.ticks += 1;
            entry.lost += lost[a] + lost[b];
        }
    }
    let ended: Vec<(usize, usize)> = open
        .iter()
        .filter(|(_, e)| tick - e.last > EPISODE_GAP)
        .map(|(k, _)| *k)
        .collect();
    for key in ended {
        let episode = open.remove(&key).expect("listed");
        close(label, episode, row);
    }
}

fn close(label: &str, e: Episode, row: &mut Row) {
    if std::env::var_os("OAG_CONTACT_LINES").is_some() {
        println!(
            "CONTACT {label} {}-{}{} ticks {}-{} touching {} lost {:.1} index {} lead {} \
             lat {:.1}/{:.1} width {:.1} speed {:.0}/{:.0} closing {:.1}",
            e.a,
            e.b,
            if e.player { " (player)" } else { "" },
            e.first,
            e.last,
            e.ticks,
            e.lost,
            e.index,
            e.lead,
            e.lat_a,
            e.lat_b,
            e.width,
            e.speed_a,
            e.speed_b,
            e.closing,
        );
    }
    row.episodes.push(e);
}

fn run(circuit: &Circuit, difficulty: oag_ai::Difficulty, seed: u64, lone: bool) -> Option<Row> {
    let source = circuit.source.as_ref()?;
    let loaded = race::load_sim(&race::Options {
        source: source.display().to_string(),
        class: std::env::var("OAG_CLASS").unwrap_or_else(|_| "VENOM".into()),
        mode: oag_race::Mode::SingleRace,
        difficulty,
        track: Some(circuit.track.to_string()),
        seed: Some(seed),
        // `OAG_CRAFT=<source>` flies another title's craft on any circuit.
        craft_source: std::env::var("OAG_CRAFT")
            .ok()
            .or_else(|| circuit.craft.as_ref().map(|p| p.display().to_string())),
        // `OAG_WEAPONS=off` races without weapons, so weapon fire and our walls separate.
        weapons_override: match std::env::var("OAG_WEAPONS").as_deref() {
            Ok("off") => Some(false),
            Ok("on") => Some(true),
            _ => None,
        },
        ..race::Options::default()
    })
    .unwrap_or_else(|e| panic!("{}: {e:#}", circuit.label));
    if std::env::var_os("OAG_REPORT").is_some() {
        for line in &loaded.report {
            println!("REPORT {line}");
        }
    }
    let mut race = race::Race::start(loaded.setup, race::ViewSetup::headless(), loaded.modules);
    if std::env::var("OAG_AI").as_deref() == Ok("original") {
        // The level the game flies a race box at (`oag_game::ai_choice`); `OAG_LEVEL` overrides.
        let level = env_or("OAG_LEVEL", difficulty.level());
        if !race.core.sim.use_original_ai(None, level) {
            println!("FALLBACK {}: this project's driver flies", circuit.label);
        }
    }
    let count = race.core.sim.ship_count() as usize;
    let player = race.core.sim.world.human_slots().next().unwrap_or(0);
    let measured: Vec<usize> = if lone {
        for slot in (0..count).filter(|s| *s != 1) {
            race.core.sim.world.ships[slot].active = false;
        }
        vec![1]
    } else {
        (0..count).filter(|s| *s != player).collect()
    };
    let mut row = Row::default();
    let mut lap = vec![0u32; count];
    let mut lap_started = vec![0u64; count];
    let mut touchdown = vec![None::<u64>; count];
    let mut airborne = vec![false; count];
    let mut seen = vec![0u32; count];
    let mut route = vec![0u16; count];
    let mut walls = vec![0u32; count];
    let mut episode = vec![None::<(u64, u32)>; count];
    let mut respawns = vec![0u32; count];
    let mut last_event = vec![None::<(u64, u16)>; count];
    let mut out = vec![false; count];
    // `OAG_PAIR_BINS=<width>`: pair-contact ticks and shield lost to them by line-index bin.
    let pair_bin: Option<usize> = std::env::var("OAG_PAIR_BINS")
        .ok()
        .and_then(|v| v.parse().ok());
    let mut pair_ticks = vec![0u32; count];
    let mut pair_lost = vec![0.0f32; count];
    let mut bins: std::collections::BTreeMap<usize, (u32, f32)> = std::collections::BTreeMap::new();
    let events = std::env::var_os("OAG_EVENTS").is_some();
    let contacts = std::env::var_os("OAG_CONTACTS").is_some();
    let wall_after = wall_after_contact();
    // `OAG_TRACE_PAIR=a,b,from,to`: per tick, the pair's gap, offset, speeds and throttles.
    let trace_pair: Option<(usize, usize, u64, u64)> =
        std::env::var("OAG_TRACE_PAIR").ok().and_then(|v| {
            let n: Vec<u64> = v.split(',').filter_map(|x| x.parse().ok()).collect();
            (n.len() == 4).then(|| (n[0] as usize, n[1] as usize, n[2], n[3]))
        });
    let mut pair_seen = vec![0.0f32; count];
    let mut wall_prev = vec![0u32; count];
    let mut touched_at: Vec<Option<u64>> = vec![None; count];
    let mut open: std::collections::BTreeMap<(usize, usize), Episode> =
        std::collections::BTreeMap::new();
    for tick in 1..=TICKS {
        race.tick_sim_only(&PlayerInputs::none());
        let sim = &race.core.sim;
        if let Some((a, b, from, to)) = trace_pair
            && (from..=to).contains(&tick)
            && let Some(course) = sim.course()
        {
            let (sa, sb) = (&sim.world.ships[a], &sim.world.ships[b]);
            let fwd = sa.physics.body.forward();
            let touch = sim
                .last_contact_of(a)
                .is_some_and(|c| c.craft && c.tick + 1 == sim.world.tick);
            println!(
                "TRACE {tick} gap {:.2} offset {:.2} va {:.1} vb {:.1} thrust {:.0}/{:.0} brake {:.0}/{:.0} idx {} touch {touch} len {:.2}/{:.2} wid {:.2}",
                sb.standing.distance(course) - sa.standing.distance(course),
                (sb.physics.body.position - sa.physics.body.position).dot(sa.physics.body.right()),
                sa.physics.body.linear_velocity.dot(fwd),
                sb.physics.body.linear_velocity.dot(fwd),
                sa.physics.thrust,
                sb.physics.thrust,
                sa.physics.brake,
                sb.physics.brake,
                sa.driver.index,
                sa.handling.dimensions.length,
                sb.handling.dimensions.length,
                sa.handling.dimensions.width,
            );
        }
        if contacts {
            note_contacts(
                sim,
                circuit.label,
                tick,
                player,
                &mut pair_seen,
                &mut open,
                &mut row,
            );
        }
        for &slot in &measured {
            let ship = &sim.world.ships[slot];
            // A wall report the same tick overwrites a craft one, so this
            // undercounts the craft contacts a little.
            if sim
                .last_contact_of(slot)
                .is_some_and(|c| c.craft && c.tick + 1 == sim.world.tick)
            {
                touched_at[slot] = Some(tick);
            }
            let wall_now = sim.wall_contact_ticks_of(slot);
            if touched_at[slot].is_some_and(|at| tick - at <= wall_after) {
                row.wall_after_contact += wall_now - wall_prev[slot];
            }
            wall_prev[slot] = wall_now;
            let up = ship.physics.time_airborne > 0.0;
            if airborne[slot] && !up {
                touchdown[slot] = Some(tick);
            }
            airborne[slot] = up;
            let now = sim.recommits_of(slot);
            if now > seen[slot] {
                let to = ship.driver.branching.route;
                let p = ship.physics.body.position;
                let event = Event {
                    from: route[slot],
                    to,
                    after_touchdown: touchdown[slot].map(|t| tick - t),
                    x: p.x,
                    airborne: up,
                    flip: last_event[slot]
                        .is_some_and(|(at, from)| tick - at <= FLIP_TICKS && from == to),
                    pre_merge: circuit.label == "pulse/05_Track"
                        && (-760.0..=-680.0).contains(&p.x)
                        && (160.0..=225.0).contains(&p.z),
                };
                last_event[slot] = Some((tick, event.from));
                if events {
                    println!(
                        "EVENT {} {difficulty} seed {seed} slot {slot} tick {tick} route {} -> {} after touchdown {:?} pos {:?}",
                        circuit.label,
                        event.from,
                        event.to,
                        event.after_touchdown,
                        ship.physics.body.position
                    );
                }
                row.events.push(event);
                seen[slot] = now;
            }
            if events {
                let wall = sim.wall_contact_ticks_of(slot);
                if wall > walls[slot] {
                    episode[slot].get_or_insert((tick, ship.driver.index));
                } else if let Some((from, index)) = episode[slot].take()
                    && tick - from >= 30
                {
                    println!(
                        "WALL {} {difficulty} seed {seed} slot {slot} ticks {from}-{tick} index {index} route {} \
                         contact before {:?} pos {:?}",
                        circuit.label,
                        ship.driver.branching.route,
                        touched_at[slot].map(|at| from.saturating_sub(at)),
                        ship.physics.body.position
                    );
                }
                walls[slot] = wall;
                let now = sim.respawns_of(slot);
                if now > respawns[slot] {
                    println!(
                        "RESPAWN {} {difficulty} seed {seed} slot {slot} tick {tick} cause {:?} \
                         since craft contact {:?} route {} pos {:?}",
                        circuit.label,
                        sim.last_respawn_cause_of(slot),
                        touched_at[slot].map(|at| tick - at),
                        ship.driver.branching.route,
                        ship.physics.body.position
                    );
                }
                respawns[slot] = now;
            }
            let gone = !ship.standing.finished()
                && ship.physics.craft_state != oag_physics::CraftState::Racing;
            if gone && !out[slot] {
                println!(
                    "ELIM {} {difficulty} seed {seed} slot {slot} tick {tick} lap {} index {} \
                     lost wall {:.1} pair {:.1} weapon {:.1} respawns {}",
                    circuit.label,
                    ship.standing.lap,
                    ship.driver.index,
                    sim.wall_shield_charged_of(slot),
                    sim.pair_shield_lost_of(slot),
                    sim.weapon_shield_lost_of(slot),
                    sim.respawns_of(slot),
                );
            }
            out[slot] = gone;
            if let Some(width) = pair_bin {
                let ticks = sim.pair_contact_ticks_of(slot);
                let lost = sim.pair_shield_lost_of(slot);
                let entry = bins.entry(ship.driver.index as usize / width).or_default();
                entry.0 += ticks - pair_ticks[slot];
                entry.1 += lost - pair_lost[slot];
                pair_ticks[slot] = ticks;
                pair_lost[slot] = lost;
            }
            route[slot] = ship.driver.branching.route;
            let now_lap = ship.standing.lap;
            if now_lap != lap[slot] {
                if lap[slot] > 0 {
                    row.laps.push(tick - lap_started[slot]);
                    let k = lap[slot] as usize - 1;
                    if row.lap_shield.len() <= k {
                        row.lap_shield.resize(k + 1, (0.0, 0));
                    }
                    row.lap_shield[k].0 += ship.physics.shield;
                    row.lap_shield[k].1 += 1;
                }
                lap[slot] = now_lap;
                lap_started[slot] = tick;
            }
        }
        if measured.iter().all(|&s| {
            let ship = &sim.world.ships[s];
            ship.standing.finished() || ship.physics.craft_state != oag_physics::CraftState::Racing
        }) {
            break;
        }
    }
    for (_, episode) in std::mem::take(&mut open) {
        close(circuit.label, episode, &mut row);
    }
    if let Some(width) = pair_bin {
        for (bin, (ticks, lost)) in &bins {
            if *ticks > 0 {
                println!(
                    "PAIRBIN {} {difficulty} seed {seed} from {} ticks {ticks} lost {lost:.1}",
                    circuit.label,
                    bin * width
                );
            }
        }
    }
    let sim = &race.core.sim;
    for &slot in &measured {
        row.wall += sim.wall_contact_ticks_of(slot);
        row.respawns += sim.respawns_of(slot);
        row.recommits += sim.recommits_of(slot);
        row.end_shield += sim.world.ships[slot].physics.shield / measured.len() as f32;
        row.wall_shield += sim.wall_shield_charged_of(slot) / measured.len() as f32;
        row.pair_shield += sim.pair_shield_lost_of(slot) / measured.len() as f32;
        row.weapon_shield += sim.weapon_shield_lost_of(slot) / measured.len() as f32;
        let ship = &sim.world.ships[slot];
        row.eliminated += u32::from(
            !ship.standing.finished()
                && ship.physics.craft_state != oag_physics::CraftState::Racing,
        );
    }
    Some(row)
}

fn median(values: &mut [u64]) -> Option<u64> {
    values.sort_unstable();
    values.get(values.len() / 2).copied()
}

fn print(label: &str, who: &str, difficulty: oag_ai::Difficulty, seed: u64, row: &Row) {
    let laps = row.laps.len() as f32;
    let mean_lap = row.laps.iter().sum::<u64>() as f32 / laps.max(1.0) / 60.0;
    let per_lap: Vec<String> = row
        .lap_shield
        .iter()
        .map(|(s, n)| format!("{:.1}", s / (*n).max(1) as f32))
        .collect();
    let mut delays: Vec<u64> = row
        .events
        .iter()
        .filter_map(|e| e.after_touchdown)
        .collect();
    let (lo, hi) = (delays.iter().min().copied(), delays.iter().max().copied());
    let med = median(&mut delays);
    let onto: u32 = row
        .events
        .iter()
        .filter(|e| e.from == 0 && e.to != 0)
        .count() as u32;
    let flips = row.events.iter().filter(|e| e.flip).count();
    let in_air = row.events.iter().filter(|e| e.airborne).count();
    let pre_merge = row.events.iter().filter(|e| e.pre_merge).count();
    let mut xs: Vec<f32> = row.events.iter().map(|e| e.x).collect();
    xs.sort_by(f32::total_cmp);
    let class = std::env::var("OAG_CLASS").unwrap_or_else(|_| "VENOM".into());
    println!(
        "ROW {label} {class} {who} {difficulty} seed {seed} | wall {} resp {} lap {mean_lap:.2}s laps {} \
         | shield per-lap [{}] end {:.1} | recommits {} per craft-lap {:.2} (ring->route {onto}) \
         delay median {med:?} range {lo:?}-{hi:?} x median {:?} | flips {flips} in-air {in_air} \
         pre-merge {pre_merge} | lost per craft wall {:.1} pair {:.1} weapon {:.1} | eliminated {} \
         | wall after contact {}",
        row.wall,
        row.respawns,
        row.laps.len(),
        per_lap.join(" "),
        row.end_shield,
        row.recommits,
        row.recommits as f32 / laps.max(1.0),
        xs.get(xs.len() / 2),
        row.wall_shield,
        row.pair_shield,
        row.weapon_shield,
        row.eliminated,
        row.wall_after_contact,
    );
    if !row.episodes.is_empty() {
        print_contacts(label, who, difficulty, seed, row);
    }
}

/// One `CONTACTS` line: the run's contact episodes by length, by how they
/// began (alongside or from behind) and by corridor width, with the shield
/// each share cost.
fn print_contacts(label: &str, who: &str, difficulty: oag_ai::Difficulty, seed: u64, row: &Row) {
    let ai: Vec<&Episode> = row.episodes.iter().filter(|e| !e.player).collect();
    let player_lost: f32 = row
        .episodes
        .iter()
        .filter(|e| e.player)
        .map(|e| e.lost)
        .sum();
    let total: f32 = ai.iter().map(|e| e.lost).sum();
    let mut lengths: Vec<u64> = ai.iter().map(|e| e.ticks as u64).collect();
    let med = median(&mut lengths);
    let p90 = lengths.get(lengths.len() * 9 / 10).copied();
    let share = |f: &dyn Fn(&Episode) -> bool| -> (usize, f32) {
        let picked: Vec<&&Episode> = ai.iter().filter(|e| f(e)).collect();
        (picked.len(), picked.iter().map(|e| e.lost).sum())
    };
    let long = share(&|e| e.ticks >= 60);
    let rear = share(&|e| e.closing > 5.0);
    let alongside = share(&|e| e.closing <= 5.0);
    let narrow = share(&|e| e.width < 20.0);
    let mid = share(&|e| (20.0..30.0).contains(&e.width));
    let wide = share(&|e| e.width >= 30.0);
    println!(
        "CONTACTS {label} {who} {difficulty} seed {seed} | episodes {} lost {total:.1} \
         (player {} lost {player_lost:.1}) | touching ticks median {med:?} p90 {p90:?} \
         | >=60 ticks {} lost {:.1} | from behind (closing>5) {} lost {:.1} alongside {} lost {:.1} \
         | width <20 {} lost {:.1} 20-30 {} lost {:.1} >=30 {} lost {:.1}",
        ai.len(),
        row.episodes.len() - ai.len(),
        long.0,
        long.1,
        rear.0,
        rear.1,
        alongside.0,
        alongside.1,
        narrow.0,
        narrow.1,
        mid.0,
        mid.1,
        wide.0,
        wide.1,
    );
}

#[test]
#[ignore = "a scratch sweep: set OAG_SWEEP=1, read the rows"]
fn recommit_board() {
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    let seeds: u64 = env_or("OAG_SEEDS", 4);
    let only = std::env::var("OAG_ONLY").ok();
    let difficulties = match std::env::var("OAG_DIFFICULTY").as_deref() {
        Ok("novice") => vec![oag_ai::Difficulty::Novice],
        Ok("elite") => vec![oag_ai::Difficulty::Elite],
        _ => vec![oag_ai::Difficulty::Elite, oag_ai::Difficulty::Novice],
    };
    let lone_too = std::env::var_os("OAG_NO_LONE").is_none();
    for circuit in circuits() {
        if only
            .as_ref()
            .is_some_and(|o| !circuit.label.contains(o.as_str()))
        {
            continue;
        }
        for &difficulty in &difficulties {
            for seed in 1..=seeds {
                if let Some(row) = run(&circuit, difficulty, seed, false) {
                    print(circuit.label, "field", difficulty, seed, &row);
                }
                if lone_too && let Some(row) = run(&circuit, difficulty, seed, true) {
                    print(circuit.label, "lone", difficulty, seed, &row);
                }
            }
        }
    }
}
