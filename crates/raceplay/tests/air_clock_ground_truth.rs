//! The circuit decides how long a craft may stay in the air (`docs/gameplay/leaving-the-track.md`,
//! "The circuit decides"): eight seconds on 2048's own, four on HD's, in 2048 and in Omega, for
//! 2048's craft and HD's alike.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this project does not ship.

use oag_core::math::{Quat, Vec3};
use oag_gameplay::PlayerInputs;
use oag_gameplay::input::{Button, Input};
use oag_physics::collide::{Ray, Raycaster as _};
use oag_raceplay as race;
use oag_raceplay::RespawnCause;

fn source(title: &str) -> Option<String> {
    let path = match title {
        "2048" => oag_testdata::exact("data/extracted/vita/PCSF00007"),
        "omega" => oag_testdata::image("data/images/omega-ps4-eu.pkg"),
        other => panic!("{other} is no title"),
    };
    path.map(|path| path.display().to_string())
}

fn options(source: &str, track: &str, team: &str) -> race::Options {
    race::Options {
        source: source.to_string(),
        class: "RAPIER".to_string(),
        mode: oag_race::Mode::TimeTrial,
        track: Some(track.to_string()),
        team: Some(team.to_string()),
        seed: Some(1),
        no_effects: true,
        ..race::Options::default()
    }
}

fn start(options: &race::Options) -> race::Race {
    let loaded = race::load_sim(options).unwrap_or_else(|e| panic!("{:?}: {e:#}", options.track));
    let view = race::ViewSetup::headless_on(options, &loaded.circuit);
    let mut race = race::Race::start(loaded.setup, view, loaded.modules);
    for _ in 0..=oag_race::COUNTDOWN_TICKS {
        race.tick_sim_only(&PlayerInputs::none());
    }
    race
}

/// A craft's pose over sample `index`, `up` units above it, facing along the road.
fn over(race: &race::Race, index: usize, up: f32) -> (Vec3, Quat, Vec3) {
    let sample = race.core.sim.spline().sample(index).expect("a sample");
    let road_up = -Vec3::from_array(sample.down).normalize_or_zero();
    let ahead = Vec3::from_array(sample.tangent).normalize_or_zero();
    let right = ahead.cross(road_up).normalize_or_zero();
    let turn = Quat::from_mat3(&oag_core::math::Mat3::from_cols(
        right,
        right.cross(-ahead).normalize_or_zero() * -1.0,
        -ahead,
    ));
    (Vec3::from_array(sample.pos) + road_up * up, turn, ahead)
}

/// Seconds until a craft held `up` units over sample `index` is put back, roof down when `rolled`.
fn held(race: &mut race::Race, index: usize, up: f32, rolled: bool) -> (f32, RespawnCause) {
    let (place, turn, ahead) = over(race, index, up);
    let turn = if rolled {
        Quat::from_axis_angle(ahead, std::f32::consts::PI) * turn
    } else {
        turn
    };
    let before = race.core.sim.respawns_of(0);
    race.core.sim.world.ships[0].physics.time_airborne = 0.0;
    for tick in 1..=700 {
        let body = &mut race.core.sim.world.ships[0].physics.body;
        body.position = place;
        body.orientation = turn;
        body.linear_velocity = Vec3::ZERO;
        body.angular_velocity = Vec3::ZERO;
        race.tick_sim_only(&PlayerInputs::none());
        if race.core.sim.respawns_of(0) != before {
            let cause = race.core.sim.last_respawn_cause_of(0).expect("a cause");
            return ((tick as f32 / 6.0).round() / 10.0, cause);
        }
    }
    panic!("never put back in {:.1} s", 700.0 / 60.0);
}

/// Throws the craft off the lip of Altima's big drop and flies it on, for a jump as long as a Turbo's
/// longest there. The time in the air, and the put-backs on the way down.
fn thrown_off_the_drop(race: &mut race::Race) -> (f32, u32) {
    let (place, turn, ahead) = over(race, 3440, 8.0);
    let before = race.core.sim.respawns_of(0);
    let physics = &mut race.core.sim.world.ships[0].physics;
    physics.body.position = place;
    physics.body.orientation = turn;
    physics.body.linear_velocity = ahead * 110.0 + Vec3::Y * 130.0;
    physics.body.angular_velocity = Vec3::ZERO;
    physics.time_airborne = 0.0;
    let mut driver = None;
    let mut pad = Input::new();
    let mut longest = 0.0_f32;
    for _ in 0..900 {
        let wants = race.core.autopilot_wants(0, &mut driver);
        pad.begin_frame(Button::Cross.bit());
        race.tick_sim_only(&PlayerInputs::single(oag_gameplay::InputSnapshot {
            buttons: pad,
            stick_x: wants.steer_x,
            stick_y: 0.0,
            airbrake_left: wants.airbrake_left,
            airbrake_right: wants.airbrake_right,
        }));
        let physics = &race.core.sim.world.ships[0].physics;
        longest = longest.max(physics.time_airborne);
        if physics.grounded > 0.0 && longest > 1.0 {
            break;
        }
    }
    (longest, race.core.sim.respawns_of(0) - before)
}

