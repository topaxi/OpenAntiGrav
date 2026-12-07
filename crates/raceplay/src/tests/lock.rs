//! The lock-on as a simulation quantity: it takes on the ticks the reticle
//! always took it on, reads no camera, is hashed, and gates every person-flown
//! slot's shot alike. See [`crate::lock`].

use super::*;
use oag_gameplay::PlayerInputs;
use oag_race::sight;
use oag_tables::weapons::Weapon;

/// A race with slot 1 parked `distance` ahead of slot 0 and `side` to its right,
/// slot 0 holding `weapon` under `pulse`'s reticle dialect or Wipeout HD's.
fn parked_race(weapon: Weapon, pulse: bool, distance: f32, side: f32) -> (Race, Vec3) {
    let mut race = race_with_a_grid_sighted(title_sighting(pulse));
    race.core.sim.weapons = Some(Arc::new(match weapon {
        Weapon::LeachBeam => one_leach_beam_table(),
        _ => one_missile_table(),
    }));
    let body = race.core.sim.world.ships[0].physics.body;
    let at = body.position + body.forward() * distance + body.right() * side;
    race.core.sim.world.ships[0].pickup.weapon = Some(weapon);
    (race, at)
}

/// One tick with slot 1 held at `at`.
fn tick_parked(race: &mut Race, at: Vec3) {
    race.core.sim.world.ships[1].physics.body.position = at;
    race.core.sim.world.ships[1].physics.body.linear_velocity = Vec3::ZERO;
    race.tick(&PlayerInputs::none());
}

/// The tick the simulation's lock first reads taken, for 200 ticks.
fn first_lock(weapon: Weapon, pulse: bool, distance: f32, side: f32) -> Option<usize> {
    let (mut race, at) = parked_race(weapon, pulse, distance, side);
    (0..200).find(|_| {
        tick_parked(&mut race, at);
        race.core.sim.lock_of(0).locked()
    })
}

/// The simulation's lock takes on the ticks the camera-fed reticle took it on
/// before the lock moved, measured on the unchanged tree: the Missile's `0.8` s
/// hold (tick 48), the Pulse LeachBeam's closing (tick 20), and Wipeout HD's
/// LeachBeam on the Missile's law (tick 48) - dead ahead and off to a side.
#[test]
fn the_sim_lock_takes_on_the_ticks_the_reticle_always_did() {
    for (weapon, pulse, expected) in [
        (Weapon::Missile, true, 48),
        (Weapon::LeachBeam, true, 20),
        (Weapon::LeachBeam, false, 48),
    ] {
        for (distance, side) in [(60.0, 0.0), (60.0, 15.0)] {
            assert_eq!(
                first_lock(weapon, pulse, distance, side),
                Some(expected),
                "{weapon:?} (pulse dialect {pulse}) at {distance} ahead, {side} aside"
            );
        }
    }
}

/// The lock's craft is public: one craft ahead in the window, the same through seeking and
/// locked, and none once the Missile is gone.
#[test]
fn the_lock_names_the_craft_it_is_over() {
    let (mut race, at) = parked_race(Weapon::Missile, true, 60.0, 0.0);
    tick_parked(&mut race, at);
    let target = race.core.sim.lock_target_of(0);
    assert!(target.is_some_and(|t| t != 0), "{target:?}");
    let mut seeking = false;
    for _ in 0..60 {
        tick_parked(&mut race, at);
        assert_eq!(race.core.sim.lock_target_of(0), target);
        seeking |= race.core.sim.lock_of(0).visible() && !race.core.sim.lock_of(0).locked();
    }
    assert!(seeking, "never seen seeking");
    assert!(
        race.core.sim.lock_of(0).locked(),
        "not locked after 60 ticks"
    );
    race.core.sim.world.ships[0].pickup.weapon = None;
    tick_parked(&mut race, at);
    assert_eq!(race.core.sim.lock_target_of(0), None);
}

