//! The camera and the air brake flaps as a console's race has them, on the disc's own data.

use n3ds_drive::TICK_SECONDS;
use n3ds_drive::field::{Choice, Field, options};
use n3ds_drive::forced::Forced;
use oag_display::display::CameraView;
use oag_gameplay::InputSnapshot;
use oag_raceplay::{Race, ViewSetup};
use oag_raceplay::race_camera::Picture;

const ASPECT: f32 = 400.0 / 240.0;

fn picture(field: &mut Field) -> Picture {
    let fov = field.fov;
    field.race.camera_picture(fov, ASPECT)
}

/// Red if the tick stops following the craft with the race's own camera, or stops moving the
/// flaps the renderers read, or a look back leaves the picture as it was.
#[test]
#[ignore = "needs the Pulse PSP disc image"]
fn a_consoles_camera_follows_its_craft_and_its_air_brakes_open() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let source = image.to_str().expect("a path");
    let mut field = Field::load(source, &Default::default()).expect("loads");
    let slot = field.race.core.player_slot();
    field.race.core.sim.set_autopilot(true);
    let start = picture(&mut field);
    let seconds = |s: f32| (s / TICK_SECONDS) as u32;
    for _ in 0..seconds(20.0) {
        field.tick(InputSnapshot::EMPTY);
    }
    let ship = field.race.core.sim.world.ships[slot].physics.body.position;
    let followed = picture(&mut field);
    assert!(
        followed.eye.distance(start.eye) > 100.0,
        "the eye stayed at the grid: {} to {}",
        start.eye,
        followed.eye
    );
    assert!(
        followed.eye.distance(ship) < 40.0,
        "the eye is {} from the craft",
        followed.eye.distance(ship)
    );

    let mut back = InputSnapshot::EMPTY;
    back.buttons.inject_press(n3ds_drive::Button::Triangle);
    field.tick(back);
    assert_ne!(picture(&mut field).view, followed.view);
    field.tick(InputSnapshot::EMPTY);

    field.race.core.sim.set_autopilot(false);
    let mut brake = InputSnapshot::EMPTY;
    brake.airbrake_left = 1.0;
    for _ in 0..seconds(1.0) {
        field.tick(brake);
    }
    let [left, right] = field.race.flap_levels(slot);
    assert!(field.race.flap_amount() > 0.0);
    assert!(left > right && left > 10.0, "levels {left} and {right}");
}

/// Red if a weapon hit or a wall leaves a console's camera still.
#[test]
#[ignore = "needs the Pulse PSP disc image"]
fn a_consoles_camera_shakes_on_a_hit_and_on_a_wall() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let source = image.to_str().expect("a path");
    let mut field = Field::load(source, &Default::default()).expect("loads");
    let slot = field.race.core.player_slot();
    field.race.core.sim.set_autopilot(true);
    let seconds = |s: f32| (s / TICK_SECONDS) as u32;
    for _ in 0..seconds(8.0) {
        field.tick(InputSnapshot::EMPTY);
    }
    assert!(
        !field.race.shaking_for_tests(),
        "shaking before anything hit"
    );
    field.race.force_weapon_hit(slot);
    field.tick(InputSnapshot::EMPTY);
    assert!(field.race.shaking_for_tests(), "a weapon hit left it still");

    for _ in 0..seconds(3.0) {
        field.tick(InputSnapshot::EMPTY);
    }
    assert!(
        !field.race.shaking_for_tests(),
        "the hit's shake never ended"
    );
    // Sideways every second: the circuit has a wall on that side only in places.
    let shook = (0..seconds(20.0)).any(|tick| {
        if tick % 60 == 0 {
            field.race.core.sim.force_wall_slide(slot);
        }
        field.tick(InputSnapshot::EMPTY);
        field.race.shaking_for_tests()
    });
    assert!(shook, "a wall left it still");
}

/// Red if the flight is lost, moves the world, shows the HUD, keeps the chase camera, or cannot
/// be skipped with Cross once the lock has passed.
#[test]
#[ignore = "needs the Pulse PSP disc image"]
fn a_consoles_race_flies_over_the_grid_and_cross_skips_it() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let source = image.to_str().expect("a path");
    let mut field = Field::load(source, &Default::default()).expect("loads");
    let chase = picture(&mut field);
    field.flyby = true;
    assert!(field.race.intro_to_play(), "Pulse flies the grid");
    for _ in 0..300 {
        field.tick(InputSnapshot::EMPTY);
    }
    assert_eq!(field.race.core.sim.world.tick, 0, "the world moved");
    let flying = picture(&mut field);
    assert!(
        flying.eye.distance(chase.eye) > 10.0,
        "the eye stayed behind the craft: {}",
        flying.eye
    );
    assert!(field.hud_frame().is_none(), "the HUD drew over the flight");
    assert!(
        field.race.off_craft_section(flying.eye).is_some(),
        "the flight's camera draws by no section"
    );
    assert!(field.race.draws_own_ship(), "the grid without its craft");

    let mut cross = InputSnapshot::EMPTY;
    cross.buttons.inject_press(n3ds_drive::Button::Cross);
    field.tick(cross);
    assert!(!field.race.intro_to_play(), "Cross did not skip");
    for _ in 0..120 {
        field.tick(InputSnapshot::EMPTY);
    }
    assert!(field.race.core.sim.world.tick > 0);
    assert!(field.hud_frame().is_some(), "the HUD never came back");
}

