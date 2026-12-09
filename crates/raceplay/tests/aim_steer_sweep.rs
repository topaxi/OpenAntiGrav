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
//! `OAG_SWEEP_NOISE` adds the noise arm.

use oag_gameplay::PlayerInputs;
use oag_gameplay::cue::Cue;
use oag_tables::weapons::Weapon;

/// How long after a hit a respawn counts as the hit's: three seconds.
const STRUCK_TICKS: u64 = 180;

/// The nudge of the noise arm: `perturb::SCALES`' middle magnitude.
const NOISE_EPS: f32 = 1e-5;

const WEAPONS: [Weapon; 3] = [Weapon::Rocket, Weapon::Plasma, Weapon::Cannon];

/// What one race did, summed over the field.
#[derive(Debug, Clone, Copy, Default)]
struct Tally {
    shots: [u32; 3],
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
        }
        self.laps += other.laps;
        self.lap_ticks += other.lap_ticks;
        self.wall += other.wall;
        self.armed_wall += other.armed_wall;
        self.armed_respawns += other.armed_respawns;
        self.struck_respawns += other.struck_respawns;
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
    let mut walls = [0u32; 8];
    let mut struck_at = [None::<u64>; 8];
    let mut last_index = [0u32; 8];
    let mut rescues = [0u32; 8];
    let mut lap = [0u32; 8];
    let mut lap_started = [0u64; 8];
    for tick in 1..=20_000u64 {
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

fn line(label: &str, t: &Tally, races: u32) -> String {
    let per = |k: usize| {
        format!(
            "{} {}/{} ({:.2})",
            ["rocket", "plasma", "cannon"][k],
            t.hits[k],
            t.shots[k],
            t.hits[k] as f32 / t.shots[k].max(1) as f32
        )
    };
    format!(
        "{label}: {} | {} | {} | lap {:.3}s over {} laps | wall {} respawns {} wrecked {} | armed wall {} respawns {} | struck respawns {} | end-of-run shield {:.1}",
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
