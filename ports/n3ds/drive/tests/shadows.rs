//! The craft shadows as a console casts them, on the disc's own data
//! (`docs/rendering/shadows.md`, "Pure's craft").

use n3ds_drive::field::{Choice, Field};
use oag_core::math::{Mat4, Vec3};
use oag_mesh::craft_shadow::{HullScratch, Pull, quad_darkness};
use oag_raceplay::hull_pose::model_matrix_of;

/// The darkness and mean corner of the player's own shadow, cast flat with a pull that moves
/// nothing.
fn own_shadow(field: &Field, slot: usize) -> Option<(f32, Vec3)> {
    let model = model_matrix_of(&field.race.core.sim.world.ships[slot]);
    // A view with every point behind its eye, so `Pull::at` leaves them all where they are.
    let still = Pull::of_view(Mat4::from_translation(Vec3::new(0.0, 0.0, 1.0e6)));
    let mut sum = Vec3::ZERO;
    let mut darkness = None;
    let mut count = 0.0;
    field.cast_flat_shadows(
        &[slot],
        |_| model,
        still,
        &mut HullScratch::default(),
        |at, dark| {
            sum += at;
            count += 1.0;
            darkness = Some(dark);
        },
    );
    darkness.map(|darkness| (darkness, sum / count))
}

/// Red if a console's shadows stop taking the circuit's `shadow` locator for their direction
/// and darkness, or fade with the craft's height again.
#[test]
#[ignore = "needs the Pure PSP disc image"]
fn a_consoles_craft_shadow_keeps_its_strength_and_takes_the_circuits_light() {
    let Some(image) = oag_testdata::image("pure-psp-eu.chd") else {
        return;
    };
    let choice = Choice {
        track: r"Data\Environments\12_Sol_2\track.vex".to_owned(),
        ..Choice::default()
    };
    let mut field = Field::load(image.to_str().expect("a path"), &choice).expect("loads");
    let slot = field.race.core.player_slot();
    for _ in 0..120 {
        field.tick(oag_gameplay::InputSnapshot::EMPTY);
    }
    let authored = quad_darkness(0.34);
    let (resting, was) = own_shadow(&field, slot).expect("a shadow under the grid");
    assert!(
        (resting - authored).abs() < 1.0e-6,
        "{resting} where the circuit says {authored}"
    );

    // Above the hover's reach, within the original's height plus ten units.
    let body = &mut field.race.core.sim.world.ships[slot].physics.body;
    body.position.y += 7.0;
    let position = body.position;
    let (raised, at) = own_shadow(&field, slot).expect("a shadow under the raised craft");
    assert!((raised - authored).abs() < 1.0e-6, "faded to {raised}");

    // A raised craft's shadow slides along the light: Sol 2's locator leans 0.344 along x and
    // 0.316 along z a unit of height, the fixed axis of a circuit without one 0.1 and 0.2.
    let slid = (at - was) / 7.0;
    assert!(
        (slid.x - 0.344).abs() < 0.05 && (slid.z - 0.316).abs() < 0.05,
        "the shadow slid {slid} a unit of height, from {position}"
    );
}
