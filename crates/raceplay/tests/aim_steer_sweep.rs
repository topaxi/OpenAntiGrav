//! Whether this project's driver lining up a held Rocket, Plasma bolt or Cannon
//! (`RaceSim::set_aim_steering`, `oag_ai`'s `driver/aim.rs`) lands more of them
//! without costing lap time: whole races, every craft flown by our driver, the
//! same circuit and seed with the lean off and on.
//!
//! Per weapon: shots put in the air and craft hits (the `*HitShip` cues, one per
//! impact on a craft). Per race: the field's mean lap, wall-contact ticks,
//! respawns, wrecks and the end-of-run mean shield. A hit slows its victim, so
//! the field's lap time is not the shooter's alone; walls and respawns are.
//! Results: `docs/gameplay/ai.md`, "Lining up a shot".
//!
//! ```sh
//! OAG_SWEEP=1 cargo nextest run -p oag-raceplay --cargo-profile release \
//!   --run-ignored only --no-capture aim_steer_sweep
//! ```
//!
//! `OAG_SWEEP_SEEDS` (default 8) and `OAG_SWEEP_TRACK` (a substring) narrow it;
//! `OAG_SWEEP_NOISE` adds the noise arm, `OAG_SWEEP_HAND` hands weapons out.

use oag_gameplay::PlayerInputs;
use oag_gameplay::cue::Cue;
use oag_tables::weapons::Weapon;

/// How long after a hit a respawn counts as the hit's: three seconds.
const STRUCK_TICKS: u64 = 180;

/// How often `OAG_SWEEP_HAND` refills an empty slot, in ticks: two seconds.
const HAND_EVERY: u64 = 120;

/// `OAG_SWEEP_HAND=rocket|plasma|cannon`: every craft with an empty slot is handed
/// that weapon every [`HAND_EVERY`] ticks, for samples a natural race is too sparse
/// to give (a Plasma comes up about once in two Pulse races).
fn handout() -> Option<Weapon> {
    match std::env::var("OAG_SWEEP_HAND").ok()?.as_str() {
        "rocket" => Some(Weapon::Rocket),
        "plasma" => Some(Weapon::Plasma),
        "cannon" => Some(Weapon::Cannon),
        other => panic!("OAG_SWEEP_HAND={other}: rocket, plasma or cannon"),
    }
}

/// The nudge of the noise arm: `perturb::SCALES`' middle magnitude.
const NOISE_EPS: f32 = 1e-5;

const WEAPONS: [Weapon; 3] = [Weapon::Rocket, Weapon::Plasma, Weapon::Cannon];

/// What one race did, summed over the field.
#[derive(Debug, Clone, Copy, Default)]
struct Tally {
    shots: [u32; 3],
    /// Held ones that left the slot without a shot: absorbed (or lost to a wreck).
    unused: [u32; 3],
    hits: [u32; 3],
    /// Completed laps and their summed ticks.
    laps: u32,
    lap_ticks: u64,
    wall: u32,
    /// Wall-contact ticks and respawns of a craft while it held one of the three and
    /// had not just been hit: what leaning to aim could cost the shooter itself.
    armed_wall: u32,
    armed_respawns: u32,
    /// Respawns, of any craft, within [`STRUCK_TICKS`] of being hit by one of the
    /// three: what landing more shots costs the victims.
    struck_respawns: u32,
    /// At each Plasma release with a craft ahead in a 0.94 cone inside 200 units:
    /// how many, and how many had that craft within 2 units of the nose.
    releases: u32,
    releases_lined: u32,
    respawns: u32,
    wrecked: u32,
    /// Mean shield over the field when the race ended.
    shield_end: f32,
}

impl Tally {
    fn add(&mut self, other: &Self) {
        for k in 0..3 {
            self.shots[k] += other.shots[k];
            self.hits[k] += other.hits[k];
            self.unused[k] += other.unused[k];
        }
        self.laps += other.laps;
        self.lap_ticks += other.lap_ticks;
        self.wall += other.wall;
        self.armed_wall += other.armed_wall;
        self.armed_respawns += other.armed_respawns;
        self.struck_respawns += other.struck_respawns;
        self.releases += other.releases;
        self.releases_lined += other.releases_lined;
        self.respawns += other.respawns;
        self.wrecked += other.wrecked;
        self.shield_end += other.shield_end;
    }