/// The picture's reticle follows the simulation's lock on the very tick, in
/// every state it passes through.
#[test]
fn the_reticle_shows_the_lock_the_simulation_took() {
    for (weapon, pulse) in [(Weapon::Missile, true), (Weapon::LeachBeam, true)] {
        let (mut race, at) = parked_race(weapon, pulse, 60.0, 0.0);
        let mut taken = false;
        for tick in 0..120 {
            tick_parked(&mut race, at);
            assert_eq!(
                race.sight().locked(),
                race.core.sim.lock_of(0).locked(),
                "{weapon:?}: the reticle disagrees with the lock on tick {tick}"
            );
            taken |= race.core.sim.lock_of(0).locked();
        }
        assert!(taken, "{weapon:?} never locked");
    }
}

/// The lock reads no camera and no reticle: a camera pointed straight away from
/// the target, the widest field of view and a reticle that has never seen it
/// change nothing about when the simulation locks, nor about the state hash.
///
/// The old primary lock was the reticle's own arrival, so a camera looking away
/// put the target behind it and the lock never formed.
#[test]
fn the_lock_does_not_read_the_camera() {
    let (mut plain, at) = parked_race(Weapon::Missile, true, 60.0, 0.0);
    let (mut turned, _) = parked_race(Weapon::Missile, true, 60.0, 0.0);
    let body = turned.core.sim.world.ships[0].physics.body;
    turned.view.camera_override = Some(crate::options::CameraOverride {
        eye: body.position - body.forward() * 40.0,
        orientation: body.orientation * Quat::from_rotation_y(std::f32::consts::PI),
        fov_deg: Some(120.0),
        shape: None,
    });
    turned.set_sight_fov(oag_display::display::Fov::default());
    let mut locked_at = None;
    for tick in 0..100 {
        tick_parked(&mut plain, at);
        tick_parked(&mut turned, at);
        assert_eq!(
            plain.core.sim.state_hash(),
            turned.core.sim.state_hash(),
            "the camera reached the state hash on tick {tick}"
        );
        if locked_at.is_none() && turned.core.sim.lock_of(0).locked() {
            locked_at = Some(tick);
        }
    }
    assert_eq!(locked_at, Some(48), "the lock moved with the camera");
    assert!(
        !turned.sight().locked() || turned.core.sim.lock_of(0).locked(),
        "the reticle cannot be locked on a lock the simulation does not hold"
    );
}

/// The lock is in the state hash while its slot holds a weapon that locks, so a
/// client and a server that disagree about a lock disagree about the hash - and
/// is left out for a weapon that does not, so no other race's hash moved.
#[test]
fn the_lock_is_hashed_while_a_lock_weapon_is_held() {
    let nudge = |race: &mut Race| {
        let projected = Some(sight::Projected {
            screen: [100.0, 100.0],
            distance: 50.0,
        });
        race.core.sim.locks[0].update(0.3, projected);
    };
    for (weapon, hashed) in [
        (Weapon::Missile, true),
        (Weapon::LeachBeam, true),
        (Weapon::Rocket, false),
    ] {
        let (mut race, _) = parked_race(weapon, true, 60.0, 0.0);
        race.tick(&PlayerInputs::none());
        let before = race.core.sim.state_hash();
        nudge(&mut race);
        assert_eq!(
            race.core.sim.state_hash() != before,
            hashed,
            "{weapon:?}: the lock's presence in the hash is wrong"
        );
    }
}

