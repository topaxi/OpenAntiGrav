//! Every projectile that rides the floor keeps riding it on a tilted track, out
//! of a real disc, on Pulse and on Wipeout HD.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this
//! project does not ship. Run it with `just test-data`.
//!
//! A maintainer report, after the Cannon was fixed on tilted tracks
//! (`cannon_tilt_ground_truth.rs`): "a similar issue might be going on with
//! rockets". The Cannon's fault was a ridden normal seeded with world up, so its
//! first floor probe went down the *world* and landed on a different deck. The
//! Rocket, Missile, Plasma and Shuriken all carry a normal and probe along it, so
//! each is judged here by what that normal says about the floor under it.
//!
//! The craft is flown by the autopilot and the weapon is fired through the
//! pad every 30 ticks (the Cannon test's staging). Its shield is restored every
//! tick (a fixture choice, 2026-10-09): the race is armed, and whether an
//! opponent's beam destroys the firer depends on every line in the field, which
//! any handling change moves. HD's four-point hover once left the firer drained
//! on the first lap and parked, and the count below measured that, not a floor. On every tick a projectile is
//! in the air the test casts the original's own probe, the title's own reach for the weapon
//! (Pulse: `6.0` for the Rocket, `12.0` for the rest; HD: `6.0` for the Rocket, Missile and
//! Plasma) along `-surface` from the projectile, and asks two things of the floor it finds:
//!
//! - the carried normal agrees with the floor's (angle, degrees), and
//! - the projectile sits near [`RIDE_HEIGHT`] above it.
//!
//! The Plasma is exempt from both on the tick it is released and the three updates
//! after it, which do not ride (2026-10-31): it leaves the nose
//! at the craft's hover height and attitude and settles a tick later.
//!
//! A projectile born riding world up fails both within a few ticks of a bank
//! (measured 2026-10-08 with the seeds forced back to `Vec3::Y`: worst angle
//! 50.9 / 89.7 / 39.7 degrees for the Rocket / Missile / Plasma, and a Shuriken
//! 8.4 units off its ride height). A tick with no floor within the probe is a
//! fall and is not judged.

use oag_gameplay::PlayerInputs;
use oag_gameplay::input::{Button, Input};
use oag_physics::{Ray, Raycaster};
use oag_raceplay as race;
use oag_tables::weapons::Weapon;

const PULSE: (&str, &str) = (
    "data/images/pulse-psp-eu.chd",
    r"Data\Environments\03_Track\track.vex",
);
const HD: (&str, &str) = (
    "data/images/hdfury-ps3-eu-dec.iso",
    "/data/environments/01_vineta_k/track.vex",
);

/// How far above the floor a projectile rides, and how far off it may be.
const RIDE_HEIGHT: f32 = oag_weapons::projectile::RIDE_HEIGHT;
const HEIGHT_TOLERANCE: f32 = 2.0;
/// The release tick and the three updates after it, in which a Plasma does not ride.
const PLASMA_UNRIDDEN_UPDATES: u32 = 4;
const ANGLE_TOLERANCE_DEGREES: f32 = 20.0;
/// The reattach update and the four after it, in which a Plasma's ride overshoots and decays.
const PLASMA_REATTACH_RIPPLE_UPDATES: u32 = 5;

fn snapshot(bits: u32, previous: Option<&Input>) -> oag_gameplay::InputSnapshot {
    let mut buttons = previous.copied().unwrap_or_else(Input::new);
    buttons.begin_frame(bits);
    oag_gameplay::InputSnapshot {
        buttons,
        ..oag_gameplay::InputSnapshot::new()
    }
}

#[derive(Default)]
struct Ride {
    shots: u32,
    tilted_shots: u32,
    judged_ticks: u32,
    worst_height_error: f32,
    worst_angle: f32,
}

fn start(image: &str, track: &str) -> Option<race::Race> {
    let image = oag_testdata::image(image)?;
    let mut loaded = race::load(&race::Options {
        no_effects: true,
        source: image.display().to_string(),
        track: Some(track.to_string()),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        opponent_teams: Vec::new(),
        ..race::Options::default()
    })
    .expect("loading the race");
    // The ride law is judged on the line the shots were measured on; the launch boost, which
    // every title that authors it now flies, moves where the autopilot fires. With it
    // on, HD's Plasma reads 2.37 against 2.0: a reattach ripple over a dip in the road
    // that falls outside the settling window (`docs/gameplay/projectile-floor.md`,
    // "HD Plasma, launch boost on").
    loaded.setup.start_boost = None;
    Some(race::Race::start(loaded.setup, loaded.view, loaded.modules))
}