    fn mean_lap(&self) -> f32 {
        self.lap_ticks as f32 / self.laps.max(1) as f32 / 60.0
    }
}

fn hit_weapon(cue: Cue) -> Option<usize> {
    match cue {
        Cue::RocketHitShip => Some(0),
        Cue::PlasmaHitShip => Some(1),
        Cue::CannonHitShip => Some(2),
        _ => None,
    }
}

fn race(image: &std::path::Path, track: Option<&str>, seed: u64, aim: bool, eps: f32) -> Tally {
    let loaded = oag_raceplay::load_sim(&oag_raceplay::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        track: track.map(str::to_string),
        seed: Some(seed),
        ..oag_raceplay::Options::default()
    })
    .unwrap_or_else(|e| panic!("{track:?}: {e}"));
    let mut setup = loaded.setup;
    crate::perturb::apply(&mut setup, eps);
    let mut race =
        oag_raceplay::Race::start(setup, oag_raceplay::ViewSetup::headless(), loaded.modules);
    // Every craft ours, slot 0 included, so every shot is our driver's.
    race.fly_camera_craft_as(oag_title::demo::CameraCraft::Opponent);
    race.core.sim.set_aim_steering(aim);
    let count = race.core.sim.world.ship_count as usize;
    let mut out = Tally::default();
    // Seconds left of each pool slot's flight last tick: a launch is a slot whose
    // clock went up (or that was empty).
    let mut left = vec![f32::NEG_INFINITY; race.core.sim.world.projectiles.slots.len()];
    let mut rounds = [0u16; 8];
    let mut held = [None::<Weapon>; 8];
    let hand = handout();
    let mut was_charging = vec![false; race.core.sim.world.projectiles.slots.len()];
    let mut walls = [0u32; 8];
    let diag = std::env::var_os("OAG_SWEEP_DIAG").is_some();
    let mut shots: Vec<Shot> = Vec::new();
    let mut struck_at = [None::<u64>; 8];
    let mut last_index = [0u32; 8];
    let mut rescues = [0u32; 8];
    let mut lap = [0u32; 8];
    let mut lap_started = [0u64; 8];
    for tick in 1..=20_000u64 {
        if let Some(weapon) = hand
            && tick % HAND_EVERY == 0
        {
            for ship in &mut race.core.sim.world.ships[..count] {
                if ship.pickup.is_empty() {
                    ship.pickup.grant(weapon);
                }
            }
        }
        // Not `tick_sim_only`, which drops the tick's cues.
        race.tick(&PlayerInputs::none());
        for event in race.core.sim.drain_cues() {
            if let Some(k) = hit_weapon(event.cue) {
                out.hits[k] += 1;
                // The cue names the impact point, not the craft: the nearest one.
                if let Some(point) = event.point {
                    let ships = &race.core.sim.world.ships[..count];
                    let victim = (0..count).min_by(|&a, &b| {
                        let d = |s: usize| (ships[s].physics.body.position - point).length();
                        d(a).total_cmp(&d(b))
                    });
                    if let Some(victim) = victim {
                        struck_at[victim] = Some(tick);
                    }
                }
            }
        }
        if diag {
            follow_shots(&race, count, tick, &was_charging, &left, &mut shots, aim);
        }
        // A Plasma bolt whose charge ran out this tick: where its target sat.
        for (slot, bolt) in race.core.sim.world.projectiles.slots.iter().enumerate() {
            let charging = bolt.kind == Some(Weapon::Plasma) && bolt.charge > 0.0;
            if was_charging[slot] && !charging && bolt.kind == Some(Weapon::Plasma) {
                let ships = &race.core.sim.world.ships[..count];
                let me = &ships[usize::from(bolt.owner)].physics.body;
                let nearest = ships
                    .iter()
                    .enumerate()
                    .filter(|&(other, _)| other != usize::from(bolt.owner))
                    .filter_map(|(_, them)| {
                        let to = them.physics.body.position - me.position;
                        let range = to.length();
                        (range > 1.0 && range < 200.0 && to.dot(me.forward()) / range >= 0.94)
                            .then(|| (range, to.dot(me.right()).abs()))
                    })
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                if let Some((_, across)) = nearest {
                    out.releases += 1;
                    out.releases_lined += u32::from(across <= 2.0);
                }
            }
            was_charging[slot] = charging;
        }
        let mut launched = [false; 8];
        for (slot, projectile) in race.core.sim.world.projectiles.slots.iter().enumerate() {
            let Some(kind) = projectile.kind else {
                left[slot] = f32::NEG_INFINITY;
                continue;
            };
            // A Cannon round can leave and land inside one tick: counted off the
            // magazine below instead.
            if projectile.lifetime > left[slot]
                && kind != Weapon::Cannon
                && let Some(k) = WEAPONS.iter().position(|&w| w == kind)
            {
                out.shots[k] += 1;
                if let Some(flag) = launched.get_mut(usize::from(projectile.owner)) {
                    *flag = true;
                }
                if std::env::var_os("OAG_SWEEP_SHOTS").is_some() {
                    println!(
                        "      shot t {tick} pool {slot} owner {} {kind:?} left {:.3} prev {:.3}",
                        projectile.owner, projectile.lifetime, left[slot]
                    );
                }
            }
            left[slot] = projectile.lifetime;
        }
        let mut done = true;
        for slot in 0..count {
            let ship = &race.core.sim.world.ships[slot];
            let wall_now = race.core.sim.wall_contact_ticks_of(slot);
            let rescues_now = race.core.sim.respawns_of(slot);
            let recently_struck = struck_at[slot].is_some_and(|at| tick - at <= STRUCK_TICKS);
            if rescues_now > rescues[slot] && recently_struck {
                out.struck_respawns += rescues_now - rescues[slot];
            }
            if !recently_struck
                && matches!(
                    ship.pickup.weapon,
                    Some(Weapon::Rocket | Weapon::Plasma | Weapon::Cannon)
                )
            {
                out.armed_wall += wall_now - walls[slot];
                out.armed_respawns += rescues_now - rescues[slot];
                if rescues_now > rescues[slot] && std::env::var_os("OAG_SWEEP_WHERE").is_some() {
                    println!(
                        "      armed respawn aim {aim} seed {seed} slot {slot} index {} from {} {:?} {:?}",
                        ship.driver.index,
                        last_index[slot],
                        ship.pickup.weapon,
                        race.core.sim.last_respawn_cause_of(slot)
                    );
                }
            }
            last_index[slot] = ship.driver.index;
            walls[slot] = wall_now;
            rescues[slot] = rescues_now;
            // `Pickup::advance_cannon_reload` arms a fresh magazine and fires its
            // first round in one call (0 to full - 1), and clears the slot with
            // the last (1 to gone). A partly spent magazine is never absorbed.
            let cannon = ship.pickup.weapon == Some(Weapon::Cannon);
            let magazine = if cannon {
                u16::from(ship.pickup.cannon_rounds)
            } else {
                0
            };
            out.shots[2] += match (rounds[slot], magazine) {
                (0, 0) => 0,
                (0, _) => 1,
                (1, 0) => 1,
                (before, now) if now < before => u32::from(before - now),
                _ => 0,
            };
            // A Rocket or Plasma gone with nothing of the owner's launched, or a
            // Cannon gone with its magazine never started.
            let now = ship.pickup.weapon;
            if let Some(before) = held[slot]
                && now != Some(before)
            {
                let unused = match before {
                    Weapon::Cannon => rounds[slot] == 0,
                    _ => !launched[slot],
                };
                if unused && let Some(k) = WEAPONS.iter().position(|&w| w == before) {
                    out.unused[k] += 1;
                }
            }
            held[slot] = now.filter(|w| WEAPONS.contains(w));
            rounds[slot] = magazine;
            let now = ship.standing.lap;
            if now != lap[slot] {
                if lap[slot] > 0 {
                    out.laps += 1;
                    out.lap_ticks += tick - lap_started[slot];
                }
                lap[slot] = now;
                lap_started[slot] = tick;
            }
            done &= ship.standing.finished()
                || ship.physics.craft_state != oag_physics::CraftState::Racing;
        }
        if done {
            break;
        }
    }
    for slot in 0..count {
        out.wall += race.core.sim.wall_contact_ticks_of(slot);
        out.respawns += race.core.sim.respawns_of(slot);
        let ship = &race.core.sim.world.ships[slot];
        if ship.physics.craft_state != oag_physics::CraftState::Racing && !ship.standing.finished()
        {
            out.wrecked += 1;
        }
        out.shield_end += ship.physics.shield / count as f32;
    }
    out
}