/// A second person's shot needs the lock as the primary's does: pressed before
/// their own lock has closed the beam fires unlocked, and after it, locked.
#[test]
fn a_second_persons_early_leach_press_fires_unlocked() {
    let mut race = race_with_a_grid_sighted(title_sighting(true));
    race.core.sim.weapons = Some(Arc::new(one_leach_beam_table()));
    race.core.sim.world.controllers[1] = oag_gameplay::Controller::Local;
    let forward = race.core.sim.world.ships[0].physics.body.forward();
    let rival = race.core.sim.world.ships[0].physics.body.position;
    let shooter = rival - forward * 60.0;
    race.core.sim.world.ships[1].physics.body.orientation =
        race.core.sim.world.ships[0].physics.body.orientation;
    race.core.sim.world.ships[1].pickup.weapon = Some(Weapon::LeachBeam);
    let mut buttons = Buttons::new();
    buttons.tick(0);
    for tick in 0..=5 {
        race.core.sim.world.ships[0].physics.body.position = rival;
        race.core.sim.world.ships[0].physics.body.linear_velocity = Vec3::ZERO;
        race.core.sim.world.ships[1].physics.body.position = shooter;
        race.core.sim.world.ships[1].physics.body.linear_velocity = Vec3::ZERO;
        let mut inputs = PlayerInputs::none();
        inputs.set(1, buttons.tick(if tick == 5 { SQUARE } else { 0 }));
        race.tick(&inputs);
    }
    let beam = race.core.sim.world.leach_beams[0].expect("slot 1's press must fire");
    assert_eq!(beam.owner, 1);
    assert_eq!(
        beam.kind,
        oag_weapons::projectile::leach_beam::Kind::Unlocked,
        "a second pad's shot took a target before its own lock had closed"
    );
}

/// A quiet replay holds the hash with no exception for the lock: the Missile is
/// handed over at the start of the window, the hold runs entirely under
/// `tick_sim_only` - which advances no camera and no reticle - and the whole
/// simulation, the lock included, matches the normal path on every tick, for
/// both lock weapons.
#[test]
fn a_quiet_replay_locks_exactly_as_a_normal_tick_does() {
    for (weapon, pulse) in [(Weapon::Missile, true), (Weapon::LeachBeam, true)] {
        let (mut normal, at) = parked_race(weapon, pulse, 60.0, 0.0);
        let (mut quiet, _) = parked_race(weapon, pulse, 60.0, 0.0);
        let mut locked_at = None;
        for tick in 0..100 {
            for race in [&mut normal, &mut quiet] {
                race.core.sim.world.ships[1].physics.body.position = at;
                race.core.sim.world.ships[1].physics.body.linear_velocity = Vec3::ZERO;
            }
            normal.tick(&PlayerInputs::none());
            quiet.tick_sim_only(&PlayerInputs::none());
            assert_eq!(
                normal.core.sim.state_hash(),
                quiet.core.sim.state_hash(),
                "{weapon:?}: the quiet path left the normal one on tick {tick}"
            );
            if locked_at.is_none() && quiet.core.sim.lock_of(0).locked() {
                locked_at = Some(tick);
            }
        }
        assert!(
            locked_at.is_some(),
            "{weapon:?}: the lock never formed under the quiet path"
        );
        assert!(
            !quiet.sight().locked() && !quiet.sight().visible(),
            "{weapon:?}: a quiet tick advanced the picture's reticle"
        );
        normal.core.sim.drain_announcements();
        quiet.core.sim.drain_announcements();
        normal.core.sim.drain_class_announcements();
        quiet.core.sim.drain_class_announcements();
        assert_eq!(
            format!("{:?}", normal.core.sim),
            format!("{:?}", quiet.core.sim),
            "{weapon:?}: the sims differ outside the hash"
        );
    }
}

