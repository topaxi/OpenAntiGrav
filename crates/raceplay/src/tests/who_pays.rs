//! Who a weapon's hit damages and who it pushes, on each title's own data, end to end through
//! `Race::tick` (`docs/gameplay/weapon-lineage.md`, "Who a hit damages, and who it pushes").
//!
//! Every case has four craft: the firer, the one struck, a bystander inside `blastradius` and
//! one far outside it. Each is measured against a twin race in which nothing was fired.

use super::*;
use oag_core::math::Vec3;
use oag_gameplay::PlayerInputs;
use oag_tables::weapons::Weapon;

const FIRER: usize = 0;
const STRUCK: usize = 1;
const BYSTANDER: usize = 2;
const FAR: usize = 3;

/// Reaches every craft of the case but [`FAR`].
const TABLE: &str = r#"<WeaponStats>
  <Weapon type="Global"><Stats slowdown_limit="0"/></Weapon>
  <Weapon type="Rocket"><Stats absorb="1" blastforce="40" blastradius="80" damage="10"
    slowdown_time="1" venomspeed="600" flashspeed="600" rapierspeed="600" phantomspeed="600"
    launchSpeed="0" spread="0"/></Weapon>
  <Weapon type="Missile"><Stats absorb="1" blastforce="40" blastradius="80" damage="10"
    slowdown_time="1" launchSpeed="0" lock_min_dist="10" lock_max_dist="400" venomspeed="600"
    flashspeed="600" rapierspeed="600" phantomspeed="600"/></Weapon>
  <Weapon type="Plasma"><Stats absorb="1" blastforce="40" blastradius="80" damage="10"
    slowdown_time="1" venomspeed="600" flashspeed="600" rapierspeed="600" phantomspeed="600"
    launchSpeed="0" charge_time="1"/></Weapon>
  <Weapon type="Mine"><Stats absorb="1" blastforce="40" blastradius="80" damage="10"
    slowdown_time="1" timetodie="9" trigger_radius="8"/></Weapon>
  <Weapon type="Bomb"><Stats absorb="1" blastforce="40" blastradius="80" damage="10"
    slowdown_time="1" timetodie="9" trigger_radius="8" damageradius="80"/></Weapon>
  <Weapon type="Shuriken"><Stats absorb="1" rhicochetForce="20" blastForce="40"
    blastradius="80" rhicochetdamage="5" blastdamage="10" slowdown_time="1" venomspeed="100"
    flashspeed="100" rapierspeed="100" phantomspeed="100" launchSpeed="0" fuse="9"/></Weapon>
  <Pickupodds class="Venom">
    <Weapon type="Rocket"><Stats ai="1" back="1" front="1" human="1"/></Weapon>
  </Pickupodds>
</WeaponStats>"#;

/// Where each craft stands: the firer 40 behind the struck one, the bystander 25 to its side.
const PLACES: [Vec3; 4] = [
    Vec3::new(0.0, 0.0, 40.0),
    Vec3::ZERO,
    Vec3::new(25.0, 0.0, 0.0),
    Vec3::new(600.0, 0.0, 0.0),
];

/// Per craft: energy lost, slowdown owed, and whether it was pushed.
type Toll = [(f32, bool, bool); 4];

/// What one shot of `kind` costs each craft on `title`, `fire` putting it in the world.
fn toll(title: &oag_title::Title, fire: impl Fn(&mut Race)) -> Toll {
    let run = |fired: bool| {
        let table = oag_tables::weapons::parse(TABLE).expect("the fixture table must parse");
        let mut race = race_with_weapon_table(Mode::SingleRace, enveloping_pad(), 1.0, table);
        race.core.sim.blast_push = title.weapons.blast_push.value;
        race.core.sim.bomb_reach = title.weapons.bomb_reach.value;
        for _ in 0..oag_race::COUNTDOWN_TICKS + 2 {
            race.tick(&PlayerInputs::none());
        }
        let world = &mut race.core.sim.world;
        world.ship_count = world.ship_count.max(PLACES.len() as u8);
        let pose = world.ships[FIRER];
        for (slot, ship) in world.ships.iter_mut().enumerate() {
            ship.active = slot < PLACES.len();
            if ship.active {
                ship.handling = pose.handling;
                ship.physics = pose.physics;
                ship.physics.body.position = PLACES[slot];
                ship.physics.body.linear_velocity = Vec3::ZERO;
                ship.physics.shield = 100.0;
                ship.physics.pending_impulse = Vec3::ZERO;
                ship.pending_slowdown = 0.0;
            }
        }
        if fired {
            fire(&mut race);
        }
        race.tick(&PlayerInputs::none());
        race
    };
    let (still, shot) = (run(false), run(true));
    std::array::from_fn(|slot| {
        let before = &still.core.sim.world.ships[slot];
        let after = &shot.core.sim.world.ships[slot];
        let moved = |ship: &oag_gameplay::Ship| {
            ship.physics.pending_impulse + ship.physics.body.linear_velocity
        };
        (
            before.physics.shield - after.physics.shield,
            after.pending_slowdown > before.pending_slowdown,
            (moved(after) - moved(before)).length() > 1e-3,
        )
    })
}

