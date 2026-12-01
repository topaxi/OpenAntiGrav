//! The pad's mag-strip rumble follows the simulation's magstrip contact on
//! every title that has magstrips, whether or not a visual effect is built for
//! it (`docs/gameplay/rumble.md`, "Wired and unwired").
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this
//! project does not ship.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game --run-ignored all \
//!     -E 'test(/^rumble_magstrip_ground_truth::/)'
//! ```
//!
//! The oracle is the craft's own mag-lock blend: contact begins on the first
//! tick it leaves zero, and ends on the first tick it falls. The pad's enter
//! and exit voices must start on those ticks, and not before.

use oag_gameplay::PlayerInputs;
use oag_input::rumble::{MotorOutput, Motors};
use oag_physics::collide::Surface;
use oag_raceplay as race;
use oag_title::rumble::Rumble;

/// Long enough for an autopiloted craft to reach a strip and leave it.
const TICKS: u64 = 5600;

/// `tower` has the most surface-3 triangles of any 2048 base-package circuit;
/// Altima, the default, has none.
const TOWER: &str = r"Data\art\published\environments\tower\track.vex";

#[derive(Default)]
struct Pad {
    ran: bool,
}

impl MotorOutput for Pad {
    fn set(&mut self, _seat: usize, motors: Motors) {
        self.ran |= motors.large > 0;
    }
    fn silence(&mut self) {}
}

fn load(image: &std::path::Path, track: Option<&str>) -> race::Race {
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        track: track.map(str::to_string),
        ..race::Options::default()
    })
    .expect("loading the race");
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    race.core.sim.set_autopilot(true);
    race
}

fn count(rumbler: &oag_game::rumble::Rumbler, name: &str) -> u32 {
    rumbler
        .fired()
        .iter()
        .find(|(n, _)| *n == name)
        .map_or(0, |(_, c)| *c)
}

/// Flies the player until it has entered and left one strip, checking the pad's
/// voices against the craft's mag-lock blend on every tick on the way.
fn the_pad_follows_the_strip(image: &std::path::Path, track: Option<&str>, original: Rumble) {
    let mut race = load(image, track);
    let mut rumbler = oag_game::rumble::Rumbler::new(&race, "ps4", original)
        .expect("a pattern library and a person flying");
    let mut pad = Pad::default();
    let mut previous = 0.0;
    let (mut entered, mut left) = (None, None);
    for tick in 0..TICKS {
        race.tick(&PlayerInputs::none());
        rumbler.tick(&race, false, &mut pad);
        race.core.sim.drain_cues();
        let blend = race.core.sim.world.ships[0].physics.mag_lock_blend;
        if entered.is_none() && blend > 0.0 {
            entered = Some(tick);
        }
        if entered.is_some() && left.is_none() && blend < previous {
            left = Some(tick);
        }
        previous = blend;
        assert_eq!(
            count(&rumbler, "enter_mag_rumble"),
            u32::from(entered.is_some()),
            "tick {tick}: enter starts with the contact, not before (blend {blend})"
        );
        assert_eq!(
            count(&rumbler, "travel_mag_rumble"),
            u32::from(entered.is_some()),
            "tick {tick}: travel is held from the contact"
        );
        assert_eq!(
            count(&rumbler, "exit_mag_rumble"),
            u32::from(left.is_some()),
            "tick {tick}: exit starts as the contact ends (blend {blend})"
        );
        if left.is_some() {
            break;
        }
    }
    println!("contact began at {entered:?}, ended at {left:?}");
    assert!(entered.is_some(), "the player never reached a magstrip");
    assert!(left.is_some(), "the player never left the magstrip");
    assert!(pad.ran, "a motor ran");
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn pulse_psp_rumbles_on_talons_junctions_magstrip() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    the_pad_follows_the_strip(&image, None, oag_pulse::TITLE.rumble);
}

#[test]
#[ignore = "needs data/images/pulse-ps2-eu.chd"]
fn pulse_ps2_rumbles_on_talons_junctions_magstrip() {
    let Some(image) = oag_testdata::image("pulse-ps2-eu.chd") else {
        return;
    };
    the_pad_follows_the_strip(&image, None, oag_pulse::TITLE.rumble);
}

#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita"]
fn the_2048_pad_rumbles_on_towers_magstrip() {
    let Some(image) = oag_testdata::exact("data/extracted/vita/PCSF00007") else {
        return;
    };
    the_pad_follows_the_strip(&image, Some(TOWER), oag_2048::TITLE.rumble);
}

/// Omega ships 2048's tower under its own `environments2048` directory.
#[test]
#[ignore = "needs the extracted PS4 packages in data/extracted/ps4"]
fn the_omega_pad_rumbles_on_towers_magstrip() {
    let Some(image) = oag_testdata::exact("data/extracted/ps4") else {
        return;
    };
    the_pad_follows_the_strip(
        &image,
        Some(r"Data\Environments2048\tower\track.vex"),
        oag_omega::TITLE.rumble,
    );
}

/// Pure authors no magstrip collision, so its probe never hits and the pad
/// never plays the strip's patterns.
#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn pure_has_no_magstrip_and_never_rumbles_for_one() {
    let Some(image) = oag_testdata::image("pure-psp-eu.chd") else {
        return;
    };
    let mut race = load(&image, None);
    assert!(
        race.core
            .sim
            .collision()
            .colliders()
            .iter()
            .all(|c| c.surface() != Surface::MagFloor),
        "Pure authors no Mag Floor Collision"
    );
    let mut rumbler = oag_game::rumble::Rumbler::new(&race, "ps4", oag_pure::TITLE.rumble)
        .expect("a pattern library and a person flying");
    let mut pad = Pad::default();
    for tick in 0..1800 {
        race.tick(&PlayerInputs::none());
        rumbler.tick(&race, false, &mut pad);
        race.core.sim.drain_cues();
        assert!(!race.core.sim.on_magstrip(0), "tick {tick}");
    }
    assert_eq!(count(&rumbler, "enter_mag_rumble"), 0);
    assert_eq!(count(&rumbler, "travel_mag_rumble"), 0);
}