fn on_the_road(race: &race::Race) -> bool {
    let at = race.core.sim.world.ships[0].physics.body.position;
    let down = Ray {
        origin: at,
        direction: Vec3::NEG_Y,
        length: 30.0,
    };
    race.core
        .sim
        .collision()
        .raycast(down, None, false)
        .is_some()
}

fn the_circuit_decides(title: &str, altima: &str, hd: &str, native: &str) {
    let Some(source) = source(title) else {
        return;
    };
    let air = RespawnCause::Airborne;
    for team in ["Feisar", native] {
        let name = format!("{title} {team}");
        let mut race = start(&options(&source, altima, team));
        let (longest, put_back) = thrown_off_the_drop(&mut race);
        println!("{name}: {longest:.2} s in the air, put back {put_back}");
        assert!(longest > 4.3, "{name}: {longest} s is no long jump");
        assert_eq!(
            put_back,
            0,
            "{name}: put back on its way down {:?}",
            race.core.sim.last_respawn_cause_of(0)
        );
        assert!(on_the_road(&race), "{name}: came down beside the road");
        assert_eq!(held(&mut race, 400, 60.0, false), (8.0, air), "{name}");
        assert_eq!(held(&mut race, 400, 60.0, true), (2.0, air), "{name} over");
        assert_eq!(
            held(&mut race, 400, 260.0, false),
            (2.0, RespawnCause::Distance),
            "{name} far"
        );

        let mut race = start(&options(&source, hd, team));
        assert_eq!(held(&mut race, 400, 60.0, false), (4.0, air), "{name} HD");
        assert_eq!(held(&mut race, 400, 60.0, true), (4.0, air), "{name} HD");
        assert_eq!(
            held(&mut race, 400, 330.0, false),
            (0.7, RespawnCause::Distance),
            "{name} HD far"
        );
    }
}

#[test]
#[ignore = "needs a disc image; see the module docs"]
fn the_circuit_decides_in_2048() {
    the_circuit_decides(
        "2048",
        r"Data\art\published\environments\altima\track.vex",
        r"Data\art\published\DLC1\environments\Vineta_K\track.vex",
        r"Feisar2048\3",
    );
}

#[test]
#[ignore = "needs a disc image; see the module docs"]
fn the_circuit_decides_in_omega() {
    the_circuit_decides(
        "omega",
        r"Data\environments2048\altima\track.vex",
        r"Data\environments\tech_de_ra\track.vex",
        r"Feisar2048\3",
    );
}

/// Every circuit the two games ship, by the clocks of its era: 2048's ten give 2048's, all the
/// others, the HD and Fury packs' in 2048 among them, HD's.
#[test]
#[ignore = "needs a disc image; see the module docs"]
fn every_circuit_has_the_clocks_of_its_era() {
    use oag_title::recovery::ResetClocks;
    const OWN: [&str; 10] = [
        "altima",
        "arena",
        "bridge",
        "cathedral",
        "mall",
        "park",
        "sol",
        "square",
        "subway",
        "tower",
    ];
    for (name, title) in [("2048", &oag_2048::TITLE), ("omega", &oag_omega::TITLE)] {
        let Some(source) = source(name) else {
            continue;
        };
        let (mut own, mut hd) = (0, 0);
        for (id, entry) in crate::air_time_sweep::circuits(&source) {
            let is_own = OWN.contains(&id.to_ascii_lowercase().as_str());
            let expected = if is_own {
                own += 1;
                ResetClocks::OWN_2048
            } else {
                hd += 1;
                ResetClocks::HD_EVENTS
            };
            assert_eq!(
                title.reset_clocks.on(&entry),
                expected,
                "{name} {id} {entry}"
            );
        }
        println!("{name}: {own} of 2048's, {hd} of HD's");
        assert_eq!((own, hd), (10, 28), "{name}");
    }
}