/// `OAG_SWEEP_DIAG`: one Rocket or Plasma shot followed from its release (a Rocket's
/// launch, a Plasma bolt's charge running out) to its end, against the craft that sat
/// nearest ahead of the firer in a 0.94 cone inside 250 units at release.
struct Shot {
    pool: usize,
    kind: Weapon,
    owner: usize,
    target: Option<usize>,
    /// At release, in the firer's frame: range, offset across (right +), the target's
    /// velocity across relative to the firer's (right +), closing speed along the nose.
    range: f32,
    across: f32,
    drift: f32,
    closing: f32,
    /// The shot's speed on its first tick of flight, and the nearest it came to the target.
    speed: f32,
    nearest: f32,
    /// The distance to the target on the shot's last tick, and the firer's speed.
    last: f32,
    mine: f32,
    ticks: u32,
}

fn follow_shots(
    race: &oag_raceplay::Race,
    count: usize,
    tick: u64,
    was_charging: &[bool],
    left: &[f32],
    shots: &mut Vec<Shot>,
    aim: bool,
) {
    let ships = &race.core.sim.world.ships[..count];
    let pool = &race.core.sim.world.projectiles.slots;
    shots.retain_mut(|shot| {
        let bolt = &pool[shot.pool];
        let alive = bolt.kind == Some(shot.kind) && usize::from(bolt.owner) == shot.owner;
        if alive {
            if shot.ticks == 0 {
                shot.speed = bolt.velocity.length();
            }
            shot.ticks += 1;
            if let Some(target) = shot.target {
                let d = (ships[target].physics.body.position - bolt.position).length();
                shot.nearest = shot.nearest.min(d);
                shot.last = d;
            }
            return true;
        }
        println!(
            "SHOT aim {aim} t {tick} {:?} target {} range {:.1} across {:.2} drift {:.2} closing {:.1} speed {:.1} nearest {:.2} last {:.2} mine {:.1} ticks {}",
            shot.kind,
            shot.target.is_some(),
            shot.range,
            shot.across,
            shot.drift,
            shot.closing,
            shot.speed,
            shot.nearest,
            shot.last,
            shot.mine,
            shot.ticks
        );
        false
    });
    for (slot, bolt) in pool.iter().enumerate() {
        let released = match bolt.kind {
            Some(Weapon::Plasma) => was_charging[slot] && bolt.charge <= 0.0,
            Some(Weapon::Rocket) => bolt.lifetime > left[slot],
            _ => false,
        };
        if !released {
            continue;
        }
        let owner = usize::from(bolt.owner);
        let me = &ships[owner].physics.body;
        let target = (0..count)
            .filter(|&other| other != owner)
            .filter_map(|other| {
                let to = ships[other].physics.body.position - me.position;
                let range = to.length();
                (range > 1.0 && range < 250.0 && to.dot(me.forward()) / range >= 0.94)
                    .then_some((other, range))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let mut shot = Shot {
            pool: slot,
            kind: bolt.kind.unwrap_or(Weapon::Rocket),
            owner,
            target: target.map(|t| t.0),
            range: 0.0,
            across: 0.0,
            drift: 0.0,
            closing: 0.0,
            speed: 0.0,
            nearest: f32::INFINITY,
            last: f32::INFINITY,
            mine: ships[owner].physics.body.linear_velocity.length(),
            ticks: 0,
        };
        if let Some((other, range)) = target {
            let them = &ships[other].physics.body;
            let to = them.position - me.position;
            let relative = them.linear_velocity - me.linear_velocity;
            shot.range = range;
            shot.across = to.dot(me.right());
            shot.drift = relative.dot(me.right());
            shot.closing = -relative.dot(me.forward());
            shot.nearest = (them.position - bolt.position).length();
        }
        shots.push(shot);
    }
}

fn line(label: &str, t: &Tally, races: u32) -> String {
    let per = |k: usize| {
        format!(
            "{} {}/{} ({:.2}) unused {}",
            ["rocket", "plasma", "cannon"][k],
            t.hits[k],
            t.shots[k],
            t.hits[k] as f32 / t.shots[k].max(1) as f32,
            t.unused[k]
        )
    };
    format!(
        "{label}: {} | {} | {} | lap {:.3}s over {} laps | wall {} respawns {} wrecked {} | armed wall {} respawns {} | struck respawns {} | plasma releases lined up {}/{} | end-of-run shield {:.1}",
        per(0),
        per(1),
        per(2),
        t.mean_lap(),
        t.laps,
        t.wall,
        t.respawns,
        t.wrecked,
        t.armed_wall,
        t.armed_respawns,
        t.struck_respawns,
        t.releases_lined,
        t.releases,
        t.shield_end / races.max(1) as f32
    )
}

fn sweep(image: &str, tracks: &[Option<&str>]) {
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    let Some(path) = oag_testdata::image(image) else {
        println!("{image}: no image");
        return;
    };
    let seeds: u64 = std::env::var("OAG_SWEEP_SEEDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(8);
    let only = std::env::var("OAG_SWEEP_TRACK").ok();
    // `OAG_SWEEP_NOISE`: a third arm, the lean off with the race nudged by
    // `perturb::apply`, so a difference between off and on can be read against the
    // spread two runs of the same law show.
    let noise = std::env::var_os("OAG_SWEEP_NOISE").is_some();
    let (mut all_off, mut all_on, mut all_nudged, mut races) =
        (Tally::default(), Tally::default(), Tally::default(), 0);
    for &track in tracks {
        if only
            .as_deref()
            .is_some_and(|only| !track.unwrap_or("").contains(only))
        {
            continue;
        }
        let (mut off, mut on, mut nudged) = (Tally::default(), Tally::default(), Tally::default());
        for seed in 0..seeds {
            let a = race(&path, track, seed, false, 0.0);
            let b = race(&path, track, seed, true, 0.0);
            println!("  {track:?} seed {seed}");
            println!("    {}", line("off", &a, 1));
            println!("    {}", line("on ", &b, 1));
            off.add(&a);
            on.add(&b);
            if noise {
                let c = race(&path, track, seed, false, NOISE_EPS);
                println!("    {}", line("off+eps", &c, 1));
                nudged.add(&c);
            }
        }
        println!("TRACK {image} {track:?} {seeds} seeds");
        println!("  {}", line("off", &off, seeds as u32));
        println!("  {}", line("on ", &on, seeds as u32));
        if noise {
            println!("  {}", line("off+eps", &nudged, seeds as u32));
        }
        all_off.add(&off);
        all_on.add(&on);
        all_nudged.add(&nudged);
        races += seeds as u32;
    }
    println!("ALL {image} {races} races");
    println!("  {}", line("off", &all_off, races));
    println!("  {}", line("on ", &all_on, races));
    if noise {
        println!("  {}", line("off+eps", &all_nudged, races));
    }
}

#[test]
#[ignore = "a scratch sweep: set OAG_SWEEP=1"]
fn aim_steer_sweep_pulse() {
    let tracks: Vec<String> = ["01", "02", "03", "05", "10", "16"]
        .iter()
        .map(|id| format!(r"Data\Environments\{id}_Track\track.vex"))
        .collect();
    let tracks: Vec<Option<&str>> = tracks.iter().map(|t| Some(t.as_str())).collect();
    sweep("pulse-psp-usa.chd", &tracks);
}

#[test]
#[ignore = "a scratch sweep: set OAG_SWEEP=1"]
fn aim_steer_sweep_hd() {
    sweep(
        "hdfury-ps3-eu-dec.iso",
        &[
            Some("/data/environments/talons_junction/track.vex"),
            Some("/data/environments/05_ubermall/track.vex"),
        ],
    );
}