/// Fires `weapon` from the autopilot's craft every 30 ticks for `ticks` ticks,
/// judging each tick it is in the air.
fn ride(title: (&str, &str), weapon: Weapon, ticks: u32) -> Option<Ride> {
    let mut race = start(title.0, title.1)?;
    // The field these rides were measured beside: this project's driver firing on
    // the original's law. The law now follows the driver
    // (`docs/architecture/adr/0110-the-fire-law-follows-the-driver.md`), and another
    // field's shots move the target a Missile homes on; pinned, as the claim is the
    // ride, not the field.
    race.core.sim.set_fire_law(race::FireLaw::Original);
    let craft_box =
        race.core.sim.own_craft_probe() == oag_weapons::projectile::OwnCraftProbe::CraftBox;
    let mut input: Option<Input> = None;
    let mut next_shot = 200;
    let mut out = Ride::default();
    let shield = race.core.sim.world.ships[0].physics.shield;
    for tick in 0..ticks {
        race.core.sim.set_autopilot(true);
        if tick < next_shot {
            let snap = snapshot(Button::Cross.bit(), input.as_ref());
            input = Some(snap.buttons);
            race.core.sim.world.ships[0].physics.shield = shield;
            race.tick(&PlayerInputs::single(snap));
            continue;
        }
        out.shots += 1;
        if race.core.sim.world.ships[0].physics.body.up().y < 0.95 {
            out.tilted_shots += 1;
        }
        race.core.sim.world.projectiles.clear();
        race.core.sim.world.ships[0].pickup.weapon = Some(weapon);
        // A Plasma bolt winds up for a second on the nose before it flies.
        let span = if weapon == Weapon::Plasma { 75 } else { 14 };
        next_shot = tick + 30;
        let mut flown = 0_u32;
        let mut was_airborne = false;
        let mut reattach_ripple = 0_u32;
        let mut hidden = false;
        // A shot fired by a craft in the air (off `03_Track`'s (-505, 24, 372) crest) is born
        // at the craft's height, 5.2 to 5.4 above the road, and rides from its second update.
        let fired_airborne = race.core.sim.world.ships[0].physics.grounded == 0.0;
        for k in 0..span {
            let bits = if k == 0 {
                Button::Cross.bit() | Button::Square.bit()
            } else {
                Button::Cross.bit()
            };
            let snap = snapshot(bits, input.as_ref());
            input = Some(snap.buttons);
            race.core.sim.world.ships[0].physics.shield = shield;
            race.tick(&PlayerInputs::single(snap));
            let Some(shot) = race
                .core
                .sim
                .world
                .projectiles
                .slots
                .iter()
                .find(|p| p.kind == Some(weapon) && p.owner == 0)
                .copied()
            else {
                break;
            };
            if shot.charge > 0.0 {
                continue;
            }
            // Counted before any `continue` below: a miss is still an update.
            flown += 1;
            let reach = race.core.sim.flight_laws().probes.for_weapon(weapon);
            let was_hidden = std::mem::replace(
                &mut hidden,
                craft_box
                    && oag_weapons::projectile::any_box_blocks(
                        &race.core.sim.world.ships,
                        shot.position,
                        shot.position - shot.surface * reach,
                        None,
                    ),
            );
            let Some(floor) = race.core.sim.collision().raycast(
                Ray::new(shot.position, -shot.surface, reach),
                None,
                false,
            ) else {
                was_airborne = true;
                continue;
            };
            // The first probe hit after a miss is the shot finding a floor again,
            // not riding one: a craft fired off a crest or a jump (`01_Vineta_K`,
            // tick 2480 once opponents flew their own teams' stats: 8 ticks with no
            // floor inside the 12-unit probe, then 7.37 above the road, and it was
            // back at 3.00 the next tick) carries the shot out past the probe's reach.
            // The shot's own probe ran before it moved and still missed, so its surface is
            // the one it left the road with: both are judged from the second tick on.
            let reattaching = std::mem::replace(&mut was_airborne, false);
            // A wall under the probe is the weapon's own ending or bounce, not a
            // floor to ride.
            if !floor.surface.is_hoverable() {
                continue;
            }
            out.judged_ticks += 1;
            let ride_height = if weapon == Weapon::Plasma {
                oag_weapons::projectile::plasma::RIDE_HEIGHT
            } else {
                RIDE_HEIGHT
            };
            // The Plasma's release tick carries the craft's own attitude, not a
            // ridden normal, for the angle as for the height. Since the
            // autopilot carries the original's engine bits (2026-10-19) it
            // reaches 03_Track's (-476, 15, 352) crest faster and releases
            // there with its nose up: 21 to 28 degrees on the release tick on
            // four laps, under 15 on every tick after. A world-up seed stays
            // wrong for ticks, so the later ticks still catch it.
            // **Re-judged 2026-10-31 (`pulse-plasma-timing`).** The original's first
            // three `Plasma_Update`s after the release do not ride (`plasma.md`, "the
            // detonation leg fixed"): the bolt falls at the release attitude, so the
            // angle and the height are judged from the fourth update on, and
            // against the Plasma's own ride height.
            if weapon == Weapon::Plasma && flown <= PLASMA_UNRIDDEN_UPDATES {
                continue;
            }
            // A shot a craft's box hides from the probe falls this update and the next
            // (`Weapons::own_craft_box_hides_track`): a craft keeping pace with its own rocket
            // stays inside that reach for many updates.
            if hidden || was_hidden {
                continue;
            }
            if !reattaching {
                out.worst_angle = out.worst_angle.max(
                    floor
                        .normal
                        .dot(shot.surface)
                        .clamp(-1.0, 1.0)
                        .acos()
                        .to_degrees(),
                );
            }
            // The first ride steers toward a ride point that can be metres above a
            // slow bolt (HD's fires at a crawl, `launch_kmh` of a craft barely moving):
            // `velocity = normalize(ride point - position) * speed` climbs at once and
            // overshoots for two updates before it settles, the law's own shape. So the
            // height is judged from the third update after the first ride.
            let settling = weapon == Weapon::Plasma && flown <= PLASMA_UNRIDDEN_UPDATES + 2;
            // A Plasma that finds the floor again after a miss rides a period-2 overshoot
            // that decays in five updates, the ride law's own shape: over the 3-unit dip at
            // `01_Vineta_K` (770, -131, 370) it reads 9.1, 6.2, 3.4, 6.0, 3.6 against 4.0
            // (`docs/gameplay/projectile-floor.md`, "HD Plasma, launch boost on"). Which
            // update reaches the dip moves with the firing point, so the ripple is left
            // out of the height rather than caught or missed by the line the craft flew.
            if reattaching && weapon == Weapon::Plasma {
                reattach_ripple = PLASMA_REATTACH_RIPPLE_UPDATES;
            }
            let rippling = reattach_ripple > 0;
            reattach_ripple = reattach_ripple.saturating_sub(1);
            let launching = fired_airborne && flown == 1;
            if !reattaching && !settling && !rippling && !launching {
                out.worst_height_error = out
                    .worst_height_error
                    .max((floor.distance - ride_height).abs());
            }
        }
    }
    Some(out)
}