/// Red if the player's own explosion leaves a console's camera still.
#[test]
#[ignore = "needs the Pulse PSP disc image"]
fn a_consoles_camera_shakes_as_its_craft_blows_up() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let source = image.to_str().expect("a path");
    let mut field = Field::load(source, &Default::default()).expect("loads");
    let slot = field.race.core.player_slot();
    field.race.core.sim.set_autopilot(true);
    let seconds = |s: f32| (s / TICK_SECONDS) as u32;
    for _ in 0..seconds(8.0) {
        field.tick(InputSnapshot::EMPTY);
    }
    field.race.core.sim.force_destroy(slot);
    let shook = (0..seconds(4.0)).any(|_| {
        field.tick(InputSnapshot::EMPTY);
        field.race.shaking_for_tests()
    });
    assert!(shook, "the explosion left it still");
}

/// Red if a weapon hit throws no static, or the static shows outside the cockpit view.
#[test]
#[ignore = "needs the Pulse PSP disc image"]
fn a_consoles_weapon_hit_throws_the_cockpit_static() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let source = image.to_str().expect("a path");
    let mut field = Field::load(source, &Default::default()).expect("loads");
    assert!(
        field.race.cockpit_hit_noise().is_some(),
        "the noise did not load"
    );
    field.race.core.sim.set_autopilot(true);
    for _ in 0..(8.0 / TICK_SECONDS) as u32 {
        field.tick(InputSnapshot::EMPTY);
    }
    let mut forced = Forced::default();
    assert!(forced.take("hit@1"), "the test word");
    forced.apply(&mut field, 1);
    field.tick(InputSnapshot::EMPTY);
    assert!(
        field.race.cockpit_hit_running_for_tests(),
        "the hit armed nothing"
    );
    assert!(
        field.race.cockpit_hit_strips().is_none(),
        "drawn from behind"
    );
    field.race.set_camera_view(CameraView::Internal);
    assert!(
        field.race.cockpit_hit_strips().is_some(),
        "not drawn in the cockpit"
    );
    for _ in 0..(1.0 / TICK_SECONDS) as u32 {
        field.tick(InputSnapshot::EMPTY);
    }
    assert!(
        !field.race.cockpit_hit_running_for_tests(),
        "it never ended"
    );
}

/// Red if the player's wreck keeps the chase camera, or the craft's return does not give it back.
#[test]
#[ignore = "needs the Pulse PSP disc image"]
fn a_consoles_wreck_is_watched_from_the_circuits_own_camera() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let source = image.to_str().expect("a path");
    let mut field = Field::load(source, &Default::default()).expect("loads");
    field.race.core.sim.set_autopilot(true);
    let seconds = |s: f32| (s / TICK_SECONDS) as u32;
    for _ in 0..seconds(8.0) {
        field.tick(InputSnapshot::EMPTY);
    }
    let chased = picture(&mut field);
    assert!(
        !field.race.off_craft_camera(),
        "off the craft before anything"
    );
    let mut forced = Forced::default();
    assert!(forced.take("wreck-own@1"), "the test word");
    forced.apply(&mut field, 1);
    for _ in 0..seconds(1.0) {
        field.tick(InputSnapshot::EMPTY);
    }
    let watched = picture(&mut field);
    assert!(
        field.race.off_craft_camera(),
        "the chase camera kept the wreck"
    );
    assert!(field.race.draws_own_ship(), "the wreck is not drawn");
    assert!((watched.eye - chased.eye).length() > 20.0, "the eye stayed");
    assert!(field.race.off_craft_section(watched.eye).is_some());
}

/// Red if the camera stays behind a craft that has finished.
#[test]
#[ignore = "needs the Pulse PSP disc image"]
fn a_consoles_finished_race_is_watched_by_the_spectator() {
    let Some(mut field) = raced_field() else {
        return;
    };
    let slot = field.race.core.player_slot();
    assert_eq!(field.race.spectated(), None);
    let tick = field.race.core.sim.world.tick;
    field.race.core.sim.world.ships[slot].standing.finish_tick = Some(tick);
    field.race.core.sim.world.race[slot].finished = true;
    for _ in 0..seconds(3.0) {
        field.tick(InputSnapshot::EMPTY);
    }
    assert!(field.race.spectated().is_some(), "the chase camera went on");
    assert!(field.race.off_craft_camera());
    let watched = picture(&mut field);
    assert!(field.race.off_craft_section(watched.eye).is_some());
}

