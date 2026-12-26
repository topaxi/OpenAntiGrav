//! Omega's craft on the starting grid, against the native port's.
//!
//! The original puts every craft back on its slot after each step until the green light, free
//! only along its own up axis (`docs/ghidra/functions/ps4-omega-eu/grid-hold.md`).
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --run-ignored all \
//!     -E 'test(/^omega_grid_ground_truth::/)'
//! ```

use oag_core::math::Vec3;
use oag_gameplay::{MAX_SHIPS, PlayerInputs};
use oag_race::Mode;
use oag_raceplay::{Options, Race, ViewSetup};

fn started(track: &str, mode: Mode) -> Option<Race> {
    let source = oag_testdata::exact("data/extracted/ps4")?;
    let loaded = oag_raceplay::load_sim(&Options {
        source: source.display().to_string(),
        class: "Venom".to_string(),
        track: Some(track.to_string()),
        mode,
        seed: Some(1),
        ribbon: true,
        ..Options::default()
    })
    .unwrap_or_else(|e| panic!("loading {track}: {e:#}"));
    Some(Race::start(
        loaded.setup,
        ViewSetup::headless(),
        loaded.modules,
    ))
}

fn poses(race: &Race) -> [(Vec3, Vec3, Vec3); MAX_SHIPS] {
    std::array::from_fn(|slot| {
        let body = &race.core.sim.world.ships[slot].physics.body;
        (body.position, body.forward(), body.up())
    })
}

/// Tech De Ra's grid is banked 1.7 degrees and Talon's Junction's is steeper: without the hold
/// the craft yaw by 1.6 and 0.7 degrees and slide down the bank through the countdown. Without
/// the still stick the computer-flown craft steer against a heading they cannot change.
#[test]
#[ignore = "needs the decrypted Omega packages in data/extracted/ps4/"]
fn a_waiting_craft_stays_on_its_slot_until_the_green_light() {
    let tech_de_ra = r"Data\Environments\tech_de_ra\track.vex";
    let talons = r"Data\Environments\talons_junction\track.vex";
    // Zone Battle's hulls and hover are the Zone craft's.
    for (track, mode) in [
        (tech_de_ra, Mode::SingleRace),
        (talons, Mode::SingleRace),
        (tech_de_ra, Mode::ZoneBattle),
    ] {
        let Some(mut race) = started(track, mode) else {
            return;
        };
        // The player's craft flown by the driver too, which steers hardest of the eight.
        race.core.sim.set_autopilot(true);
        let placed = poses(&race);
        loop {
            race.tick_sim_only(&PlayerInputs::none());
            if !race.core.sim.world.ships[0].physics.on_grid {
                break;
            }
            for (slot, (now, then)) in poses(&race).iter().zip(&placed).enumerate() {
                let off = now.0 - then.0;
                let across = (off - now.2 * off.dot(now.2)).length();
                let turned = now.1.cross(then.1).dot(now.2).abs().asin().to_degrees();
                assert!(
                    across < 1e-3 && turned < 0.01,
                    "{track} {mode:?} tick {} slot {slot}: {across} off its slot, {turned} degrees round",
                    race.core.sim.world.tick
                );
            }
            // The original's eight wait at under 0.003 rad/s about their up axis.
            for (slot, ship) in race.core.sim.world.ships.iter().enumerate() {
                let turning = ship.physics.body.angular_velocity.y.abs();
                assert!(
                    turning < 0.01,
                    "{track} {mode:?} slot {slot}: waits with a turn of {turning} rad/s in hand"
                );
            }
        }
        assert!(race.core.sim.world.tick > 200, "{track}: no countdown ran");
    }
}
