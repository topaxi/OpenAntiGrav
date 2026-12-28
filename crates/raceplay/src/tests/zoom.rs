//! HD's zoom-streak ring on the race's side: the player's own speed pad fires the
//! boost pulse, nobody else's does, and a title with no ring has none.

use super::*;
use oag_gameplay::PlayerInputs;

/// [`race_with_a_grid`]'s pad fixture with HD's ring switched on or off.
fn grid_on_a_speed_pad(ring: bool) -> Race {
    grid_on_a_pad_with(ring, false)
}

/// The same fixture with the ring HD's own (`borrowed` false) or borrowed by a
/// title that draws none (`borrowed` true), as `load` sets `ViewSetup::zoom_borrowed`.
fn grid_on_a_pad_with(ring: bool, borrowed: bool) -> Race {
    let mut handling = hulled_handling();
    handling.speedup_pads = oag_physics::params::SpeedupPads {
        amount: 37.0,
        time: 0.5,
    };
    let mut setup = setup(handling);
    let mut view = crate::tests::fixture_view();
    setup.mode = Mode::SingleRace;
    setup.speedup_pads = enveloping_pad();
    view.zoom_ring = ring.then_some(&oag_hd::race::ZOOM_RING);
    view.zoom_borrowed = ring && borrowed;
    setup.start_position = Some(oag_vex::track::StartPosition {
        position: [0.0, 0.0, 0.0],
        left: [0.0, 0.0, -1.0],
        up: [0.0, 1.0, 0.0],
        forward: [1.0, 0.0, 0.0],
    });
    Race::start(setup, view, crate::extensions::Prepared::default())
}

/// The pad every craft crosses fires the *player's* pulse, which then runs the
/// original's law: a ramp to 1 inside a fifth of a second, a hold, and over by
/// 1.3 s - stepped by ticks, so the frame carries a tick count that moves.
#[test]
fn the_players_speed_pad_runs_the_boost_pulse() {
    let mut race = grid_on_a_speed_pad(true);
    assert_eq!(
        race.hd_zoom_frame().map(|f| f.boost),
        Some(0.0),
        "quiet at the start"
    );
    let mut peak = 0.0_f32;
    let mut at_peak = 0;
    for tick in 0..90 {
        race.tick(&PlayerInputs::none());
        let boost = race.hd_zoom_frame().expect("a ring").boost;
        if boost > peak {
            peak = boost;
            at_peak = tick;
        }
    }
    assert!((peak - 1.0).abs() < 1e-6, "the pulse peaked at {peak}");
    assert!(at_peak < 20, "the ramp took {at_peak} ticks");
    let frame = race.hd_zoom_frame().expect("a ring");
    assert_eq!(frame.boost, 0.0, "1.5 s later the pulse is over");
    assert!(
        frame.tick >= 90,
        "the frame names the tick it was stepped for"
    );
}

/// A title with no ring has no pulse to read and nothing to fire.
#[test]
fn a_title_without_the_ring_has_no_pulse() {
    let mut race = grid_on_a_speed_pad(false);
    for _ in 0..10 {
        race.tick(&PlayerInputs::none());
    }
    assert_eq!(race.hd_zoom_frame(), None);
}

/// `graphics.boost_zoom` off: a Pulse-shaped race (no ring of its own, nothing
/// borrowed) fires nothing on a speed pad and offers the scene's host pass nothing
/// to build.
#[test]
fn a_title_with_the_setting_off_draws_no_borrowed_ring() {
    let mut race = grid_on_a_pad_with(false, false);
    for _ in 0..30 {
        race.tick(&PlayerInputs::none());
    }
    assert_eq!(race.hd_zoom_frame(), None);
    assert_eq!(race.borrowed_zoom_tuning(), None);
}

/// `graphics.boost_zoom` on: the same race borrows HD's numbers, the player's speed
/// pad raises `E`, and the scene's host pass is handed that tuning (HD's own ring,
/// drawn in its bloom chain, is not).
#[test]
fn a_borrowed_ring_fires_on_the_players_speed_pad() {
    let mut race = grid_on_a_pad_with(true, true);
    let mut peak = 0.0_f32;
    for _ in 0..30 {
        race.tick(&PlayerInputs::none());
        peak = peak.max(race.hd_zoom_frame().expect("a ring").boost);
    }
    assert!(peak > 0.9, "the pad raised E to {peak}");
    assert_eq!(
        race.borrowed_zoom_tuning(),
        Some(super::super::zoom::tuning(&oag_hd::race::ZOOM_RING)),
    );
    let own = grid_on_a_pad_with(true, false);
    assert_eq!(
        own.borrowed_zoom_tuning(),
        None,
        "HD's own ring is not borrowed"
    );
}

/// Which titles may borrow the ring is title data: Pulse and Pure, no one else.
#[test]
fn only_pulse_and_pure_offer_the_borrowed_ring() {
    assert!(oag_pulse::TITLE.race.borrows_zoom_ring);
    assert!(oag_pure::TITLE.race.borrows_zoom_ring);
    assert!(!oag_hd::TITLE.race.borrows_zoom_ring);
    assert!(
        oag_hd::TITLE.race.zoom_ring.is_some(),
        "HD has a ring of its own"
    );
}

