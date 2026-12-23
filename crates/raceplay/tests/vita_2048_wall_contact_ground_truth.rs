//! Wipeout 2048's wall contact against the original's, one 30 Hz frame at a time
//! (`docs/ghidra/functions/vita-2048-eu-v104/wall-contacts.md`, "One step against the original").
//!
//! Six frames of `scripts/vita-2048-wall-contacts.py` captures on Vita3K: the Queens Mall time trial
//! (`2048 - Event 3-1`), Pilot Assist off, the throttle held. Each row's body is stepped once by the
//! frame's own `dt` and has to land where the original did.

use oag_core::math::{Mat3, Quat, Vec3};
use oag_gameplay::PlayerInputs;
use oag_raceplay as race;

/// The frame's steering and `dt`, then the body before it (velocity, rate, the right, up and forward
/// rows, position), then the original's velocity and position after it.
const FRAMES: [[f32; 26]; 6] = [
    [
        -0.242_350_77,
        0.030_731_201,
        0.010_210_025,
        -14.138_603,
        -131.330_4,
        -0.005_742_862_4,
        0.027_017_267,
        0.078_902_856,
        -0.999_868_7,
        -0.016_131_792,
        0.001_569_922_9,
        -0.016_207_483,
        0.994_360_1,
        -0.104_811_15,
        0.000_129_722_84,
        -0.104_822_82,
        -0.994_490_9,
        811.107_67,
        139.864_07,
        38.699_5,
        0.011_331_171,
        -14.254_293,
        -134.491_56,
        811.108,
        139.429_58,
        34.663_56,
    ],
    [
        0.0,
        0.034_301_758,
        1.607_389_9,
        -42.531_948,
        -105.476_06,
        -0.193_530_34,
        0.021_715_201,
        0.058_725_335,
        -0.999_802_3,
        -0.018_472_102,
        -0.007_372_178_6,
        -0.014_223_887,
        0.923_171_4,
        -0.384_125_5,
        0.013_901_387,
        -0.383_944_63,
        -0.923_251_45,
        804.815_3,
        200.772_8,
        274.356_32,
        1.556_798_7,
        -43.755_905,
        -104.727_104,
        804.845,
        199.313_87,
        270.737_98,
    ],
    [
        -0.0,
        0.033_798_218,
        -0.029_569_566,
        2.414_831_9,
        -150.107_59,
        0.034_076_236,
        -0.030_229_928,
        -0.064_142_264,
        -0.999_773_7,
        -0.013_020_040_5,
        -0.016_823_398,
        -0.013_167_209,
        0.999_875_8,
        0.008_666_896,
        0.016_708_463,
        0.008_886_453,
        -0.999_820_9,
        811.158_26,
        121.332_19,
        -448.496_86,
        -2.672_196_4,
        2.132_259_6,
        -147.266_88,
        811.101_8,
        121.413_81,
        -453.569,
    ],
    [
        -0.0,
        0.033_279_42,
        -113.933_426,
        -52.071_823,
        -1.310_559_6,
        -0.040_845_778,
        0.006_748_363,
        -0.026_986_117,
        -0.023_977_917,
        -0.023_870_349,
        0.999_427_56,
        -0.407_084_64,
        0.913_311,
        0.012_046_907,
        -0.913_075_7,
        -0.406_562_75,
        -0.031_616_546,
        118.154_015,
        35.256_737,
        -798.865_5,
        -113.385_33,
        -51.277_985,
        -0.289_819_6,
        114.362_37,
        33.523_815,
        -798.840_64,
    ],
    [
        -0.0,
        0.032_257_08,
        1.909_061_7,
        -6.457_915,
        -108.511_81,
        0.020_212_535,
        -0.030_207_193,
        -0.007_010_476,
        -0.998_647_2,
        -0.017_750_263,
        -0.048_876_77,
        -0.014_540_966,
        0.997_763,
        -0.065_251_075,
        0.049_925_648,
        -0.064_452_08,
        -0.996_671_2,
        810.860_8,
        122.649_61,
        -175.776_7,
        0.449_985_74,
        -6.352_288,
        -108.171_93,
        810.843_9,
        122.441_3,
        -179.276_95,
    ],
    [
        -0.499_040_16,
        0.032_775_88,
        -89.693_15,
        -34.264_835,
        -2.600_130_8,
        -0.052_986_044,
        -0.206_974_12,
        0.049_931_414,
        -0.048_374_31,
        -0.044_167_54,
        0.997_852_3,
        -0.393_831_2,
        0.918_929_4,
        0.021_581_892,
        -0.917_909,
        -0.391_941_34,
        -0.061_847_128,
        183.720_17,
        64.096_29,
        -798.721_3,
        -89.698_77,
        -34.776_478,
        -1.190_107_3,
        180.780_4,
        62.973_232,
        -798.682_07,
    ],
];

fn v3(row: &[f32], at: usize) -> Vec3 {
    Vec3::new(row[at], row[at + 1], row[at + 2])
}

#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn one_frame_into_a_wall_lands_where_the_original_does() {
    let source = oag_testdata::repo_root().join("data/extracted/vita/PCSF00007");
    if !source.is_dir() {
        return;
    }
    let loaded = race::load_event(
        &race::Options {
            source: source.display().to_string(),
            ..race::Options::default()
        },
        "2048 - Event 3-1",
    )
    .expect("loading the event");
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    race.tick(&PlayerInputs::none());
    let mut template = race.core.sim.world.ships[0].physics;
    template.hover_cap = None;
    template.on_grid = false;
    for (index, row) in FRAMES.iter().enumerate() {
        let (rate, forward) = (v3(row, 5), v3(row, 14));
        let up = v3(row, 11).normalize();
        let back = (-forward - up * (-forward).dot(up)).normalize();
        let mut state = template;
        state.body.position = v3(row, 17);
        state.body.orientation =
            Quat::from_mat3(&Mat3::from_cols(up.cross(back), up, back)).normalize();
        state.body.linear_velocity = v3(row, 2);
        // The stored rate is `-R^T omega` on the rows `up x forward`, `up`, `forward`.
        state.body.angular_velocity =
            -(up.cross(forward) * rate.x + up * rate.y + forward * rate.z);
        state.grounded = 1.0;
        state.grounded_prev = 1.0;
        state.thrust = 100.0;
        let controls = oag_physics::ShipControls {
            steer_x: row[0],
            thrust: 1.0,
            ..Default::default()
        };
        let sim = &race.core.sim;
        let evaluated = oag_physics::step(
            &mut state,
            &controls,
            &sim.world.ships[0].handling,
            &sim.step_environment(),
            sim.collision(),
            row[1],
        );
        let velocity = state.body.linear_velocity - v3(row, 20);
        let position = state.body.position - v3(row, 23);
        println!(
            "{index}: off by {:.4} units/s, {:.5} units",
            velocity.length(),
            position.length()
        );
        assert!(evaluated.wall.contacts > 0, "row {index}");
        assert!(velocity.length() < 0.05, "row {index}: {velocity:?}");
        assert!(position.length() < 0.05, "row {index}: {position:?}");
    }
}
