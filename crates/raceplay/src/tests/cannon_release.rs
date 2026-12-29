//! What a squeeze of the Cannon's button gets under each title's release rule
//! (`docs/ghidra/functions/ps4-omega-eu/opponent-cannon.md`, "A squeeze's ceiling").

use super::reconcile_predict::{Scenario, fixture, held_to_the_track};
use super::*;
use oag_gameplay::input::{Button, Input};
use oag_gameplay::{InputSnapshot, PlayerInputs};
use oag_tables::weapons::Weapon;

/// The disc's Cannon rate on HD, 2048 and Omega (20 rounds a second), with a magazine no
/// window here empties.
fn table(rounds: u32) -> oag_tables::weapons::WeaponStats {
    oag_tables::weapons::parse(&format!(
        r#"<WeaponStats>
             <Weapon type="Global"><Stats slowdown_limit="0"/></Weapon>
             <Weapon type="Cannon"><Stats absorb="1" rounds="{rounds}" rate="20"
               damage_per_bullet="1" slowdown_time="0"/></Weapon>
           </WeaponStats>"#
    ))
    .expect("the fixture table must parse")
}

/// A race of one person holding a Cannon of `rounds`, on a title that zeroes the clock on a
/// release where `zeroes`.
fn armed(rounds: u32, zeroes: bool) -> Race {
    let mut race = race_with_a_grid();
    race.core.sim.weapons = Some(Arc::new(table(rounds)));
    race.core.sim.cannon_release_zeroes_clock = zeroes;
    race.core.sim.world.ships[0].pickup.weapon = Some(Weapon::Cannon);
    race
}

/// Runs the person's button down where `down(tick)` over `ticks`, returning the rounds fired.
fn fired(race: &mut Race, ticks: usize, down: impl Fn(usize) -> bool) -> usize {
    let mut input = Input::new();
    let mut rounds = 0;
    for tick in 0..ticks {
        input.begin_frame(if down(tick) { Button::Square.bit() } else { 0 });
        let before = left(race);
        race.advance_cannons(&PlayerInputs::single(InputSnapshot {
            buttons: input,
            ..InputSnapshot::new()
        }));
        rounds += before - left(race);
    }
    rounds
}

/// Rounds left to the person's Cannon: a full magazine before its first squeeze arms it, none
/// once it is gone.
fn left(race: &Race) -> usize {
    let pickup = &race.core.sim.world.ships[0].pickup;
    let full = race.core.sim.weapons.as_deref().and_then(|w| w.cannon());
    match (pickup.weapon, pickup.cannon_rounds) {
        (None, _) => 0,
        (Some(_), 0) => full.map_or(0, |cannon| cannon.rounds as usize),
        (Some(_), rounds) => usize::from(rounds),
    }
}

/// Five seconds of the button: held, then pressed ten times a second, fifteen, and once every
/// two ticks, each press one tick long and then half the period long. A release that zeroes
/// the clock makes every press fire at once, so only a press every two ticks beats holding.
#[test]
fn what_tapping_gets_against_holding_per_title() {
    let titles = [
        ("Pulse", &oag_pulse::TITLE),
        ("HD", &oag_hd::TITLE),
        ("2048", &oag_2048::TITLE),
        ("Omega", &oag_omega::TITLE),
    ];
    for (name, title) in titles {
        let zeroes = title.weapons.cannon_release_zeroes_clock.value;
        let rounds = |period: usize, held: usize| {
            fired(&mut armed(255, zeroes), 300, |tick| tick % period < held)
        };
        let got = [
            rounds(1, 1),
            rounds(6, 1),
            rounds(6, 3),
            rounds(4, 1),
            rounds(4, 2),
            rounds(2, 1),
        ];
        println!("{name}: held, 10/s (1 tick, half), 15/s (1, half), every 2 ticks: {got:?}");
        let want = if zeroes { ZEROING } else { PAUSING };
        assert_eq!(got, want, "{name}");
    }
}

/// Rounds in five seconds where a release zeroes the clock.
const ZEROING: [usize; 6] = [101, 50, 100, 75, 75, 150];
/// Rounds in five seconds where it pauses it.
const PAUSING: [usize; 6] = [101, 17, 51, 26, 51, 51];

/// A press of one tick fires one round, and the round that empties the magazine leaves once:
/// nothing follows it from the same hold or the next press.
#[test]
fn a_one_tick_press_and_the_last_round_each_fire_once() {
    for zeroes in [true, false] {
        let mut race = armed(255, zeroes);
        assert_eq!(fired(&mut race, 1, |_| true), 1, "zeroes: {zeroes}");
        assert_eq!(fired(&mut race, 30, |_| false), 0, "zeroes: {zeroes}");

        let mut last = armed(1, zeroes);
        assert_eq!(fired(&mut last, 1, |_| true), 1, "zeroes: {zeroes}");
        assert_eq!(last.core.sim.world.ships[0].pickup.weapon, None);
        assert_eq!(fired(&mut last, 30, |tick| tick % 2 == 0), 0);
    }
}

/// The client guesses the remote craft still holds its button; it let go and squeezed again
/// inside the window. The correction lands on the server's magazine and reload clock.
#[test]
fn a_correction_in_the_middle_of_a_burst_lands_on_the_servers_magazine() {
    const START: usize = 300;
    const WINDOW: usize = 6;
    let streams = (0..8)
        .map(|slot| {
            let mut input = Input::new();
            (0..START + WINDOW)
                .map(|tick| {
                    let released = tick == START + 2;
                    let squeeze = slot == 1 && tick + 10 >= START && !released;
                    let buttons =
                        Button::Cross.bit() | if squeeze { Button::Square.bit() } else { 0 };
                    input.begin_frame(buttons);
                    InputSnapshot {
                        buttons: input,
                        ..InputSnapshot::default()
                    }
                })
                .collect()
        })
        .collect();
    let sc = Scenario {
        name: "squeeze".to_string(),
        streams,
        remote: vec![1],
    };
    let setup = fixture();
    let mut server = held_to_the_track(&setup);
    let mut client = held_to_the_track(&setup);
    for race in [&mut server, &mut client] {
        race.core.sim.weapons = Some(Arc::new(table(255)));
        race.core.sim.cannon_release_zeroes_clock = true;
    }
    for t in 0..START - 10 {
        server.tick(&sc.truth(t));
        client.tick(&sc.truth(t));
    }
    for race in [&mut server, &mut client] {
        race.core.sim.world.ships[1].pickup.weapon = Some(Weapon::Cannon);
    }
    for t in START - 10..START {
        server.tick(&sc.truth(t));
        client.tick(&sc.truth(t));
    }
    let authoritative = server.snapshot_sim();
    for t in START..START + WINDOW {
        client.tick(&sc.guess(t, Some(START - 1)));
        server.tick(&sc.truth(t));
    }
    let held = |race: &Race| {
        let pickup = &race.core.sim.world.ships[1].pickup;
        (pickup.cannon_rounds, pickup.cannon_reload.to_bits())
    };
    assert_ne!(held(&client), held(&server), "the guess must be wrong");
    client.reconcile(&authoritative, (START..START + WINDOW).map(|t| sc.truth(t)));
    assert_eq!(held(&client), held(&server));
    assert_eq!(client.core.sim.state_hash(), server.core.sim.state_hash());
}
