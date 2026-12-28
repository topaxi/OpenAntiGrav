//! What an Omega opponent does with a Cannon, from a real race: when its first round leaves
//! after it is handed one, and how many rounds a race of them fires.
//!
//! **`#[ignore]`d and never run in CI.** It needs the decrypted PS4 packages.
//!
//! Omega's weapon AI holds the use button itself for seven tenths of a second after a passed
//! fire, and a Cannon fires off the held button
//! (`docs/ghidra/functions/ps4-omega-eu/opponent-cannon.md`): a Cannon is fired only by the
//! decision, which needs the weapon held for `0.8` s first. Pulse's held byte is a heap
//! word that reads non-zero for about two opponents in three, whose Cannon empties the
//! tick it is taken, and zero for the rest, whose never fires.
//!
//! A round may leave before that gate only on a clock the previous weapon left running: the
//! three-second window an earlier roll opened (`+0x88`, counted down every pass and cleared only by
//! its own fire, `0x0134b56e` and `0x0134bd42`, never by an empty hand) lets a target in the path
//! and the table's top rate fire the next weapon held, whatever its hold time
//! (`0x0134b4fb`..`0x0134b579`). A round before the gate with no such window at the grant is a fire
//! without a passed roll.
//!
//! A score Eliminator is left out: its opponents spend a Cannon on this project's own terms
//! (`oag_raceplay`'s `score_pace`), and the decision is not asked.
//!
//! The count under `OAG_SWEEP=1` prints rounds per race:
//!
//! ```sh
//! OAG_SWEEP=1 OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --run-ignored all \
//!     --no-capture omega_opponent_cannon_ground_truth::rounds_a_race_of_opponents_fire
//! ```

use oag_gameplay::PlayerInputs;
use oag_tables::weapons::Weapon;

/// The decision's hold gate, ticks (`oag_ai::weapon_ai::HOLD_TICKS`).
const HOLD_TICKS: u32 = oag_ai::weapon_ai::HOLD_TICKS;

const ALTIMA: &str = r"Data\Environments2048\altima\track.vex";

/// What the opponents of one race did with the Cannons they were handed.
#[derive(Debug, Default)]
struct Cannons {
    /// Cannons handed out.
    granted: u32,
    /// Rounds that left an opponent's barrel.
    rounds: u32,
    /// Per opponent, rounds fired.
    per_slot: [u32; 8],
    /// Ticks from a grant to the first round of that Cannon, for each Cannon that fired.
    first_round_after: Vec<u32>,
    /// The first rounds that left before the decision's hold gate, with what the slot's weapon
    /// AI was carrying at the grant.
    early: Vec<Early>,
}

/// What a slot's weapon AI carried over from the weapon before at the tick it was handed a Cannon.
#[derive(Debug, Clone, Copy)]
struct Grant {
    at: u32,
    /// Ticks left on the window an earlier roll opened (`WeaponAi::wait_ticks`).
    window: u32,
}

/// A first round that left before the hold gate, and what could have let it.
#[derive(Debug)]
struct Early {
    slot: usize,
    after: u32,
    grant: Grant,
}

impl Early {
    /// The window an earlier roll opened was still open when the round left.
    fn is_carried(&self) -> bool {
        self.grant.window > 0 && self.after <= self.grant.window
    }

    fn describe(&self) -> String {
        format!(
            "slot {} round {} ticks after the grant, window {} ticks",
            self.slot, self.after, self.grant.window
        )
    }
}

fn load(mode: oag_race::Mode, track: Option<&str>, seed: u64) -> Option<oag_raceplay::Race> {
    let source = oag_testdata::exact("data/extracted/ps4")?;
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: source.display().to_string(),
        class: "VENOM".to_string(),
        track: track.map(str::to_string),
        mode,
        seed: Some(seed),
        no_effects: true,
        ..oag_raceplay::Options::default()
    })
    .expect("loading an Omega race");
    let mut race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
    assert!(
        race.core.sim.use_original_ai(None, 1),
        "the original driver flies"
    );
    Some(race)
}

/// How long a slot stays empty before the next Cannon, ticks. A pickup comes from a pad, so a hand
/// is empty between two; one refilled in the same tick reads to the driver as one weapon held all
/// along, past its hold gate already.
const EMPTY_TICKS: u32 = 60;

