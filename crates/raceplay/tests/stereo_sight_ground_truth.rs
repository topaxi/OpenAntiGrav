//! Stereo 3D's lock-on sights on HD: each eye's reticle sits at the marked craft's depth
//! (`docs/rendering/stereo.md`, "Sights, the race camera and the backdrop, read live").
//!
//! The pair is the doc's, A 0.12 and B 0.040625 at full power, and the depth is the target's in
//! the mono camera, so the law is stated here and not read back from the code under test.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this project does not ship.

use oag_core::math::Vec4;
use oag_gameplay::PlayerInputs;
use oag_raceplay as race;
use oag_raceplay::stereo::{Eye, EyePair, Side};
use oag_tables::weapons::Weapon;

const PAIR: EyePair = EyePair {
    a: 0.12,
    b: 0.040_625,
};
/// The far plane the sights project with; `x`, `y` and `w` do not depend on it.
const FAR: f32 = 10_000.0;

fn a_marked_craft(weapon: Weapon) -> Option<race::Race> {
    let image = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso")?;
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the race");
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    for _ in 0..30 {
        race.tick(&PlayerInputs::none());
    }
    race.core.sim.world.ships[0].pickup.weapon = Some(weapon);
    for _ in 0..90 {
        race.tick(&PlayerInputs::none());
        if race.sight_state() != oag_race::sight::State::Absent {
            break;
        }
    }
    assert_ne!(
        race.sight_state(),
        oag_race::sight::State::Absent,
        "no craft to mark on the grid with a {weapon:?}"
    );
    Some(race)
}

fn check(weapon: Weapon) {
    let Some(race) = a_marked_craft(weapon) else {
        return;
    };
    let target = race
        .core
        .sim
        .lock_target_of(0)
        .expect("a marked craft has a target");
    let mono = race.drawn_sight(0);
    let flat = race.readout_for(0);
    let screen = mono.screen();
    let view = race.view_state().view(&race.core);
    let projection = race.view_state().projection(
        &race.core,
        screen[0] / screen[1],
        FAR,
        oag_display::display::Fov::AUTHORED,
    );
    let at = race.core.sim.world.ships[usize::from(target)]
        .physics
        .body
        .position;
    let w = (projection * view * Vec4::new(at.x, at.y, at.z, 1.0)).w;
    assert!(w > 1.0, "the target is in front of the camera, w {w}");

    let mut centres = [0.0; 2];
    for side in Side::BOTH {
        race.view_state()
            .set_sight_eye(Some(Eye { side, pair: PAIR }));
        let drawn = race.drawn_sight(0);
        let sign = if side == Side::Left { 1.0 } else { -1.0 };
        // View x offset `A` moves the image by `A * m00 / w` in clip units, the projection
        // shift takes `B` back: `e * (A m00 / w - B)` of the half width.
        let want = screen[0] * 0.5 * sign * (PAIR.a * projection.x_axis.x / w - PAIR.b);
        let got = drawn.centre()[0] - mono.centre()[0];
        assert!(
            (got - want).abs() < 0.05,
            "{weapon:?} {side:?}: moved {got} grid units, the law at w {w} says {want}"
        );
        assert!(
            (drawn.centre()[1] - mono.centre()[1]).abs() < 0.05,
            "{weapon:?} {side:?}: the eyes differ only sideways"
        );
        // Everything else the HUD shows stays where it is in both eyes.
        let mut readout = race.readout_for(0);
        readout.sight = flat.sight;
        assert_eq!(readout, flat, "{weapon:?} {side:?}: the flat HUD moved");
        centres[side.index()] = drawn.centre()[0];
    }
    race.view_state().set_sight_eye(None);
    assert_eq!(race.drawn_sight(0).centre(), mono.centre(), "mono again");

    // Behind the screen: uncrossed, and no farther than the far field's 52 px of 1280.
    let disparity = (centres[0] - centres[1]) * 1280.0 / screen[0];
    assert!(
        (-52.1..-20.0).contains(&disparity),
        "{weapon:?}: {disparity} px of 1280 at w {w}"
    );
    println!("{weapon:?}: w {w:.2}, sight disparity {disparity:.2} px of 1280");
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn hd_missile_sight_sits_at_its_targets_depth_in_each_eye() {
    check(Weapon::Missile);
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn hd_leach_sight_sits_at_its_targets_depth_in_each_eye() {
    check(Weapon::LeachBeam);
}
