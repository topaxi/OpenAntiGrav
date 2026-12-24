//! Without the `view` feature an opponent's fire still queues the viewer's incoming-weapon
//! warning, for a port to take (`Race::take_incoming_raises`). Under `view` the HUD takes the
//! queue inside the tick, and `incoming_warnings_ground_truth` covers what it lights.
//! `#[ignore]`d: needs the disc image.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --no-default-features --features hud \
//!     --test incoming_queue --run-ignored all
//! ```
#![cfg(not(feature = "view"))]

use oag_gameplay::PlayerInputs;
use oag_hud::incoming::{Icon, Look};
use oag_raceplay::{Options, Race};
use oag_tables::weapons::Weapon;

#[test]
#[ignore = "needs the disc image"]
fn an_opponents_mine_ahead_is_queued_for_the_viewer() {
    let Some(source) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
        return;
    };
    let options = Options {
        source: source.display().to_string(),
        mode: oag_race::Mode::SingleRace,
        track: Some(r"Data\Environments\16_Track\track.vex".to_string()),
        opponents: true,
        no_overrides: true,
        seed: Some(1),
        ..Options::default()
    };
    let loaded = oag_raceplay::load_sim(&options).expect("loading");
    let view = oag_raceplay::ViewSetup::headless_on(&options, &loaded.circuit);
    let mut race = Race::start(loaded.setup, view, loaded.modules);
    let player = race.core.player_slot();
    let mut raised = 0;
    for _ in 0..3_600 {
        let ships = &mut race.core.sim.world.ships;
        for (slot, ship) in ships.iter_mut().enumerate() {
            if slot != player && ship.pickup.weapon.is_none() {
                ship.pickup.weapon = Some(Weapon::Mine);
            }
        }
        race.tick(&PlayerInputs::none());
        let looks = race.take_incoming_raises();
        assert!(looks.iter().all(|look| *look == Look::Title(Icon::Mine)));
        raised += looks.len();
    }
    assert!(raised > 0, "no opponent ahead ever raised the Mine warning");
}