/// The primary's Missile takes its target from the simulation's lock and from
/// nothing the camera shows: with the camera turned straight away from the
/// target (so a reticle through it would never lock), a press after the hold
/// carries the lock and a press inside the hold fires unguided.
#[test]
fn the_primarys_missile_is_guided_by_the_sim_lock_whatever_the_camera_shows() {
    let target_of_shot = |press_at: usize| {
        let (mut race, at) = parked_race(Weapon::Missile, true, 60.0, 0.0);
        let body = race.core.sim.world.ships[0].physics.body;
        race.view.camera_override = Some(crate::options::CameraOverride {
            eye: body.position - body.forward() * 40.0,
            orientation: body.orientation * Quat::from_rotation_y(std::f32::consts::PI),
            fov_deg: None,
            shape: None,
        });
        let mut buttons = Buttons::new();
        buttons.tick(0);
        for tick in 0..=press_at {
            race.core.sim.world.ships[1].physics.body.position = at;
            race.core.sim.world.ships[1].physics.body.linear_velocity = Vec3::ZERO;
            let input = buttons.tick(if tick == press_at { SQUARE } else { 0 });
            race.tick(&PlayerInputs::single(input));
        }
        let shot = race
            .core
            .sim
            .world
            .projectiles
            .slots
            .iter()
            .find(|projectile| projectile.kind.is_some() && projectile.owner == 0)
            .expect("the press did not fire the Missile");
        shot.target
    };
    assert!(
        target_of_shot(60).is_some(),
        "a held lock did not guide the shot"
    );
    assert_eq!(
        target_of_shot(10),
        None,
        "a press inside the hold was guided"
    );
}

/// `Race::start` applies the load's reticle with no further call, and keeps the
/// simulation's grid apart from the view's: a race loaded for an authored split
/// draws its reticle in one view, but its hashed locks stay in the title's whole
/// space, so a server with no screen agrees with the client.
#[test]
fn a_race_starts_with_the_loads_reticle_and_the_locks_ignore_the_split_view() {
    let race = race_with_a_grid_sighted(Sighting {
        lock_screen: [1920.0, 1080.0],
        view_screen: [1920.0, 540.0],
        columns_screen: None,
        leach_law: true,
        chase_gain: 1.0,
        span: None,
    });
    assert_eq!(race.sight().screen(), [1920.0, 540.0]);
    assert!(
        race.view
            .huds
            .iter()
            .all(|hud| hud.sight.screen() == [1920.0, 540.0])
    );
    assert!(
        race.core
            .sim
            .locks
            .iter()
            .all(|lock| lock.screen() == [1920.0, 1080.0])
    );
    let unset = race_with_a_grid();
    assert_eq!(unset.core.sim.locks[0].screen(), oag_race::sight::SCREEN);
}

/// A `2h,2v` race has a window of each cut: the slots of the side-by-side window project
/// their reticle into the left-and-right family's view and the others into the rows one, and
/// the locks stay in the title's whole grid.
#[test]
fn each_windows_slots_sight_in_their_own_views_grid() {
    use crate::viewpoint::WindowViews;
    use oag_render::viewport::Cut;
    let mut race = race_with_a_grid_sighted(Sighting {
        lock_screen: [1920.0, 1080.0],
        view_screen: [1920.0, 540.0],
        columns_screen: Some([960.0, 1080.0]),
        span: None,
        leach_law: false,
        chase_gain: 1.0,
    });
    assert_eq!(race.set_viewport_count(4), 4);
    race.set_windows(vec![
        WindowViews {
            seats: vec![0, 1],
            cut: Cut::Horizontal,
        },
        WindowViews {
            seats: vec![2, 3],
            cut: Cut::Vertical,
        },
    ]);
    for (slot, grid) in [
        (0, [1920.0, 540.0]),
        (1, [1920.0, 540.0]),
        (2, [960.0, 1080.0]),
        (3, [960.0, 1080.0]),
    ] {
        assert_eq!(race.sight_screen_of(slot), grid, "slot {slot}");
    }
    race.set_windows(Vec::new());
    assert_eq!(race.set_viewport_count(2), 2);
    race.set_cut(Cut::Vertical);
    assert_eq!(
        race.sight_screen_of(1),
        [960.0, 1080.0],
        "no window: the race's own cut"
    );
    race.set_cut(Cut::Horizontal);
    assert_eq!(race.sight_screen_of(1), [1920.0, 540.0]);
    assert!(
        race.core
            .sim
            .locks
            .iter()
            .all(|lock| lock.screen() == [1920.0, 1080.0])
    );
}
