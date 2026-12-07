//! Flies the site's race on the generated figure-eight with no disc and prints, every
//! `EVERY` ticks, where each craft is: spline sample, height above it along `-down`,
//! mag-lock blend, speed, grounded, laps.
//!
//! ```sh
//! cargo run -p oag-raceplay --no-default-features --example infinity_ladder -- 3600 10
//! ```

use oag_gameplay::PlayerInputs;
use oag_raceplay::{Spline, ViewSetup, site};

fn main() {
    let mut args = std::env::args().skip(1);
    let ticks: u64 = args.next().and_then(|a| a.parse().ok()).unwrap_or(3600);
    let every: u64 = args.next().and_then(|a| a.parse().ok()).unwrap_or(10);
    let track = oag_trackfile::infinity::track();
    let on_loop: Vec<bool> = track.ai.paths[0]
        .points
        .iter()
        .map(|p| p.tangent[1].abs() > 0.3 || p.down[1] > -0.9)
        .collect();
    let spline = Spline::from_track(&track.ai);
    let mut race = site::start(
        site::setup(track, site::handling(), 7),
        ViewSetup::headless(),
    );
    let thrust = args.next().is_some_and(|a| a == "thrust");
    if thrust {
        race.core.sim.set_autopilot(false);
        race.core.sim.world.controllers[0] = oag_gameplay::Controller::Local;
    }
    let mut held = oag_gameplay::input::Input::new();
    let n = race.core.sim.world.ship_count as usize;
    if std::env::var_os("PLAN").is_some() {
        let line = race.core.sim.racing_line().clone();
        let (plan, report) = race.core.sim.build_speed_plan(1);
        println!("plan report: {report:?}");
        for i in (0..line.len()).step_by(20) {
            println!(
                "line {i:>5} p {:?} curv {:.5} ceil {:.1}",
                line.point(i),
                line.curvature(i, 40.0),
                plan.ceiling(i)
            );
        }
        return;
    }
    println!("craft {n}, spline samples {}", spline.len());
    for tick in 0..ticks {
        let mut inputs = PlayerInputs::none();
        if thrust {
            held.begin_frame(oag_gameplay::input::Button::Cross.bit());
            inputs.set(
                0,
                oag_gameplay::InputSnapshot {
                    buttons: held,
                    ..oag_gameplay::InputSnapshot::default()
                },
            );
        }
        race.tick(&inputs);
        race.core.sim.drain_cues();
        race.core.sim.drain_mod_sounds();
        if tick % every != 0 {
            continue;
        }
        let mut line = format!("t{tick:>5}");
        for slot in 0..n {
            let ship = &race.core.sim.world.ships[slot];
            let s = &ship.physics;
            let pos = s.body.position;
            let speed = s.body.linear_velocity.length();
            let (index, height, fwd) =
                spline
                    .nearest(pos)
                    .map_or((usize::MAX, f32::NAN, f32::NAN), |(i, sample, _)| {
                        let t = Spline::track_sample(sample);
                        let down = t.down.normalize_or_zero();
                        (
                            i,
                            -(pos - oag_core::math::Vec3::from(sample.pos)).dot(down),
                            (pos - oag_core::math::Vec3::from(sample.pos))
                                .dot(oag_core::math::Vec3::from(sample.lateral)),
                        )
                    });
            let laps = race.core.sim.world.race[slot].laps_completed();
            let mark = if index < spline.len()
                && on_loop
                    .get(index * on_loop.len() / spline.len())
                    .copied()
                    .unwrap_or(false)
            {
                "L"
            } else {
                " "
            };
            line.push_str(&format!(
                " | {slot}:{mark} i{index:>5} h{height:>7.1} b{:.1} v{speed:>6.1} g{:.1} lap{laps} y{:>6.0} T{:.0} S{:.2} W{} X{fwd:.1}",
                s.mag_lock_blend, s.grounded, pos.y, s.thrust, s.steer, u8::from(s.wall_contact_prev)
            ));
        }
        println!("{line}");
    }
}
