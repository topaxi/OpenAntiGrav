//! What ends a Missile that strikes no craft, on 2048's, HD's, Pulse's and Pure's own laws
//! (`docs/ghidra/functions/vita-2048-eu-v104/missile-endings.md`,
//! `docs/ghidra/functions/psp-pulse-usa/missile.md`, "The endings, run").

use super::*;
use crate::projectile::missile::{LaidCharge, WallEnding};
use crate::projectile::{FlightLaws, ImpactSound};

const DT: f32 = 1.0 / 60.0;

/// The speed every Missile here flies at, in units a second.
const SPEED: f32 = 200.0;

/// Pulse's flight with 2048's endings, so only the endings differ.
fn laws_2048() -> FlightLaws {
    FlightLaws {
        missile_endings: missile::Endings {
            life_seconds: 5.0,
            glances: 4,
            wall: WallEnding::ClockCue,
            laid_charge: LaidCharge::Ends,
        },
        ..FlightLaws::from(FloorArms::SteerToRidePoint)
    }
}

/// Pulse's own laws.
fn laws_pulse() -> FlightLaws {
    FlightLaws::from(FloorArms::SteerToRidePoint)
}

/// One Missile flying `+Z` from the origin.
fn launched() -> Projectiles {
    let mut projectiles = Projectiles::new();
    projectiles.spawn_guided(
        Weapon::Missile,
        Vec3::ZERO,
        Vec3::Z * SPEED,
        0,
        None,
        720.0,
        Vec3::Y,
    );
    projectiles
}

/// One update with a Mine's radius of 3 and a Bomb's of 6, what the titles author.
fn update(
    projectiles: &mut Projectiles,
    world: &CollisionWorld,
    laws: FlightLaws,
) -> [Option<Impact>; MAX_PROJECTILES] {
    projectiles.advance(
        DT,
        world,
        None,
        &[] as &[crate::test_craft::Ship],
        None,
        None,
        None,
        TriggerRadii {
            mine: Some(3.0),
            bomb: Some(6.0),
        },
        "VENOM",
        laws,
        OwnCraftProbe::NoBox,
        LaunchScale::DisplayScaled,
    )
}

/// Flies a fresh Missile to its end: the updates it took and the impact.
fn flown_out(world: &CollisionWorld, laws: FlightLaws) -> (usize, u8, Impact) {
    let mut projectiles = launched();
    let mut glances = 0;
    for tick in 1..1_000 {
        let impacts = update(&mut projectiles, world, laws);
        glances = glances.max(projectiles.slots[0].bounces);
        if let Some(impact) = impacts.into_iter().flatten().next() {
            return (tick, glances, impact);
        }
    }
    panic!("the missile never ended");
}

/// `0x811f9a1a`: `5.0 < age`, counted from the launch, where Pulse's literal is `3.0`.
#[test]
fn a_2048_missile_goes_off_when_its_five_seconds_are_up() {
    let world = empty_world();
    for (laws, seconds) in [(laws_2048(), 5.0), (laws_pulse(), 3.0)] {
        let (ticks, _, impact) = flown_out(&world, laws);
        let flew = ticks as f32 * DT;
        assert!((flew - seconds).abs() <= 2.0 * DT, "{flew} s for {seconds}");
        assert_eq!(
            (impact.struck, impact.blast, impact.sound),
            (None, false, ImpactSound::Ending)
        );
    }
}

/// Two facing walls, taller than the fall of five seconds and near enough that the fifth glance
/// comes before Pulse's three.
fn corridor() -> CollisionWorld {
    let tall = 10_000.0;
    let mut world = CollisionWorld::new();
    for (z, indices) in [
        (30.0, [[0, 1, 2], [0, 2, 3]]),
        (-30.0, [[0, 2, 1], [0, 3, 2]]),
    ] {
        world.push(TriangleSoup::new(
            vec![
                [-100.0, -tall, z],
                [-100.0, tall, z],
                [100.0, tall, z],
                [100.0, -tall, z],
            ],
            indices.to_vec(),
            Vec::new(),
            Surface::Wall,
            0,
        ));
    }
    world
}

/// `Missile_Update`: the count is raised, then tested against 5, so the fifth wall detonates; the
/// teardown calls no blast.
#[test]
fn a_2048_missile_glances_off_four_walls_and_detonates_on_the_fifth_without_a_blast() {
    let world = corridor();
    let (_, glances, impact) = flown_out(&world, laws_2048());
    assert_eq!(glances, 4);
    assert_eq!(
        (impact.struck, impact.blast, impact.sound),
        (None, false, ImpactSound::Ending)
    );
}

/// Run on PPSSPP: four glances, flags `0x14` with the count at 5 on the fifth wall, then
/// `MISSILEEXPWALL` from the pool's teardown with no craft's damage or push pending.
#[test]
fn pulses_missile_glances_off_four_walls_and_the_fifth_plays_the_glances_cue_without_a_blast() {
    let (_, glances, impact) = flown_out(&corridor(), laws_pulse());
    assert_eq!(glances, 4);
    assert_eq!(
        (impact.struck, impact.blast, impact.sound),
        (None, false, ImpactSound::Glance)
    );
}

