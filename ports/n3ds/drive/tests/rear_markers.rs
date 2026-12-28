//! The look-back markers as a console's HUD draws them, on the disc's own data.

use n3ds_drive::field::{Choice, Field};
use n3ds_drive::painter::Fit;
use oag_core::math::Vec3;
use oag_gameplay::InputSnapshot;
use oag_hud::Frame;
use oag_raceplay::front::options::Display;
use oag_ui::frontend::Draw;

/// The PSP's screen, the HUD's own grid, and the 3DS's top screen, narrower than it.
const SCREENS: [[f32; 2]; 2] = [[480.0, 272.0], [400.0, 240.0]];

fn held_back() -> InputSnapshot {
    let mut input = InputSnapshot::EMPTY;
    input.buttons.inject_press(n3ds_drive::Button::Triangle);
    input
}

/// A race looking back with its first opponent `behind` units behind along the lap and in the
/// camera's sight, every other one ahead. Gives back that opponent's slot and place.
fn looking_back(field: &mut Field, behind: Option<f32>) -> Option<(usize, Vec3)> {
    for _ in 0..200 {
        field.tick(InputSnapshot::EMPTY);
    }
    field.tick(held_back());
    let slot = field.race.core.player_slot();
    let count = usize::from(field.race.core.sim.world.ship_count);
    let own = field.race.core.sim.world.ships[slot]
        .standing
        .progress
        .expect("on the lap");
    let body = field.race.core.sim.world.ships[slot].physics.body;
    let mut placed = None;
    for other in (0..count).filter(|&other| other != slot) {
        let ship = &mut field.race.core.sim.world.ships[other];
        let gap = behind.filter(|_| placed.is_none());
        ship.standing.progress = Some(own + gap.map_or(40.0, |gap| -gap));
        ship.pickup.weapon = None;
        if let Some(gap) = gap {
            // To one side, where a picture of another shape puts it elsewhere.
            let across = body.forward().cross(Vec3::Y).normalize();
            ship.physics.body.position = body.position - body.forward() * gap + across * gap * 0.4;
            placed = Some((other, ship.physics.body.position));
        }
    }
    placed
}

fn frame_of(field: &Field) -> Frame {
    field.hud_frame().expect("a HUD")
}

fn distances(frame: &Frame) -> Vec<String> {
    [
        &frame.small_text,
        &frame.default_text,
        &frame.skin_text,
        &frame.hud_text,
    ]
    .into_iter()
    .flatten()
    .filter_map(|draw| match draw {
        Draw::Text { text, .. } if text.ends_with(" M") => Some(text.clone()),
        _ => None,
    })
    .collect()
}

/// The four lock-on brackets' rectangles.
fn brackets(frame: &Frame) -> Vec<[f32; 4]> {
    frame
        .sprites
        .iter()
        .filter_map(|draw| match draw {
            Draw::BlendedSprite { rect, .. } => Some(*rect),
            _ => None,
        })
        .collect()
}

fn load() -> Option<Field> {
    load_from("pulse-psp-eu.chd", &Choice::default())
}

fn load_from(disc: &str, choice: &Choice) -> Option<Field> {
    let image = oag_testdata::image(disc)?;
    let source = image.to_str().expect("a path");
    let mut field = Field::load(source, choice).expect("loads");
    field.follow_display(&Display::default());
    Some(field)
}

