//! The lock brackets as a console's HUD draws them, on the disc's own data.

use n3ds_drive::field::{Choice, Field};
use n3ds_drive::painter::Fit;
use oag_gameplay::InputSnapshot;
use oag_tables::weapons::Weapon;
use oag_ui::frontend::Draw;

/// The 3DS's top screen.
const SCREEN: [f32; 2] = [400.0, 240.0];

/// The brackets' middle on [`SCREEN`], `None` when none is drawn.
fn middle(field: &Field) -> Option<[f32; 2]> {
    let (_, sight) = field.hud_frame_and_sight()?;
    let rects: Vec<[f32; 4]> = sight
        .iter()
        .filter_map(|draw| match draw {
            Draw::BlendedSprite { rect, .. } => Some(*rect),
            _ => None,
        })
        .collect();
    // Four corners, and a middle piece once locked: the middle of their extent either way.
    let centres = rects.iter().map(|r| [r[0] + r[2] * 0.5, r[1] + r[3] * 0.5]);
    let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
    for centre in centres {
        for axis in 0..2 {
            low[axis] = low[axis].min(centre[axis]);
            high[axis] = high[axis].max(centre[axis]);
        }
    }
    if rects.len() < 4 {
        return None;
    }
    let [x, y] = [(low[0] + high[0]) * 0.5, (low[1] + high[1]) * 0.5];
    let fit = Fit::of(field.hud.space.size, (SCREEN[0], SCREEN[1]));
    Some([fit.left + x * fit.scale, fit.top + y * fit.scale])
}

/// How far `at` is from the nearest rival on [`SCREEN`], and that rival's depth.
fn nearest_rival(field: &Field, at: [f32; 2]) -> (f32, f32) {
    let aspect = SCREEN[0] / SCREEN[1];
    let picture = field.race.camera_picture(field.fov, aspect);
    let projection = oag_mesh::camera::projection(picture.fov, aspect, 1.0, 4000.0);
    let view = projection * picture.view;
    let me = field.race.core.player_slot();
    let world = &field.race.core.sim.world;
    (0..usize::from(world.ship_count))
        .filter(|&slot| slot != me)
        .filter_map(|slot| {
            let place = world.ships[slot].physics.body.position;
            let clip = view * place.extend(1.0);
            (clip.w > 0.0).then(|| {
                let x = (1.0 + clip.x / clip.w) * 0.5 * SCREEN[0];
                let y = (1.0 - clip.y / clip.w) * 0.5 * SCREEN[1];
                let depth = -picture.view.transform_point3(place).z;
                (((x - at[0]).powi(2) + (y - at[1]).powi(2)).sqrt(), depth)
            })
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .expect("a rival ahead")
}

/// Red if a console's HUD draws no brackets on the craft a Missile holds, puts them off that
/// craft, gives the 3D picture no depth for them, or draws them with no weapon to lock.
#[test]
#[ignore = "needs the Pulse PSP disc image"]
fn a_consoles_missile_shows_its_lock_on_the_craft_it_holds() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let source = image.to_str().expect("a path");
    for give in [Some(Weapon::Missile), None] {
        let mut field = Field::load(source, &Choice::default()).expect("loads");
        field.race.core.sim.set_autopilot(true);
        field.give = give;
        let mut held = 0;
        for _ in 0..900 {
            field.tick(InputSnapshot::EMPTY);
            let Some(at) = middle(&field) else {
                continue;
            };
            let (off, depth) = nearest_rival(&field, at);
            let marked = field.sight_depth();
            // The reticle glides onto a new target; count the ticks it rests on one.
            if off < 2.0 && marked.is_some_and(|d| (d - depth).abs() < 0.01) {
                held += 1;
            }
        }
        match give {
            Some(_) => assert!(held > 30, "on a rival for only {held} ticks"),
            None => assert_eq!(held, 0, "brackets with no weapon"),
        }
    }
}