/// HD's teardown (`0x00143a78`) posts the glance's cue on the last wall, and the clock keeps its own.
#[test]
fn hds_last_wall_plays_the_glances_cue_and_its_clock_does_not() {
    let mut laws = laws_2048();
    laws.missile_endings.wall = WallEnding::GlanceCue;
    let (_, glances, impact) = flown_out(&corridor(), laws);
    assert_eq!(
        (glances, impact.blast, impact.sound),
        (4, false, ImpactSound::Glance)
    );
    let (_, _, impact) = flown_out(&empty_world(), laws);
    assert_eq!((impact.blast, impact.sound), (false, ImpactSound::Ending));
}

/// A charge of `kind` at `at`, laid by slot 3.
fn lay(projectiles: &mut Projectiles, kind: Weapon, at: Vec3) {
    projectiles.slots[1] = Projectile {
        kind: Some(kind),
        position: at,
        owner: 3,
        lifetime: MAX_FLIGHT_SECONDS,
        ..Projectile::default()
    };
}

/// One update past a charge: whether the Missile and the charge are still there.
fn past(kind: Weapon, at: Vec3, laws: FlightLaws) -> ((bool, bool), [Option<Impact>; 2]) {
    let mut projectiles = launched();
    lay(&mut projectiles, kind, at);
    let impacts = update(&mut projectiles, &empty_world(), laws);
    let there = |slot: usize| projectiles.slots[slot].kind.is_some();
    ((there(0), there(1)), [impacts[0], impacts[1]])
}

/// `0x811f89fa`: within the charge's own radius of where the tick ended, both go, whichever the
/// charge; neither spends a blast and the Missile plays nothing.
#[test]
fn a_2048_missile_and_the_charge_it_reaches_go_off_together() {
    let end = Vec3::Z * SPEED * DT;
    for (kind, radius) in [(Weapon::Mine, 3.0), (Weapon::Bomb, 6.0)] {
        let near = end + Vec3::X * (radius - 0.1);
        let (left, [missile, charge]) = past(kind, near, laws_2048());
        assert_eq!(left, (false, false), "{kind:?}");
        let (missile, charge) = (
            missile.expect("the missile's"),
            charge.expect("the charge's"),
        );
        assert_eq!((missile.kind, missile.owner), (Weapon::Missile, 0));
        assert_eq!((missile.blast, missile.sound), (false, ImpactSound::Silent));
        assert_eq!((charge.kind, charge.owner, charge.blast), (kind, 3, false));

        let (left, _) = past(kind, end + Vec3::X * (radius + 0.1), laws_2048());
        assert_eq!(left, (true, true), "{kind:?} out of reach");
    }
}

/// A Mine or a Bomb within reach of the tick's end, or beside its middle: `0x08869bd0`'s four
/// cases, each placed on PPSSPP with the same outcome.
#[test]
fn pulses_missile_ends_on_every_charge_but_a_bomb_it_passed() {
    for (kind, at, survives) in four_charges() {
        let (left, [missile, charge]) = past(kind, at, laws_pulse());
        assert_eq!(left, (survives, false), "{kind:?} at {at:?}");
        assert!(!charge.expect("the charge's").blast);
        assert_eq!(
            missile.map(|impact| (impact.blast, impact.sound)),
            (!survives).then_some((false, ImpactSound::Silent)),
            "{kind:?} at {at:?}"
        );
    }
}

/// Pure's `0x08853b90` raises the destroy bit on the charge in every case and never on the
/// Missile.
#[test]
fn pures_missile_sets_every_charge_off_and_flies_on() {
    let mut laws = laws_pulse();
    laws.missile_endings.laid_charge = LaidCharge::FliesOn;
    for (kind, at, _) in four_charges() {
        let (left, [missile, charge]) = past(kind, at, laws);
        assert_eq!(left, (true, false), "{kind:?} at {at:?}");
        assert!(missile.is_none());
        assert!(!charge.expect("the charge's").blast);
    }
}

/// Each charge reached and passed, and whether a Missile that ends on charges outlives it.
fn four_charges() -> [(Weapon, Vec3, bool); 4] {
    let step = SPEED * DT;
    let reached = |radius: f32| Vec3::new(radius - 0.1, 0.0, step);
    let passed = |radius: f32| Vec3::new(radius - 0.05, 0.0, step * 0.5);
    [
        (Weapon::Mine, reached(3.0), false),
        (Weapon::Mine, passed(3.0), false),
        (Weapon::Bomb, reached(6.0), false),
        (Weapon::Bomb, passed(6.0), true),
    ]
}

/// `0x811f8fe6` against `0x811f8c38`: a charge the tick's travel passed goes too, and a Mine
/// there ends the Missile where a Bomb leaves it flying.
#[test]
fn a_2048_missile_that_passed_a_charge_is_ended_by_the_mine_and_not_by_the_bomb() {
    // A tick covers 3.3 units: both charges sit beside its middle, out of the end's reach.
    let beside = |radius: f32| Vec3::new(radius - 0.05, 0.0, SPEED * DT * 0.5);
    let (left, _) = past(Weapon::Mine, beside(3.0), laws_2048());
    assert_eq!(left, (false, false));
    let (left, [missile, charge]) = past(Weapon::Bomb, beside(6.0), laws_2048());
    assert_eq!(left, (true, false));
    assert!(missile.is_none() && charge.is_some());
}