fn assert_rides(title: (&str, &str), weapon: Weapon, ticks: u32) {
    let Some(ride) = ride(title, weapon, ticks) else {
        return;
    };
    println!(
        "{weapon:?} on {}: {} shots, {} tilted, {} judged ticks, worst height error {:.2}, worst angle {:.1}",
        title.1,
        ride.shots,
        ride.tilted_shots,
        ride.judged_ticks,
        ride.worst_height_error,
        ride.worst_angle
    );
    assert!(
        ride.tilted_shots >= 20,
        "only {} of {} shots left a tilted craft",
        ride.tilted_shots,
        ride.shots
    );
    assert!(
        ride.judged_ticks >= 100,
        "{} ticks judged",
        ride.judged_ticks
    );
    assert!(
        ride.worst_angle < ANGLE_TOLERANCE_DEGREES,
        "a {weapon:?} carried a normal {:.1} degrees off the floor under it",
        ride.worst_angle
    );
    assert!(
        ride.worst_height_error < HEIGHT_TOLERANCE,
        "a {weapon:?} rode {:.2} units off its ride height",
        ride.worst_height_error
    );
}

macro_rules! rides_laid {
    ($($name:ident: $title:expr, $weapon:expr, $pose:expr;)*) => {$(
        #[test]
        #[ignore = "needs a disc image in data/images/"]
        fn $name() {
            assert_laid_on_a_bank($title, $weapon, $pose);
        }
    )*};
}

macro_rules! rides {
    ($($name:ident: $title:expr, $weapon:expr, $ticks:expr;)*) => {$(
        #[test]
        #[ignore = "needs a disc image in data/images/"]
        fn $name() {
            assert_rides($title, $weapon, $ticks);
        }
    )*};
}

rides! {
    pulse_rocket_rides_the_floor_on_a_bank: PULSE, Weapon::Rocket, 9_000;
    pulse_missile_rides_the_floor_on_a_bank: PULSE, Weapon::Missile, 9_000;
    pulse_plasma_rides_the_floor_on_a_bank: PULSE, Weapon::Plasma, 9_000;
    pulse_shuriken_rides_the_floor_on_a_bank: PULSE, Weapon::Shuriken, 9_000;
    hd_rocket_rides_the_floor_on_a_bank: HD, Weapon::Rocket, 9_000;
    hd_missile_rides_the_floor_on_a_bank: HD, Weapon::Missile, 9_000;
    hd_plasma_rides_the_floor_on_a_bank: HD, Weapon::Plasma, 9_000;
    hd_shuriken_rides_the_floor_on_a_bank: HD, Weapon::Shuriken, 9_000;
}

