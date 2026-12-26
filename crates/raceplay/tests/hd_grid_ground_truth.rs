//! Where Wipeout HD puts a craft on its grid, against the running original.
//!
//! The originals are the comparison pairs' Time Trials (RPCS3, 14 s in, nothing pressed since
//! the grid): the craft stands on slot 1. On a level start straight it has not slid, so its
//! position is the slot's; the height is the hover's by then and is not compared
//! (`docs/ghidra/functions/ps4-omega-eu/grid-layout.md`, "The other titles").
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --run-ignored all \
//!     -E 'test(/^hd_grid_ground_truth::/)'
//! ```

use oag_core::math::Vec3;
use oag_race::Mode;
use oag_raceplay::{Options, Race, ViewSetup};

/// Moa Therma is flat both ways. Chenghou Project, Metropia and Ubermall slope along the road
/// alone, so their craft slid up to 0.23 units along it and kept their line and their heading.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_time_trial_stands_on_the_originals_first_slot() {
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    for (circuit, at, nose, slid) in [
        ("03_Track", [-404.333, -11.551], [-0.00294, -0.99999], 0.003),
        (
            "04_Chenghou_Project",
            [-301.529, 454.940],
            [-0.76286, -0.64656],
            0.16,
        ),
        ("02_Track", [394.684, 192.429], [-0.99973, 0.02286], 0.23),
        (
            "05_Ubermall",
            [193.840, -231.572],
            [0.99994, -0.01071],
            0.14,
        ),
    ] {
        let loaded = oag_raceplay::load_sim(&Options {
            source: image.display().to_string(),
            mode: Mode::TimeTrial,
            track: Some(format!(r"Data\Environments\{circuit}\track.vex")),
            seed: Some(1),
            ribbon: true,
            ..Options::default()
        })
        .unwrap_or_else(|e| panic!("loading {circuit}: {e:#}"));
        let race = Race::start(loaded.setup, ViewSetup::headless(), loaded.modules);
        let body = &race.core.sim.world.ships[0].physics.body;
        let flat = |v: Vec3| Vec3::new(v.x, 0.0, v.z);
        let nose = Vec3::new(nose[0], 0.0, nose[1]).normalize();
        let ours = flat(body.forward()).normalize();
        let off = Vec3::new(at[0], 0.0, at[1]) - flat(body.position);
        let aside = off.cross(nose).length();
        let turned = ours.cross(nose).length().asin().to_degrees();
        println!(
            "{circuit}: {:.4} along, {aside:.4} aside, {turned:.4} degrees",
            off.dot(nose)
        );
        assert!(
            off.dot(nose).abs() < slid && aside < 0.007 && turned < 0.07,
            "{circuit}: {} along, {aside} aside, {turned} degrees off the original's",
            off.dot(nose)
        );
    }
}
