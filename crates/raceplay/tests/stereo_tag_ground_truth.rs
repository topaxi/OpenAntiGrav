//! Stereo 3D's player tags: each eye's tag sits at the depth of the craft it names
//! (`docs/rendering/stereo.md`, "Tags and score popups").
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this project does not ship.

use oag_core::math::{Vec3, Vec4};
use oag_gameplay::{Controller, PlayerInputs};
use oag_hud::PlayerTag;
use oag_mesh::stereo::{Eye, EyePair, Side};
use oag_raceplay as race;

/// Pulse's race pair (`docs/rendering/stereo.md`, "Pulse and Pure"), stated here and not read
/// back from the title.
const PAIR: EyePair = EyePair {
    a: 0.1536,
    b: 0.040_625,
};

/// Two people in one window, run until the first's view tags the second.
fn two_people_with_a_tag() -> Option<(race::Race, PlayerTag)> {
    let image = oag_testdata::image("data/images/pulse-psp-eu.chd")?;
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::TimeTrial,
        views: 2,
        opponents: true,
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the race");
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    race.set_viewport_count(2);
    // Two people fly, as `oag_game::split_screen::apply` seats them.
    race.core.sim.world.controllers[..2].fill(Controller::Local);
    race.set_player_tags(true);
    race.set_player_tag_law(oag_pulse::TITLE.hud.player_tags.map(|tags| tags.law));
    for _ in 0..600 {
        race.tick(&PlayerInputs::none());
        if let Some(tag) = race.readout_for(0).player_tags.first().cloned() {
            return Some((race, tag));
        }
    }
    panic!("the second craft was never tagged");
}

/// Puts the second person's craft `ahead` units down the camera's axis and `right` of it.
fn place(race: &mut race::Race, right: f32, ahead: f32) {
    let at = race
        .view_state()
        .view(&race.core)
        .inverse()
        .transform_point3(Vec3::new(right, 0.0, -ahead));
    race.core.sim.world.ships[1].physics.body.position = at;
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn a_pulse_tag_sits_at_its_crafts_depth_in_each_eye() {
    let Some((mut race, mono)) = two_people_with_a_tag() else {
        return;
    };
    let screen = race.drawn_sight(0).screen();
    // The craft's column through the camera the scene is drawn with.
    let craft = |race: &race::Race, eye: Option<Eye>| {
        race.view_state().set_eye(eye);
        let view = race.view_state().view(&race.core);
        let projection = race.view_state().projection(
            &race.core,
            screen[0] / screen[1],
            10_000.0,
            oag_display::display::Fov::AUTHORED,
        );
        race.view_state().set_eye(None);
        let at = race.core.sim.world.ships[1].physics.body.position;
        let clip = projection * view * Vec4::new(at.x, at.y, at.z, 1.0);
        screen[0] * 0.5 * (clip.x / clip.w)
    };
    let mono_craft = craft(&race, None);
    let mut columns = [0.0; 2];
    for side in Side::BOTH {
        let eye = Eye { side, pair: PAIR };
        race.view_state().set_hud_eye(Some(eye));
        let tags = race.readout_for(0).player_tags;
        race.view_state().set_hud_eye(None);
        assert_eq!(tags.len(), 1, "{side:?}");
        let moved = tags[0].screen[0] - mono.screen[0];
        let own = craft(&race, Some(eye)) - mono_craft;
        // The anchor is raised over the craft along the world's Y, so its depth differs a
        // little from the craft's own.
        assert!(
            (moved - own).abs() < 0.5,
            "{side:?}: the tag moved {moved} grid units, the craft {own}"
        );
        assert!(
            (tags[0].screen[1] - mono.screen[1]).abs() < 0.05,
            "{side:?}"
        );
        assert_eq!(
            (tags[0].alpha, &tags[0].name),
            (mono.alpha, &mono.name),
            "{side:?}"
        );
        columns[side.index()] = tags[0].screen[0];
    }
    let disparity = columns[0] - columns[1];
    assert!(disparity < -5.0, "behind the screen, not flat: {disparity}");
    println!("tag disparity {disparity:.2} grid units of {}", screen[0]);
    assert_eq!(race.readout_for(0).player_tags, [mono], "mono again");

    // Behind the camera and past the screen's edge: both eyes show what the mono camera does.
    for (right, ahead) in [(0.0, -20.0), (14.0, 20.0)] {
        place(&mut race, right, ahead);
        let shown = race.readout_for(0).player_tags.len();
        for side in Side::BOTH {
            race.view_state()
                .set_hud_eye(Some(Eye { side, pair: PAIR }));
            let eyes = race.readout_for(0).player_tags.len();
            race.view_state().set_hud_eye(None);
            assert_eq!(eyes, shown, "{side:?} at {right} right, {ahead} ahead");
        }
        assert_eq!(shown, usize::from(ahead > 0.0), "{right} {ahead}");
    }
}
