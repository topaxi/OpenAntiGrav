//! Two opponents on this project's driver forced nose to tail: the follower
//! feels the contact at its nose and steers off the leader's line, and the leader is pushed the other
//! way (`oag_ai::Driver::feel_craft_contact`; `docs/gameplay/ai.md`, "This
//! project's driver does not push a craft nose to tail").
//!
//! The same race runs twice from one seed: once with the second craft moved
//! onto the first's tail, closing, once left alone, so the drivers' own
//! choices cancel out.

use oag_gameplay::PlayerInputs;
use oag_raceplay as race;

const SEED: u64 = 3;
/// Ticks after GO before the contact is forced: the field has strung out.
const SETTLE: u64 = 600;
/// Ticks the pair is watched for after the contact.
const WATCH: u64 = 60;
/// How far behind the leader's centre the follower's is put: inside the two
/// collision boxes' reach (`2 * 13 * 0.75 / 2 = 9.75` for two Pulse hulls).
const BEHIND: f32 = 9.0;
/// How far across: well inside the two hulls' half-widths, in line.
const ACROSS: f32 = 0.5;
/// How fast the follower closes, along the leader's nose.
const CLOSING: f32 = 10.0;

fn start() -> Option<race::Race> {
    let image = oag_testdata::image("data/images/pulse-psp-usa.chd")?;
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        class: "venom".to_string(),
        mode: oag_race::Mode::SingleRace,
        difficulty: oag_ai::Difficulty::Novice,
        seed: Some(SEED),
        weapons_override: Some(false),
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading");
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    assert!(
        !race.core.sim.original_ai_active(),
        "this project's driver flies"
    );
    let mut moving = 0;
    for _ in 0..SETTLE + 2000 {
        race.tick(&PlayerInputs::none());
        let racing = (1..race.core.sim.ship_count() as usize).any(|s| {
            race.core.sim.world.ships[s]
                .physics
                .body
                .linear_velocity
                .length()
                > 5.0
        });
        moving += u64::from(racing || moving > 0);
        if moving == SETTLE {
            return Some(race);
        }
    }
    panic!("the field never left the grid");
}

/// Puts `b` on `a`'s tail, in line, at `a`'s pose and closing on it.
fn force_nose_to_tail(race: &mut race::Race, a: usize, b: usize) {
    let body = race.core.sim.world.ships[a].physics.body;
    let ship = &mut race.core.sim.world.ships[b];
    ship.physics.body.position = body.position - body.forward() * BEHIND - body.right() * ACROSS;
    ship.physics.body.orientation = body.orientation;
    ship.physics.body.linear_velocity = body.linear_velocity + body.forward() * CLOSING;
    ship.physics.body.angular_velocity = body.angular_velocity;
}

/// How far `slot` sits to the right of where `reference`'s same slot is.
fn across(race: &race::Race, reference: &race::Race, slot: usize) -> f32 {
    let body = reference.core.sim.world.ships[slot].physics.body;
    body.right()
        .dot(race.core.sim.world.ships[slot].physics.body.position - body.position)
}

/// What main's driver did: nothing of the contact reaches it.
fn forget_contacts(race: &mut race::Race) {
    for ship in &mut race.core.sim.world.ships {
        ship.driver.nose_contact = false;
        ship.driver.contact_push = 0;
    }
}

#[test]
#[ignore = "needs a Pulse PSP disc image under data/images/"]
fn a_follower_forced_onto_a_leaders_tail_feels_it_and_steers_off_its_line() {
    let Some(mut forced) = start() else {
        return;
    };
    let mut control = start().expect("second load");
    let (a, b) = (1, 2);
    force_nose_to_tail(&mut forced, a, b);
    force_nose_to_tail(&mut control, a, b);
    let contacts_before = forced.core.sim.pair_contact_ticks_of(b);
    forced.tick(&PlayerInputs::none());
    control.tick(&PlayerInputs::none());
    forget_contacts(&mut control);
    assert!(
        forced.core.sim.pair_contact_ticks_of(b) > contacts_before,
        "the forced placement never made a pair contact"
    );
    let follower = forced.core.sim.world.ships[b].driver;
    let leader = forced.core.sim.world.ships[a].driver;
    assert!(
        follower.nose_contact,
        "the follower's nose did not feel the leader"
    );
    assert!(
        !leader.nose_contact,
        "the leader was touched at its tail, not its nose"
    );
    let (push_b, push_a) = (
        f32::from_bits(follower.contact_push),
        f32::from_bits(leader.contact_push),
    );
    assert!(
        push_a * push_b < 0.0,
        "the two pushes should part the pair: leader {push_a}, follower {push_b}"
    );

    // Over the next second it moves off the leader's line, toward its
    // push. (The lift itself is `oag_ai`'s `contact_tests`: closing at
    // `CLOSING`, the control lifts on the closing speed as well.)
    for _ in 0..WATCH {
        forced.tick(&PlayerInputs::none());
        control.tick(&PlayerInputs::none());
        forget_contacts(&mut control);
    }
    let moved = across(&forced, &control, b);
    println!("follower push {push_b:+.2}, leader {push_a:+.2}, moved {moved:+.2} across");
    assert!(
        moved * push_b.signum() > 0.5,
        "the follower moved {moved:+.2} across against the contact forgotten, push {push_b:+.2}"
    );
}
