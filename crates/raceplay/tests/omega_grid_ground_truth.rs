//! Omega's craft on the starting grid, against the native port's.
//!
//! The slots themselves are the original's own walk and drop
//! (`docs/ghidra/functions/ps4-omega-eu/grid-layout.md`).
//!
//! The original puts every craft back on its slot after each step until the green light, free
//! only along its own up axis (`docs/ghidra/functions/ps4-omega-eu/grid-hold.md`).
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --run-ignored all \
//!     -E 'test(/^omega_grid_ground_truth::/)'
//! ```

use oag_core::math::Vec3;
use oag_gameplay::{InputSnapshot, MAX_SHIPS, PlayerInputs};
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

/// A craft's position and nose.
type Slot = ([f32; 3], [f32; 3]);

/// Each circuit's first and last grid slot, read off the native port of 1.07 in a Single Race
/// (`docs/ghidra/functions/ps4-omega-eu/grid-layout.md`, "Against the original").
const ORIGINAL: [(&str, Slot, Slot); 22] = [
    (
        r"Environments2048\altima",
        ([337.632, 2.066, 114.75], [0.02204, -0.00233, -0.99975]),
        ([355.11, 2.158, 253.473], [0.0164, 0.00188, -0.99986]),
    ),
    (
        r"Environments2048\arena",
        ([1415.6, -24.31, -3489.267], [-0.21523, 0.03192, 0.97604]),
        (
            [1425.502, -24.481, -3628.886],
            [-0.21309, -0.01181, 0.97696],
        ),
    ),
    (
        r"Environments2048\bridge",
        ([3124.024, 13.997, 425.477], [-0.81759, -0.01291, 0.57566]),
        ([3207.126, 14.222, 311.75], [-0.67648, 0.00114, 0.73646]),
    ),
    (
        r"Environments2048\cathedral",
        ([4181.329, -31.344, -258.037], [0.81488, -0.06758, -0.57568]),
        ([4079.47, -27.378, -161.861], [0.81501, -0.00875, -0.57938]),
    ),
    (
        r"Environments2048\mall",
        ([681.465, 260.544, 1261.665], [0.00000, 0.0051, -0.99999]),
        ([661.465, 262.234, 1400.277], [0.00000, 0.00508, -0.99999]),
    ),
    (
        r"Environments2048\park",
        ([532.283, 3.297, -2857.79], [0.26005, -0.00327, 0.96559]),
        ([515.422, 4.395, -2996.612], [0.25842, -0.01991, 0.96583]),
    ),
    (
        r"Environments2048\sol",
        ([374.049, 2715.421, 144.804], [0.99941, 0.02513, 0.02323]),
        ([231.301, 2711.178, 160.662], [0.99469, 0.09924, 0.02721]),
    ),
    (
        r"Environments2048\square",
        ([417.796, 28.743, -1439.001], [-0.00156, -0.00021, -1.00000]),
        ([437.521, 29.118, -1300.356], [0.00024, 0.00001, -1.00000]),
    ),
    (
        r"Environments2048\subway",
        ([196.432, -33.961, -2050.937], [-0.99987, 0.00000, -0.01641]),
        ([334.994, -33.96, -2070.71], [-1.00000, -0.00005, -0.00011]),
    ),
    (
        r"Environments2048\tower",
        ([274.988, 5.682, 1363.53], [0.02347, -0.00466, 0.99971]),
        ([295.866, 8.281, 1223.119], [-0.04344, -0.01851, 0.99888]),
    ),
    (
        r"Environments\01_vineta_k",
        ([38.821, 35.341, -96.721], [-1.00000, 0.00012, 0.00097]),
        ([177.41, 35.106, -116.749], [-0.99994, 0.00343, -0.01002]),
    ),
    (
        r"Environments\15_anulpha_pass",
        ([-980.444, -20.197, -176.992], [-0.99997, 0.00203, 0.00706]),
        ([-841.911, -20.086, -197.304], [-1.00000, 0.00006, 0.00017]),
    ),
    (
        r"Environments\03_moa_therma",
        ([-404.333, 2.2, -11.551], [-0.00307, -0.00000, -1.00000]),
        ([-385.651, 2.204, 127.112], [0.01698, -0.00007, -0.99986]),
    ),
    (
        r"Environments\04_chenghou_project",
        ([-301.414, 25.987, 455.039], [-0.76286, -0.00206, -0.64656]),
        ([-182.662, 25.821, 529.129], [-0.76421, 0.00763, -0.64492]),
    ),
    (
        r"Environments\02_metropia",
        ([394.91, -15.18, 192.429], [-0.99973, -0.0034, 0.02285]),
        ([532.865, -14.72, 169.716], [-0.99983, -0.00324, 0.01827]),
    ),
    (
        r"Environments\10_sebenco_climb",
        ([-67.644, 15.122, 140.131], [0.86511, -0.00167, -0.50158]),
        ([-176.987, 15.239, 226.509], [0.86548, 0.00109, -0.50094]),
    ),
    (
        r"Environments\05_ubermall",
        ([193.704, 138.777, -231.57], [0.99995, -0.00352, -0.0097]),
        ([55.224, 138.594, -211.762], [0.99999, -0.00073, 0.00356]),
    ),
    (
        r"Environments\12_sol_2",
        ([304.613, -5.926, 391.294], [-0.62007, -0.00042, 0.78455]),
        ([374.470, -5.669, 270.053], [-0.61837, -0.00781, 0.78585]),
    ),
    (
        r"Environments\modesto_heights",
        ([-310.148, 196.088, -430.562], [0.00531, -0.00826, -0.99995]),
        ([-290.379, 194.884, -291.917], [0.00179, 0.01713, -0.99985]),
    ),
    (
        r"Environments\amphiseum",
        ([-526.976, 1.684, 106.594], [0.00522, 0.00264, -0.99998]),
        ([-507.039, 1.833, 244.712], [-0.00097, -0.00478, -0.99999]),
    ),
    (
        r"Environments\talons_junction",
        ([6.097, -51.877, -195.922], [0.99999, 0.00368, -0.00251]),
        ([-132.328, -51.398, -175.239], [0.99998, -0.00329, -0.00607]),
    ),
    (
        r"Environments\tech_de_ra",
        ([-58.036, -11.561, 79.895], [-1.00000, -0.00134, 0.00051]),
        ([79.668, -11.813, 59.881], [-0.99999, -0.00437, 0.00044]),
    ),
];