/// Red if a console's look back stops drawing a box and a distance over the craft behind it,
/// places the box anywhere but on that craft on either screen, draws it with `REAR MARKERS`
/// off, or draws one with nobody behind.
#[test]
#[ignore = "needs the Pulse PSP disc image"]
fn a_consoles_look_back_marks_the_craft_behind_it() {
    // Near and past the reticle's reach, with the whole HUD at full and at a smaller size.
    for (screen, gap, size) in [
        (SCREENS[0], 20.0, 100),
        (SCREENS[1], 20.0, 80),
        (SCREENS[0], 400.0, 80),
        (SCREENS[1], 400.0, 100),
    ] {
        let Some(mut field) = load() else {
            return;
        };
        field.set_screen_size(Some(size));
        let (_, at) = looking_back(&mut field, Some(gap)).expect("an opponent");
        let frame = frame_of(&field);
        assert_eq!(distances(&frame).len(), 1, "{:?}", distances(&frame));
        let boxed = brackets(&frame);
        assert_eq!(boxed.len(), 4, "{boxed:?}");

        // The box's middle, from grid to screen pixels, against the craft through the
        // picture's own camera.
        let aspect = screen[0] / screen[1];
        let picture = field.race.camera_picture(field.fov, aspect);
        let projection = oag_mesh::camera::projection(picture.fov, aspect, 1.0, 4000.0);
        let clip = projection * picture.view * at.extend(1.0);
        let want = [
            (1.0 + clip.x / clip.w) * 0.5 * screen[0],
            (1.0 - clip.y / clip.w) * 0.5 * screen[1],
        ];
        let fit = Fit::of(field.hud.space.size, (screen[0], screen[1]));
        let middle = boxed.iter().fold([0.0, 0.0], |sum, rect| {
            [
                sum[0] + (rect[0] + rect[2] * 0.5) * 0.25,
                sum[1] + (rect[1] + rect[3] * 0.5) * 0.25,
            ]
        });
        let got = [
            fit.left + middle[0] * fit.scale,
            fit.top + middle[1] * fit.scale,
        ];
        assert!(
            (got[0] - want[0]).abs() < 0.5 && (got[1] - want[1]).abs() < 0.5,
            "on {screen:?} the box is at {got:?}, its craft at {want:?}"
        );

        field.follow_display(&Display {
            rear_markers: false,
            ..Display::default()
        });
        let off = frame_of(&field);
        assert!(
            off.sprites.is_empty() && distances(&off).is_empty(),
            "off drew: {off:?}"
        );

        // On again, and no start word or ordinary HUD with the markers.
        field.follow_display(&Display::default());
        assert_eq!(
            brackets(&frame_of(&field)).len(),
            frame_of(&field).sprites.len()
        );
    }
}

/// Red if a console's look back draws a marker with no craft behind it, or the HUD does not
/// come back when the button is let go.
#[test]
#[ignore = "needs the Pulse PSP disc image"]
fn a_consoles_look_back_with_nobody_behind_draws_nothing() {
    let Some(mut field) = load() else {
        return;
    };
    assert!(looking_back(&mut field, None).is_none());
    let frame = frame_of(&field);
    assert!(
        frame.sprites.is_empty() && distances(&frame).is_empty(),
        "{frame:?}"
    );
    field.tick(InputSnapshot::EMPTY);
    assert!(
        !frame_of(&field).sprites.is_empty(),
        "the HUD never came back"
    );
}

/// Red if either console title stops drawing the empty pickup slot under an armed rival: Pulse's
/// sprite, and the white mask of Pure's grid.
#[test]
#[ignore = "needs the Pulse and Pure PSP disc images"]
fn a_consoles_look_back_shows_that_a_craft_behind_is_armed() {
    let pure = Choice {
        track: r"Data\Environments\03_Modesto_Heights\track.vex".to_owned(),
        ..Choice::default()
    };
    for (disc, choice) in [
        ("pulse-psp-eu.chd", Choice::default()),
        ("pure-psp-eu.chd", pure),
    ] {
        let Some(mut field) = load_from(disc, &choice) else {
            return;
        };
        let (other, _) = looking_back(&mut field, Some(20.0)).expect("an opponent");
        let unarmed = frame_of(&field).sprites.len();
        field.race.core.sim.world.ships[other].pickup.weapon =
            Some(oag_tables::weapons::Weapon::ALL[0]);
        let armed = frame_of(&field).sprites.len();
        assert_eq!(armed, unarmed + 1, "{disc}");
    }
}