/// A Mine or Bomb is laid `back` behind the craft along its own forward, wherever it is tilted,
/// and the drawn pose takes the craft's up where the title poses it from the craft. HD lays at the
/// rear anchor (`docs/ghidra/functions/ps3-hdfury-eu/mine-halo.md`, "The lay point"). On Pulse
/// the original does too, not wired (`mine.md`, "A real press lays at the rear anchor"); this
/// pins this engine's lay point.
///
/// Pulse's Mine spins on its own axis (`Mine_PoseNode`, measured), so its pose is not judged.
/// HD's spins about the up it was laid with, which that turn leaves where it was. Pulse's Bomb is
/// posed once from the craft's up (`Bomb_Init`, measured), HD's keeps the frozen craft pose.
fn assert_laid_on_a_bank(title: (&str, &str), weapon: Weapon, (back, judge_pose): (f32, bool)) {
    let Some(mut race) = start(title.0, title.1) else {
        return;
    };
    let mut input: Option<Input> = None;
    let mut next_drop = 200;
    let (mut tilted, mut worst_offset, mut worst_pose) = (0, 0.0_f32, 1.0_f32);
    // Restored every tick, as `ride`'s is: a laid Bomb that a rival trips on the tick it
    // lands blasts the firer too, and on a title that stuns the hit craft (Pulse's posted
    // blast push) a run of them drains the pool and parks the craft on the flat.
    let shield = race.core.sim.world.ships[0].physics.shield;
    for tick in 0..9_000_u32 {
        race.core.sim.world.ships[0].physics.shield = shield;
        // Pressed and released on alternate ticks: a held button is one edge.
        let dropping = tick >= next_drop && (tick - next_drop) % 2 == 0;
        race.core.sim.set_autopilot(true);
        // Anything in the pool after the tick was laid on it.
        race.core.sim.world.projectiles.clear();
        if tick >= next_drop {
            race.core.sim.world.ships[0].pickup.weapon = Some(weapon);
        }
        let bits = if dropping {
            Button::Cross.bit() | Button::Square.bit()
        } else {
            Button::Cross.bit()
        };
        let snap = snapshot(bits, input.as_ref());
        input = Some(snap.buttons);
        let before = race.core.sim.world.ships[0].physics;
        race.tick(&PlayerInputs::single(snap));
        let laid: Vec<_> = race
            .core
            .sim
            .world
            .projectiles
            .slots
            .iter()
            .filter(|p| p.kind == Some(weapon) && p.owner == 0)
            .copied()
            .collect();
        if laid.is_empty() {
            continue;
        }
        next_drop = tick + 20;
        let up = before.body.up();
        if up.y >= 0.95 {
            continue;
        }
        for laid in laid {
            tilted += 1;
            let expected = before.body.position - before.body.forward() * back;
            worst_offset = worst_offset.max((laid.position - expected).length());
        }
        if judge_pose {
            let matrices = match weapon {
                Weapon::Mine => race.mine_model_matrices(),
                _ => race.bomb_model_matrices(),
            };
            let pose = matrices
                .iter()
                .map(|m| match weapon {
                    Weapon::Mine => m.transform_vector3(up),
                    _ => m.y_axis.truncate(),
                })
                .map(|posed| posed.normalize().dot(up))
                .fold(f32::MAX, f32::min);
            worst_pose = worst_pose.min(pose);
        }
    }
    println!(
        "{weapon:?} on {}: {tilted} laid on a tilt, worst offset {worst_offset}, worst pose.up {worst_pose}",
        title.1
    );
    assert!(tilted >= 20, "only {tilted} laid on a tilt");
    assert!(
        worst_offset < 1e-3,
        "laid {worst_offset} units from {back} behind the craft"
    );
    assert!(
        worst_pose > 0.99,
        "drawn with up {worst_pose} off the craft's"
    );
}

rides_laid! {
    pulse_mine_is_laid_where_the_banked_craft_is: PULSE, Weapon::Mine, (0.0, false);
    pulse_bomb_is_laid_where_the_banked_craft_is_and_posed_from_its_up: PULSE, Weapon::Bomb, (0.0, true);
    hd_mine_is_laid_behind_the_banked_craft_and_spins_about_its_up: HD, Weapon::Mine, (4.875, true);
    hd_bomb_is_laid_behind_the_banked_craft_and_posed_from_its_up: HD, Weapon::Bomb, (4.875, true);
}