/// Hands every racing opponent a Cannon once its slot has been empty for [`EMPTY_TICKS`], parks the
/// person, and counts `ticks` of it.
fn cannons_over(race: &mut oag_raceplay::Race, ticks: u32) -> Cannons {
    let parked = PlayerInputs::single(oag_gameplay::InputSnapshot::new());
    let count = race.core.sim.world.ship_count as usize;
    let mut out = Cannons::default();
    let mut magazine = vec![0u8; count];
    let mut granted_at: Vec<Option<Grant>> = vec![None; count];
    let mut empty_for = vec![EMPTY_TICKS; count];
    for tick in 0..ticks {
        for slot in 1..count {
            let ship = &mut race.core.sim.world.ships[slot];
            if ship.pickup.weapon.is_some() {
                empty_for[slot] = 0;
                continue;
            }
            empty_for[slot] += 1;
            if empty_for[slot] > EMPTY_TICKS
                && ship.physics.craft_state == oag_physics::CraftState::Racing
            {
                ship.pickup.weapon = Some(Weapon::Cannon);
                granted_at[slot] = Some(Grant {
                    at: tick,
                    window: ship.weapon_ai.wait_ticks,
                });
                out.granted += 1;
            }
        }
        race.tick(&parked);
        for slot in 1..count {
            let ship = &race.core.sim.world.ships[slot];
            let now = if ship.pickup.weapon == Some(Weapon::Cannon) {
                ship.pickup.cannon_rounds
            } else {
                0
            };
            // A fresh magazine arms and fires its first round in one call (0 to full - 1), and
            // the last round clears the slot (1 to gone).
            let fired = match (magazine[slot], now) {
                (0, 0) => 0,
                (0, _) | (1, 0) => 1,
                (before, now) if now < before => u32::from(before - now),
                _ => 0,
            };
            if fired > 0 {
                out.rounds += fired;
                out.per_slot[slot] += fired;
                if let Some(grant) = granted_at[slot].take() {
                    let after = tick - grant.at;
                    out.first_round_after.push(after);
                    if after < HOLD_TICKS {
                        out.early.push(Early { slot, after, grant });
                    }
                }
            }
            magazine[slot] = now;
        }
    }
    out
}

/// An opponent's Cannon leaves only once the decision has held it for the gate, and every
/// opponent fires in two game-minutes. Fails if the held byte is the heap's share again: two
/// opponents in three would empty theirs the tick it is taken, and the rest never fire.
#[test]
#[ignore = "needs the extracted package under data/extracted/ps4/"]
fn an_omega_opponents_cannon_waits_for_the_decision_and_every_opponent_fires() {
    let Some(mut race) = load(oag_race::Mode::SingleRace, Some(ALTIMA), 1) else {
        return;
    };
    let cannons = cannons_over(&mut race, 60 * 120);
    println!("{cannons:?}");
    let opponents = race.core.sim.world.ship_count as usize - 1;
    println!(
        "rounds before the hold gate: {:?}",
        cannons
            .early
            .iter()
            .map(Early::describe)
            .collect::<Vec<_>>()
    );
    let uncarried: Vec<_> = cannons
        .early
        .iter()
        .filter(|early| !early.is_carried())
        .map(Early::describe)
        .collect();
    assert!(
        uncarried.is_empty(),
        "a round left before the {HOLD_TICKS}-tick hold with no window carried from the \
         weapon before: {uncarried:?}"
    );
    for slot in 1..=opponents {
        assert!(
            cannons.per_slot[slot] > 0,
            "opponent {slot} never fired a Cannon: {cannons:?}"
        );
    }
}

/// Rounds a race of opponents fire, for several seeds, on a 2048 circuit and on an HD one: the number the player feels. Prints, asserts nothing.
#[test]
#[ignore = "a sweep: needs OAG_SWEEP=1 and the extracted package under data/extracted/ps4/"]
fn rounds_a_race_of_opponents_fire() {
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    for (name, mode, track) in [
        ("Altima", oag_race::Mode::SingleRace, Some(ALTIMA)),
        ("an HD circuit", oag_race::Mode::SingleRace, None),
    ] {
        let mut total = 0;
        for seed in 1..=6 {
            let Some(mut race) = load(mode, track, seed) else {
                return;
            };
            let cannons = cannons_over(&mut race, 60 * 120);
            total += cannons.rounds;
            println!(
                "{name} seed {seed}: {} rounds from {} Cannons, first round after {:?} ticks",
                cannons.rounds, cannons.granted, cannons.first_round_after
            );
        }
        println!("{name}: {total} rounds over six seeds of two game-minutes");
    }
}