/// Red if a wreck's camera never hands over to the spectator on a port's tick.
#[test]
#[ignore = "needs the Pulse PSP disc image"]
fn a_consoles_wreck_hands_over_to_the_spectator() {
    let Some(mut field) = raced_field() else {
        return;
    };
    let slot = field.race.core.player_slot();
    field.race.core.sim.force_destroy(slot);
    let called = field.race.core.sim.world.tick;
    for _ in 0..seconds(8.0) {
        field.tick(InputSnapshot::EMPTY);
        if field.race.spectated().is_some() {
            assert!(field.race.core.sim.world.tick - called >= 240);
            return;
        }
    }
    panic!("the spectator never took over");
}

fn seconds(s: f32) -> u32 {
    (s / TICK_SECONDS) as u32
}

/// A loaded race eight seconds in, flown by the autopilot.
fn raced_field() -> Option<Box<Field>> {
    let image = oag_testdata::image("pulse-psp-eu.chd")?;
    let source = image.to_str().expect("a path");
    let mut field = Field::load(source, &Default::default()).expect("loads");
    field.race.core.sim.set_autopilot(true);
    for _ in 0..seconds(8.0) {
        field.tick(InputSnapshot::EMPTY);
    }
    Some(Box::new(field))
}

/// Red if a corner of the panel both ports keep, faded, is not the corner a layout at that alpha
/// has: its place, its texel and its colours as a console packs them.
fn the_panel_laid_once_is_the_panel_laid_anew(assets: &oag_raceplay::track_panel::Assets) {
    use n3ds_drive::panel::{Laid, Shown};
    use n3ds_drive::ui::Screen;
    use oag_ui_screens::track_panel::Progress;

    let packed = |color: [f32; 4]| color.map(|c| (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
    for viewport in [(0.0, 0.0, 400.0, 240.0), (0.0, 0.0, 480.0, 272.0)] {
        let laid = Laid::new(assets, viewport);
        assert!(laid.is_of(assets));
        for tick in 1..160_u8 {
            let progress = Progress {
                entered: f32::from(tick) / 60.0,
                left: (tick > 120).then(|| f32::from(tick - 120) / 60.0),
            };
            let shown = Shown::from(progress);
            let lists = assets.draw_lists(progress).anchored(viewport);
            assert_eq!(shown.right.to_bits(), lists.right.to_bits());
            for (kept, list, atlas) in [
                (&laid.bottom, &lists.bottom, &assets.menu_font),
                (&laid.top, &lists.top, &assets.menu_font),
                (&laid.body, &lists.body, &assets.default_font),
            ] {
                let mut anew = Screen::default();
                anew.list(list, atlas, 0, Default::default());
                assert!(!anew.triangles.vertices.is_empty());
                assert_eq!(kept.triangles.runs, anew.triangles.runs);
                let pairs = kept.triangles.vertices.iter().zip(&anew.triangles.vertices);
                for (kept, anew) in pairs {
                    let [r, g, b, a] = kept.color;
                    assert_eq!((kept.at, kept.uv), (anew.at, anew.uv));
                    assert_eq!(packed([r, g, b, a * shown.alpha]), packed(anew.color));
                    // No port reads the outline's alpha.
                    assert_eq!(packed(kept.border)[..3], packed(anew.border)[..3]);
                }
                let count = |screen: &Screen| screen.triangles.vertices.len();
                assert_eq!(count(kept), count(&anew));
            }
        }
    }
}

/// Red if a port's flight has no track panel over it, or keeps its pictures after the fade.
#[test]
#[ignore = "needs the Pulse PSP disc image"]
fn a_consoles_flight_shows_the_track_panel_and_lets_it_go() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let source = image.to_str().expect("a path");
    let mut field = Field::load(source, &Default::default()).expect("loads");
    field.play_flyby();
    for _ in 0..seconds(1.0) {
        field.tick(InputSnapshot::EMPTY);
    }
    assert!(field.panel_shown().is_some(), "the flight's panel");
    the_panel_laid_once_is_the_panel_laid_anew(field.panel.as_ref().expect("its pictures"));
    for _ in 0..seconds(60.0) {
        field.tick(InputSnapshot::EMPTY);
    }
    assert!(field.panel.is_none(), "the panel's pictures were kept");
}

/// Red if a port's Pure Zone race frames from the player team's file instead of `Zone_01`'s, or
/// frames it differently from the desktop's race
/// (`docs/gameplay/race-modes.md`, "Pure's Zone cameras are `Zone_01`'s own").
#[test]
#[ignore = "needs the Pure PSP disc image"]
fn a_consoles_pure_zone_race_frames_from_zone_01_as_the_desktop_does() {
    let Some(image) = oag_testdata::image("pure-psp-eu.chd") else {
        return;
    };
    let source = image.to_str().expect("a path");
    let choice = Choice {
        mode: oag_race::Mode::Zone,
        track: r"Data\Zone\01_Zone\track.vex".to_string(),
        ..Choice::default()
    };
    let loaded = oag_raceplay::load_sim(&options(source, &choice)).expect("the race loads");
    let mut disc =
        oag_source::title::open_server_source(source, Vec::new(), Vec::new()).expect("opens");
    let zone = disc
        .archives
        .read_name(r"Data\Ships\Zone_01\handlingstats.xml")
        .expect("Zone_01's file");
    let zone = oag_tables::handling::from_blob(&zone).expect("it parses");
    assert_eq!(loaded.stats.external_camera_close, zone.external_camera_close);
    assert_eq!(loaded.stats.external_camera_far, zone.external_camera_far);

    let view = ViewSetup::headless_on(&options(source, &choice), &loaded.circuit);
    let mut desktop = Race::start(loaded.setup, view, loaded.modules);
    let mut port = Field::load(source, &choice).expect("the port loads");
    let team = Choice {
        mode: oag_race::Mode::TimeTrial,
        track: r"Data\Environments\01_Vineta_K\track.vex".to_string(),
        ..choice.clone()
    };
    let mut team = Field::load(source, &team).expect("the port loads");
    let fov = port.fov;
    for camera in [CameraView::Close, CameraView::Far] {
        port.race.set_camera_view(camera);
        desktop.set_camera_view(camera);
        team.race.set_camera_view(camera);
        let (ported, wanted) = (
            port.race.camera_picture(fov, ASPECT),
            desktop.camera_picture(fov, ASPECT),
        );
        assert_eq!(
            (ported.fov, ported.eye),
            (wanted.fov, wanted.eye),
            "{camera:?}"
        );
        let theirs = team.race.camera_picture(fov, ASPECT).fov;
        assert!(
            (ported.fov - theirs).abs() > 0.05,
            "{camera:?}: {} is the team's {theirs}",
            ported.fov
        );
    }
}

/// Red if a port's results table leaves the spectator camera alone under the d-pad, lets the
/// press carry to the next page, or takes the end menu's up and down.
#[test]
#[ignore = "needs the Pulse PSP disc image"]
fn a_consoles_results_table_cuts_the_spectator_with_the_d_pad() {
    let Some(mut field) = raced_field() else {
        return;
    };
    let slot = field.race.core.player_slot();
    let tick = field.race.core.sim.world.tick;
    field.race.core.sim.world.ships[slot].standing.finish_tick = Some(tick);
    field.race.core.sim.world.race[slot].finished = true;
    for _ in 0..seconds(3.0) {
        field.tick(InputSnapshot::EMPTY);
    }
    let mut board = n3ds_drive::results::Board::of(&field);
    let mut press = |field: &mut Field, board: &mut n3ds_drive::results::Board, button| {
        let mut input = InputSnapshot::EMPTY;
        input.buttons.inject_press(button);
        board.spectate(&mut field.race, &mut input.buttons);
        input.buttons
    };
    let mode = field.race.spectator_mode();
    let mut left = press(&mut field, &mut board, n3ds_drive::Button::Up);
    assert_ne!(field.race.spectator_mode(), mode, "the table left the camera");
    assert!(
        !left.take(n3ds_drive::Button::Up),
        "the press carried over"
    );
    let watched = field.race.spectated();
    press(&mut field, &mut board, n3ds_drive::Button::Right);
    for _ in 0..seconds(0.1) {
        field.tick(InputSnapshot::EMPTY);
    }
    assert_ne!(field.race.spectated(), watched, "right left the craft");

    let mut confirm = InputSnapshot::EMPTY;
    confirm.buttons.inject_press(n3ds_drive::Button::Cross);
    board.press(&mut confirm.buttons, false);
    let mode = field.race.spectator_mode();
    let mut left = press(&mut field, &mut board, n3ds_drive::Button::Up);
    assert_eq!(field.race.spectator_mode(), mode, "the menu's up cut the camera");
    assert!(left.take(n3ds_drive::Button::Up), "the menu lost its up");
}

/// Red if a port stops calling [`n3ds_drive::results::Board::spectate`] on its finished race.
#[test]
fn both_consoles_send_the_d_pad_to_the_table() {
    let n3ds = include_str!("../../app/src/race.rs");
    assert!(n3ds.contains("shown.spectate(&mut session.field, &mut menu_input);"));
    let psp = include_str!("../../../psp/race/src/main.rs");
    assert!(psp.contains("pausing.spectate(&mut session.field);"));
}
