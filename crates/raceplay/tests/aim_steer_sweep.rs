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
//! `OAG_SWEEP_FIRST_SEED` (default 0) moves the seeds, for a confirmation on races a
//! grid never saw;
//! `OAG_SWEEP_NOISE` adds the noise arm, `OAG_SWEEP_HAND` hands weapons out.
//! `OAG_SWEEP_ARMS` replaces the arms: `;`-separated `label:spec`, the spec `off`,
//! `on` or comma-separated per-weapon values (`rocket.patience=1,cannon.pull=0`) the
//! lean runs with, each optionally followed by `+eps` for the nudged race. Results:
//! `docs/gameplay/ai.md`, "Per weapon". A value `aim=<level>` (`aim=skilled`) first sets
//! every weapon's aim to that difficulty's share of the measured one, and
//! `OAG_SWEEP_DIFFICULTY` (default the race default) is the field's level: the ladder in
//! `docs/gameplay/ai.md`, "Aim by difficulty", runs every arm at `ace` with only the aim
//! swapped. The "Per weapon" figures were taken when every level aimed as measured; an Elite
//! field with `aim=ace` repeats them.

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
    /// Held, unused, when the race ended.
    held_end: [u32; 3],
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
            self.held_end[k] += other.held_end[k];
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

/// One arm of the sweep: the lean off or on, with per-weapon values changed, nudged or not.
#[derive(Debug, Clone)]
struct Arm {
    label: String,
    aim: bool,
    /// The difficulty whose share of the measured aim every weapon starts from.
    level: Option<oag_ai::Difficulty>,
    values: Vec<(String, String, f32)>,
    eps: f32,
}

impl Arm {
    fn parse(text: &str) -> Self {
        let (label, spec) = text.split_once(':').unwrap_or((text, text));
        let (spec, eps) = match spec.strip_suffix("+eps") {
            Some(spec) => (spec, NOISE_EPS),
            None => (spec, 0.0),
        };
        let mut arm = Self {
            label: label.to_string(),
            aim: spec != "off",
            level: None,
            values: Vec::new(),
            eps,
        };
        if spec != "off" && spec != "on" {
            for value in spec.split(',') {
                let (key, number) = value.split_once('=').expect("weapon.field=value");
                if key == "aim" {
                    arm.level = Some(number.parse().expect("a difficulty"));
                    continue;
                }
                let (weapon, field) = key.split_once('.').expect("weapon.field");
                let number = number.parse().expect("a number");
                arm.values
                    .push((weapon.to_string(), field.to_string(), number));
            }
        }
        arm
    }

    fn tune(&self, mut tuning: oag_ai::Tuning) -> oag_ai::Tuning {
        if let Some(level) = self.level {
            tuning.aim = level.aim(&oag_ai::Tuning::default().aim);
        }
        for (weapon, field, value) in &self.values {
            let aim = match weapon.as_str() {
                "rocket" => &mut tuning.aim.rocket,
                "plasma" => &mut tuning.aim.plasma,
                "cannon" => &mut tuning.aim.cannon,
                other => panic!("{other}: rocket, plasma or cannon"),
            };
            match field.as_str() {
                "pull" => aim.pull = *value,
                "min_range" => aim.min_range = *value,
                "max_range" => aim.max_range = Some(*value),
                "lead" => aim.lead = *value,
                "max_flight" => aim.max_flight = *value,
                "lead_miss" => aim.lead_miss = *value,
                "patience" => aim.patience = *value,
                "lean_after" => aim.lean_after = *value,
                "let_go" => aim.let_go = *value,
                other => panic!("{other}: not a WeaponAim field"),
            }
        }
        tuning
    }
}

/// The arms: `OAG_SWEEP_ARMS`, or off and on, and off nudged with `OAG_SWEEP_NOISE`.
fn arms() -> Vec<Arm> {
    if let Ok(text) = std::env::var("OAG_SWEEP_ARMS") {
        return text.split(';').map(Arm::parse).collect();
    }
    let mut arms = vec![Arm::parse("off"), Arm::parse("on :on")];
    if std::env::var_os("OAG_SWEEP_NOISE").is_some() {
        arms.push(Arm::parse("off+eps:off+eps"));
    }
    arms
}

