//! What Wipeout HD's and 2048's own craft-against-craft laws do to a race of eight, against
//! Pulse's: how often the craft touch, how far a hit throws and turns them, what it costs their
//! shields, and whether the field still finishes
//! (`docs/ghidra/functions/ps3-hdfury-eu/craft-pair-contact.md` and
//! `docs/ghidra/functions/vita-2048-eu-v104/craft-pair-contact.md`, "A race of eight").
//!
//! The player's slot is parked and the other seven fly the original driver, as in
//! `omega_pair_law_sweep`. A start is a seed and a nudge ([`crate::perturb`]); both laws fly the
//! same twelve starts and are compared start by start, because one start's outcome is noise.
//!
//! ```sh
//! OAG_SWEEP=1 OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --run-ignored all \
//!     --no-capture -E 'test(/^pair_law_sweep::/)'
//! ```

use oag_gameplay::PlayerInputs;
use oag_gameplay::input::{Button, Input, InputSnapshot};
use oag_title::pre_race::Sourced;

/// One nudge a start: the airborne gravity's share.
const NUDGES: [f32; 12] = [
    0.0, 1e-3, -1e-3, 1e-4, -1e-4, 1e-5, -1e-5, 1e-6, -1e-6, 5e-4, -5e-4, 5e-5,
];

const HD: &str = "data/images/hdfury-ps3-eu-dec.iso";
const VITA: &str = "data/extracted/vita/PCSF00007";

const HD_CIRCUITS: [&str; 12] = [
    "talons_junction",
    "01_vineta_k",
    "02_track",
    "03_track",
    "04_chenghou_project",
    "05_ubermall",
    "10_sebenco_climb",
    "12_sol_2",
    "15_anulpha_pass",
    "amphiseum",
    "tech_de_ra",
    "modesto_heights",
];

const VITA_CIRCUITS: [&str; 4] = ["altima", "tower", "park", "mall"];

fn sweeping() -> bool {
    std::env::var_os("OAG_SWEEP").is_some()
}

fn track(source: &str, circuit: &str) -> String {
    if source == HD {
        format!("/data/environments/{circuit}/track.vex")
    } else {
        format!(r"Data\art\published\environments\{circuit}\track.vex")
    }
}

/// A race loaded and started, flying the title's own pair law or Pulse's.
fn start(
    source: &str,
    circuit: &str,
    class: &str,
    mode: oag_race::Mode,
    (seed, nudge): (u64, f32),
    own_law: bool,
) -> Option<oag_raceplay::Race> {
    let loaded = oag_raceplay::load_sim(&oag_raceplay::Options {
        source: oag_testdata::exact(source)?.display().to_string(),
        class: class.into(),
        mode,
        track: Some(track(source, circuit)),
        seed: Some(seed),
        ribbon: true,
        ..oag_raceplay::Options::default()
    })
    .expect("loading the race");
    let mut setup = loaded.setup;
    crate::perturb::apply(&mut setup, nudge);
    let mut laws = *setup.craft_laws.expect("the title's craft laws");
    assert!(laws.update.pair_spins.value, "the title flies its own law");
    if !own_law {
        laws.update.pair_restitution_from_file = Sourced::measured(false);
        laws.update.pair_spins = Sourced::measured(false);
        laws.update.pair_immovability = Sourced::measured(false);
        laws.update.pair_from_both_sides = Sourced::measured(false);
        setup.craft_laws = Some(Box::leak(Box::new(laws)));
    }
    Some(oag_raceplay::Race::start(
        setup,
        oag_raceplay::ViewSetup::headless(),
        loaded.modules,
    ))
}

/// What is counted of a race, one number each.
const COUNTED: [&str; 11] = [
    "touches",
    "contact ticks",
    "throw median u/s",
    "throw p90 u/s",
    "turn p90 rad/s",
    "pair shield, field",
    "pair shield, worst craft",
    "finished of 7",
    "wrecked of 7",
    "respawns",
    "last one home s",
];

fn quantile(v: &mut [f32], q: f32) -> f32 {
    v.sort_by(f32::total_cmp);
    v.get(((v.len() as f32 - 1.0) * q) as usize)
        .copied()
        .unwrap_or(0.0)
}