/// A shot of `kind` by [`FIRER`] whose next tick of flight crosses [`STRUCK`].
fn shot(kind: Weapon) -> impl Fn(&mut Race) {
    move |race| {
        race.core.sim.world.projectiles.spawn(
            kind,
            Vec3::new(0.0, 0.0, 6.0),
            Vec3::new(0.0, 0.0, -900.0),
            FIRER as u8,
        );
    }
}

/// A charge laid by [`FIRER`] under [`STRUCK`].
fn laid(kind: Weapon) -> impl Fn(&mut Race) {
    move |race| {
        race.core.sim.world.projectiles.lay(
            kind,
            Vec3::new(0.0, 0.0, 2.0),
            FIRER as u8,
            9.0,
            oag_core::math::Quat::IDENTITY,
        );
    }
}

fn titles() -> [&'static oag_title::Title; 5] {
    [
        oag_pulse::TITLE,
        oag_pure::TITLE,
        oag_hd::TITLE,
        oag_2048::TITLE,
        oag_omega::TITLE,
    ]
}

/// Damage and slowdown to the struck craft alone; a push to it and to whoever `pushed` names.
fn assert_struck_alone_pays(who: &str, toll: &Toll, pushed: [bool; 4]) {
    for slot in [FIRER, STRUCK, BYSTANDER, FAR] {
        let struck = slot == STRUCK;
        let (cost, slowed, moved) = toll[slot];
        assert_eq!(
            cost,
            if struck { 10.0 } else { 0.0 },
            "{who}: damage to {slot}"
        );
        assert_eq!(slowed, struck, "{who}: slowdown to {slot}");
        assert_eq!(moved, pushed[slot], "{who}: push on {slot}");
    }
}

/// The craft a Missile strikes is the only one it damages, and everybody in its blast but the
/// firer is pushed, on every title; the Rocket and the Plasma do the same.
#[test]
fn a_direct_hit_damages_the_struck_craft_and_pushes_all_but_the_firer() {
    for title in titles() {
        for kind in [Weapon::Missile, Weapon::Rocket, Weapon::Plasma] {
            assert_struck_alone_pays(
                &format!("{} {kind:?}", title.name),
                &toll(title, shot(kind)),
                [false, true, true, false],
            );
        }
    }
}

/// A Bomb damages the craft that tripped it alone. Its push reaches the craft that laid it on
/// every title but Pure.
#[test]
fn a_tripped_bomb_damages_its_tripper_and_pushes_by_the_titles_reach() {
    for title in titles() {
        let layer = title.name != oag_pure::TITLE.name;
        assert_struck_alone_pays(
            title.name,
            &toll(title, laid(Weapon::Bomb)),
            [layer, true, true, false],
        );
    }
}

/// A Mine damages and pushes its tripper and nobody else.
#[test]
fn a_tripped_mine_touches_its_tripper_alone() {
    for title in titles() {
        assert_struck_alone_pays(
            title.name,
            &toll(title, laid(Weapon::Mine)),
            [false, true, false, false],
        );
    }
}

/// A Bomb nobody tripped goes off for show: nobody pays when its fuse runs out.
#[test]
fn a_bomb_whose_fuse_runs_out_touches_nobody() {
    for title in titles() {
        let toll = toll(title, |race| {
            race.core.sim.world.projectiles.lay(
                Weapon::Bomb,
                Vec3::new(0.0, 0.0, 20.0),
                FIRER as u8,
                0.01,
                oag_core::math::Quat::IDENTITY,
            );
        });
        assert_eq!(toll, [(0.0, false, false); 4], "{}", title.name);
    }
}

/// A blade that meets a craft costs it the ricochet pair, touches no bystander and flies on;
/// where its fuse ends it, everyone in the radius but the thrower pays the blast pair.
#[test]
fn a_blade_ricochets_off_one_craft_and_ends_on_all_but_its_thrower() {
    let title = oag_pulse::TITLE;
    let met = toll(title, shot(Weapon::Shuriken));
    assert_eq!(met[STRUCK], (5.0, true, true));
    for slot in [FIRER, BYSTANDER, FAR] {
        assert_eq!(met[slot], (0.0, false, false), "slot {slot}");
    }
    let ended = toll(title, |race| {
        race.core.sim.world.projectiles.throw(
            Vec3::new(0.0, 0.0, 20.0),
            Vec3::new(0.0, 0.0, -60.0),
            FIRER as u8,
            0.01,
            Vec3::Y,
        );
    });
    for slot in [STRUCK, BYSTANDER] {
        assert_eq!(ended[slot], (10.0, true, true), "slot {slot}");
    }
    for slot in [FIRER, FAR] {
        assert_eq!(ended[slot], (0.0, false, false), "slot {slot}");
    }
}