fn race(image: &std::path::Path, track: Option<&str>, seed: u64, arm: &Arm) -> Tally {
    let (aim, eps) = (arm.aim, arm.eps);
    let loaded = oag_raceplay::load_sim(&oag_raceplay::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        track: track.map(str::to_string),
        seed: Some(seed),
        difficulty: std::env::var("OAG_SWEEP_DIFFICULTY")
            .map(|name| name.parse().expect("a difficulty"))
            .unwrap_or_default(),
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
    let tuned = arm.tune(race.core.sim.ai_tuning());
    race.core.sim.set_ai_tuning(tuned);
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
    let mut followed = Followed {
        shots: Vec::new(),
        presses: vec![None; race.core.sim.world.projectiles.slots.len()],
    };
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
            press_plasma(&race, count, tick, &was_charging, &mut followed.presses);
            follow_shots(&race, count, tick, &was_charging, &left, &mut followed, aim);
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
        if let Some(k) = held[slot].and_then(|w| WEAPONS.iter().position(|&x| x == w)) {
            out.held_end[k] += 1;
        }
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
    /// A Plasma bolt's press ([`Press`]) and, following the craft it saw then, the
    /// least distance from the bolt to it and that craft's offset across the firer's
    /// release frame at that tick, with the seconds since the press.
    press: Option<Press>,
    right: oag_core::math::Vec3,
    press_nearest: f32,
    press_across: f32,
    press_elapsed: f32,
}

/// What `OAG_SWEEP_DIAG` follows: shots in flight, and the Plasma presses per pool slot
/// still waiting for their bolt to leave.
struct Followed {
    shots: Vec<Shot>,
    presses: Vec<Option<Press>>,
}

/// `OAG_SWEEP_DIAG`: at a Plasma press (a bolt starting to charge), the craft nearest
/// ahead of the firer in the cone, its offset across the firer's nose and its drift
/// across relative to the firer.
#[derive(Debug, Clone, Copy)]
struct Press {
    target: usize,
    offset: f32,
    drift: f32,
    tick: u64,
}

/// The nearest craft ahead of `owner` in a 0.94 cone inside 250 units, and its range.
fn nearest_ahead(ships: &[oag_gameplay::Ship], owner: usize) -> Option<(usize, f32)> {
    let me = &ships[owner].physics.body;
    (0..ships.len())
        .filter(|&other| other != owner)
        .filter_map(|other| {
            let to = ships[other].physics.body.position - me.position;
            let range = to.length();
            (range > 1.0 && range < 250.0 && to.dot(me.forward()) / range >= 0.94)
                .then_some((other, range))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

/// Records a [`Press`] for every Plasma bolt that started charging this tick.
fn press_plasma(
    race: &oag_raceplay::Race,
    count: usize,
    tick: u64,
    was_charging: &[bool],
    presses: &mut [Option<Press>],
) {
    let ships = &race.core.sim.world.ships[..count];
    for (slot, bolt) in race.core.sim.world.projectiles.slots.iter().enumerate() {
        let charging = bolt.kind == Some(Weapon::Plasma) && bolt.charge > 0.0;
        if !charging || was_charging[slot] {
            continue;
        }
        let owner = usize::from(bolt.owner);
        presses[slot] = nearest_ahead(ships, owner).map(|(target, _)| {
            let me = &ships[owner].physics.body;
            let them = &ships[target].physics.body;
            Press {
                target,
                offset: (them.position - me.position).dot(me.right()),
                drift: (them.linear_velocity - me.linear_velocity).dot(me.right()),
                tick,
            }
        });
    }
}

fn follow_shots(
    race: &oag_raceplay::Race,
    count: usize,
    tick: u64,
    was_charging: &[bool],
    left: &[f32],
    followed: &mut Followed,
    aim: bool,
) {
    let Followed { shots, presses } = followed;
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
            if let Some(press) = shot.press {
                let them = &ships[press.target].physics.body;
                let d = (them.position - bolt.position).length();
                if d < shot.press_nearest {
                    shot.press_nearest = d;
                    shot.press_across =
                        (them.position - ships[shot.owner].physics.body.position).dot(shot.right);
                    shot.press_elapsed = (tick - press.tick) as f32 / 60.0;
                }
            }
            return true;
        }
        if let Some(press) = shot.press {
            println!(
                "PRESS aim {aim} t {tick} offset {:.3} drift {:.3} elapsed {:.3} actual {:.3} nearest {:.2}",
                press.offset, press.drift, shot.press_elapsed, shot.press_across, shot.press_nearest
            );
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
        let target = nearest_ahead(ships, owner);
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
            press: presses[slot]
                .take()
                .filter(|_| bolt.kind == Some(Weapon::Plasma)),
            right: me.right(),
            press_nearest: f32::INFINITY,
            press_across: 0.0,
            press_elapsed: 0.0,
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
            "{} {}/{} ({:.2}) unused {} held {}",
            ["rocket", "plasma", "cannon"][k],
            t.hits[k],
            t.shots[k],
            t.hits[k] as f32 / t.shots[k].max(1) as f32,
            t.unused[k],
            t.held_end[k]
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
    let first: u64 = std::env::var("OAG_SWEEP_FIRST_SEED")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    // `OAG_SWEEP_NOISE`: a third arm, the lean off with the race nudged by
    // `perturb::apply`, so a difference between off and on can be read against the
    // spread two runs of the same law show.
    let arms = arms();
    let mut all = vec![Tally::default(); arms.len()];
    let mut races = 0;
    for &track in tracks {
        if only
            .as_deref()
            .is_some_and(|only| !track.unwrap_or("").contains(only))
        {
            continue;
        }
        let mut sums = vec![Tally::default(); arms.len()];
        for seed in first..first + seeds {
            println!("  {track:?} seed {seed}");
            for (arm, sum) in arms.iter().zip(&mut sums) {
                let tally = race(&path, track, seed, arm);
                println!("    {}", line(&arm.label, &tally, 1));
                sum.add(&tally);
            }
        }
        println!("TRACK {image} {track:?} {seeds} seeds");
        for ((arm, sum), total) in arms.iter().zip(&sums).zip(&mut all) {
            println!("  {}", line(&arm.label, sum, seeds as u32));
            total.add(sum);
        }
        races += seeds as u32;
    }
    println!("ALL {image} {races} races");
    for (arm, total) in arms.iter().zip(&all) {
        println!("  {}", line(&arm.label, total, races));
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