/// Photo mode's speed blur is the ring held at the row's value, whatever the title's own ring:
/// the frame is the mode's (the boost only), HD's chain and the scene's host both read it, and a
/// title with no ring and no setting borrows HD's for the length of the mode.
#[test]
fn the_photo_modes_speed_blur_holds_the_ring_at_the_rows_value_on_any_title() {
    use crate::photo::effects::Row;
    for (ring, borrowed) in [(true, false), (true, true), (false, false)] {
        let mut race = grid_on_a_pad_with(ring, borrowed);
        assert!(race.photo_begin(false, false, Some(&oag_hd::race::ZOOM_RING)));
        let own = race.hd_zoom_frame().map(|frame| frame.boost);
        assert!(
            own.is_none_or(|boost| boost == 0.0),
            "no speed blur, no streak"
        );
        race.photo_effects(|effects| {
            effects.select(Row::SpeedBlur);
            effects.adjust(10);
        });
        let frame = race.hd_zoom_frame().expect("the mode's frame");
        assert!(
            (frame.boost - 0.5).abs() < 1e-6 && frame.damage == 0.0,
            "{frame:?}"
        );
        assert!(
            race.borrowed_zoom_tuning().is_some(),
            "the scene's host draws it unless HD's own chain does (ring {ring}, borrowed {borrowed})"
        );
        race.photo_end();
        assert_ne!(
            race.hd_zoom_frame().map(|frame| frame.boost),
            Some(0.5),
            "leaving takes the streak with it"
        );
        assert_eq!(race.borrowed_zoom_tuning().is_some(), ring && borrowed);
    }
}

/// Which camera has the picture on a grid pad.
#[derive(Clone, Copy, PartialEq)]
enum Watched {
    /// The chase camera.
    Chase,
    /// The spectator director from the first tick, as an attract demo's.
    DemoDirector,
    /// The after-race director: the player's craft has crossed the line and the world runs on.
    AfterRaceDirector,
}

/// The pad's zoom, the ring and the field-of-view kick, run for `ticks` on a grid pad: its peaks.
fn zoom_peaks_on_a_pad(watched: Watched, ticks: u32) -> (f32, f32) {
    use crate::finish_camera::{FinishCamera, SPECTATOR_SEED};
    let mut race = grid_on_a_pad_with(true, true);
    race.set_boost_fov_kick(oag_display::display::BoostFovKick::DEFAULT);
    if watched != Watched::Chase {
        let station = oag_mesh::camera::destroy::Station {
            eye: Vec3::new(400.0, 30.0, 0.0),
            aim: Vec3::new(10.0, 0.0, 0.0),
        };
        race.view.rig.director = Some(Box::new(FinishCamera::new(
            vec![station],
            0.5,
            SPECTATOR_SEED,
        )));
    }
    match watched {
        Watched::Chase => {}
        Watched::DemoDirector => race.view.spectates_from_start = true,
        Watched::AfterRaceDirector => {
            race.core.sim.world.ships[0].standing.finish_tick = Some(0);
            race.core.sim.world.race[0].finished = true;
            assert!(
                race.core.runs_on_after_the_end(),
                "the world runs on after the line"
            );
            // The director starts a second after the flag; the grid pad's own boost, under the
            // chase camera until then, runs out before the pad is crossed again below.
            for _ in 0..200 {
                race.tick(&PlayerInputs::none());
            }
            assert_eq!(
                race.view.rig.boost_kick, 0.0,
                "the first pad's kick has closed"
            );
            assert_eq!(race.hd_zoom_frame().expect("a ring").boost, 0.0);
        }
    }
    let (mut ring, mut kick) = (0.0_f32, 0.0_f32);
    for _ in 0..ticks {
        if watched == Watched::AfterRaceDirector {
            race.core.sim.world.ships[0].physics.pad_timer = 0.5;
            crate::stage::stage!(race).fire_zoom_boost(&race.core, 0);
        }
        race.tick(&PlayerInputs::none());
        ring = ring.max(race.hd_zoom_frame().expect("a ring").boost);
        kick = kick.max(race.view.rig.boost_kick);
    }
    if watched != Watched::Chase {
        assert!(
            race.spectator_mode().is_some(),
            "the director has the picture"
        );
    }
    (ring, kick)
}

/// A speed pad zooms only a craft's own view: under the chase camera the ring and the kick open,
/// under the spectator director's station they stay shut, pad and all.
#[test]
fn the_pads_zoom_shows_in_a_craft_camera_and_not_a_station_camera() {
    let (ring, kick) = zoom_peaks_on_a_pad(Watched::Chase, 30);
    assert!(
        ring > 0.9,
        "the ring opened to {ring} under the chase camera"
    );
    assert!(
        kick > 0.1,
        "the kick opened to {kick} under the chase camera"
    );
    for watched in [Watched::DemoDirector, Watched::AfterRaceDirector] {
        let (ring, kick) = zoom_peaks_on_a_pad(watched, 30);
        assert_eq!(ring, 0.0, "no ring under a station camera");
        assert_eq!(kick, 0.0, "no kick under a station camera");
    }
}