fn fly(mut race: oag_raceplay::Race) -> [f32; 11] {
    assert!(race.core.sim.use_original_ai(None, 1));
    let seconds = |race: &oag_raceplay::Race| {
        race.core
            .sim
            .world
            .tick
            .saturating_sub(oag_race::COUNTDOWN_TICKS) as f32
            / 60.0
    };
    let (mut touches, mut ticks_in_contact) = (0_u32, 0_u32);
    let (mut throw, mut turn) = (Vec::new(), Vec::new());
    let mut touching = [false; 8];
    // A wreck never comes home: the race is over once every craft is home or wrecked.
    let wreck = |race: &oag_raceplay::Race, s: usize| {
        let ship = &race.core.sim.world.ships[s];
        !ship.standing.finished() && ship.physics.shield <= 0.0
    };
    let mut last_home = 0.0;
    while seconds(&race) <= 600.0
        && !(1..8).all(|s| race.core.sim.world.ships[s].standing.finished() || wreck(&race, s))
    {
        let before: Vec<_> = (0..8)
            .map(|s| {
                let body = &race.core.sim.world.ships[s].physics.body;
                let ticks = race.core.sim.pair_contact_ticks_of(s);
                (body.linear_velocity, body.angular_velocity, ticks)
            })
            .collect();
        let home = |race: &oag_raceplay::Race| {
            (1..8)
                .filter(|&s| race.core.sim.world.ships[s].standing.finished())
                .count()
        };
        let home_before = home(&race);
        race.tick_sim_only(&PlayerInputs::none());
        if home(&race) > home_before {
            last_home = seconds(&race);
        }
        for s in 1..8 {
            let now = race.core.sim.pair_contact_ticks_of(s) > before[s].2;
            ticks_in_contact += u32::from(now);
            if now && !touching[s] {
                touches += 1;
                let body = &race.core.sim.world.ships[s].physics.body;
                throw.push((body.linear_velocity - before[s].0).length());
                turn.push((body.angular_velocity - before[s].1).length());
            }
            touching[s] = now;
        }
    }
    let (mut finished, mut wrecked, mut respawns) = (0, 0, 0);
    let (mut shield, mut worst) = (0.0_f32, 0.0_f32);
    for s in 1..8 {
        let ship = &race.core.sim.world.ships[s];
        finished += u32::from(ship.standing.finished());
        wrecked += u32::from(wreck(&race, s));
        respawns += race.core.sim.respawns_of(s);
        let lost = race.core.sim.pair_shield_lost_of(s);
        shield += lost;
        worst = worst.max(lost);
    }
    [
        touches as f32,
        ticks_in_contact as f32,
        quantile(&mut throw, 0.5),
        quantile(&mut throw, 0.9),
        quantile(&mut turn, 0.9),
        shield,
        worst,
        finished as f32,
        wrecked as f32,
        respawns as f32,
        last_home,
    ]
}

fn mean_and_spread(v: &[f32]) -> (f32, f32) {
    let n = v.len() as f32;
    let mean = v.iter().sum::<f32>() / n;
    let var = v.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / (n - 1.0);
    (mean, var.sqrt())
}

fn sweep(source: &str, circuit: &str, class: &str) {
    if !sweeping() {
        return;
    }
    let starts: Vec<(u64, f32)> = (1..).zip(NUDGES).collect();
    let mut arms = [Vec::new(), Vec::new()];
    for &at in &starts {
        for (own, arm) in arms.iter_mut().enumerate() {
            let mode = oag_race::Mode::SingleRace;
            let Some(race) = start(source, circuit, class, mode, at, own == 1) else {
                return;
            };
            let got = fly(race);
            println!("RAW {source} {circuit} {class} {at:?} own={own} {got:?}");
            arm.push(got);
        }
    }
    for (i, name) in COUNTED.iter().enumerate() {
        let column = |arm: &[[f32; 11]]| arm.iter().map(|r| r[i]).collect::<Vec<_>>();
        let (pulse, own) = (column(&arms[0]), column(&arms[1]));
        let paired: Vec<f32> = own.iter().zip(&pulse).map(|(o, p)| o - p).collect();
        let ((pm, ps), (om, os)) = (mean_and_spread(&pulse), mean_and_spread(&own));
        let (dm, ds) = mean_and_spread(&paired);
        println!(
            "ROW {circuit} {class} | {name} | Pulse's {pm:.2} +- {ps:.2} | own {om:.2} +- {os:.2} \
             | paired {dm:+.2} +- {:.2}",
            ds / (paired.len() as f32).sqrt()
        );
    }
}

macro_rules! sweeps {
    ($($name:ident: $source:expr, $circuit:literal, $class:literal;)*) => {$(
        #[test]
        #[ignore = "a sweep: set OAG_SWEEP"]
        fn $name() {
            sweep($source, $circuit, $class);
        }
    )*};
}

sweeps! {
    hd_talons_venom: HD, "talons_junction", "VENOM";
    hd_vineta_phantom: HD, "01_vineta_k", "PHANTOM";
    hd_ubermall_venom: HD, "05_ubermall", "VENOM";
    hd_sol_phantom: HD, "12_sol_2", "PHANTOM";
    vita_altima_venom: VITA, "altima", "VENOM";
    vita_tower_phantom: VITA, "tower", "PHANTOM";
    vita_park_venom: VITA, "park", "VENOM";
    vita_mall_phantom: VITA, "mall", "PHANTOM";
}

/// A craft alone never meets the law: the two arms' states stay the same bit for bit on HD's
/// twelve circuits and four of 2048's, thirty seconds flown on full thrust.
#[test]
#[ignore = "a sweep: set OAG_SWEEP"]
fn a_lone_craft_flies_the_same_under_either_law() {
    if !sweeping() {
        return;
    }
    let mut buttons = Input::default();
    buttons.begin_frame(Button::Cross.bit());
    let throttle = PlayerInputs::single(InputSnapshot {
        buttons,
        ..InputSnapshot::default()
    });
    let circuits = HD_CIRCUITS.map(|circuit| (HD, circuit)).into_iter();
    for (source, circuit) in circuits.chain(VITA_CIRCUITS.map(|circuit| (VITA, circuit))) {
        let hashes: Vec<Vec<u64>> = [false, true]
            .into_iter()
            .filter_map(|own| {
                let mode = oag_race::Mode::TimeTrial;
                let mut race = start(source, circuit, "VENOM", mode, (1, 0.0), own)?;
                Some(
                    (0..1800 + oag_race::COUNTDOWN_TICKS)
                        .map(|_| {
                            race.tick_sim_only(&throttle);
                            race.core.sim.state_hash()
                        })
                        .collect(),
                )
            })
            .collect();
        if hashes.is_empty() {
            return;
        }
        assert_eq!(hashes[0], hashes[1], "{circuit}");
        println!("LONE {circuit}: {} ticks the same", hashes[0].len());
    }
}