/// The junction under Anulpha Pass's node, Sol's 13 degree bank and Capital Reach's bend each
/// moved a grid by more than this before the walk, the drop and the junction were the
/// original's: 3.1 units, 0.5 units and 27 degrees.
#[test]
#[ignore = "needs the decrypted Omega packages in data/extracted/ps4/"]
fn every_circuit_grids_its_craft_where_the_original_does() {
    for (circuit, front, back) in ORIGINAL {
        let Some(race) = started(&format!(r"Data\{circuit}\track.vex"), Mode::SingleRace) else {
            return;
        };
        let placed = poses(&race);
        // The player flies the last slot from the first place in the field.
        for (name, slot, (position, forward)) in [("front", 1, front), ("back", 0, back)] {
            let (at, nose, _) = placed[slot];
            let off = at.distance(Vec3::from_array(position));
            let turned = nose
                .cross(Vec3::from_array(forward))
                .length()
                .asin()
                .to_degrees();
            // Square's front slot stands under a fork, 0.10 units and 0.27 degrees out.
            let (units, degrees) = if circuit.ends_with("square") && name == "front" {
                (0.12, 0.3)
            } else {
                (0.005, 0.01)
            };
            assert!(
                off < units && turned < degrees,
                "{circuit} {name}: {off} units and {turned} degrees off the original's"
            );
        }
    }
}

/// A stick held over through the countdown turns nothing until the green light, and then does.
#[test]
#[ignore = "needs the decrypted Omega packages in data/extracted/ps4/"]
fn a_stick_held_on_the_grid_is_not_stored_for_the_green_light() {
    let Some(mut race) = started(
        r"Data\Environments\talons_junction\track.vex",
        Mode::SingleRace,
    ) else {
        return;
    };
    let held = PlayerInputs::single(InputSnapshot {
        stick_x: 1.0,
        ..InputSnapshot::default()
    });
    let turning = |race: &Race| {
        let ship = &race.core.sim.world.ships[0];
        (ship.physics.on_grid, ship.physics.body.angular_velocity.y)
    };
    race.tick_sim_only(&held);
    while turning(&race).0 {
        let (_, rate) = turning(&race);
        assert!(rate.abs() < 0.01, "waits with {rate} rad/s in hand");
        race.tick_sim_only(&held);
    }
    for _ in 0..60 {
        race.tick_sim_only(&held);
    }
    let (_, rate) = turning(&race);
    assert!(rate.abs() > 0.5, "the stick is live after GO: {rate}");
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
    let sol = r"Data\Environments2048\sol\track.vex";
    // A 2048-era circuit's craft give back their height and their lean as well.
    for (track, mode, whole_pose) in [
        (tech_de_ra, Mode::SingleRace, false),
        (talons, Mode::SingleRace, false),
        (tech_de_ra, Mode::ZoneBattle, false),
        (sol, Mode::SingleRace, true),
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
            if whole_pose {
                assert_eq!(poses(&race), placed, "{track}: a craft moved in its pose");
            }
            // The original's eight wait at up to 0.014 rad/s on Sol's banked grid. Ours settles at
            // 0.0225 there within a second and stays: a balance, not a turn being stored.
            for (slot, ship) in race.core.sim.world.ships.iter().enumerate() {
                let turning = ship.physics.body.angular_velocity.y.abs();
                assert!(
                    turning < 0.025,
                    "{track} {mode:?} slot {slot}: waits with a turn of {turning} rad/s in hand"
                );
            }
        }
        assert!(race.core.sim.world.tick > 200, "{track}: no countdown ran");
    }
}
