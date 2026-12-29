//! The exhaust ribbon the consoles draw through shared corners against the engine's own
//! triangles, on a race of the disc.

use n3ds_drive::field::{Choice, Field};
use n3ds_drive::trail;
use oag_core::math::Vec3;
use oag_fx::exhaust::{Ribbon, TrailHead, TrailLaw};
use oag_gameplay::InputSnapshot;

type Bits = ([u32; 3], [u32; 2], [u32; 3]);

fn bits(at: [f32; 3], uv: [f32; 2], [r, g, b]: [f32; 3]) -> Bits {
    (
        at.map(f32::to_bits),
        uv.map(f32::to_bits),
        [r, g, b].map(f32::to_bits),
    )
}

/// Red if a corner moves by one bit, or a triangle changes its place or its winding.
#[test]
#[ignore = "needs the Pulse PSP disc image"]
fn the_shared_corners_make_the_engines_own_triangles() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let source = image.to_str().expect("a path");
    let choice = Choice::default();
    let mut field = Field::load(source, &choice).expect("loads");
    field.load_effects(source, &choice).expect("effects load");
    field.race.core.sim.set_autopilot(true);
    let (right, up) = (Vec3::new(0.8, 0.0, 0.6), Vec3::new(-0.36, 0.8, 0.48));
    let mut kept = Ribbon::default();
    let (mut compared, mut farthest) = (0, 0.0_f32);
    for tick in 0..900 {
        field.tick(InputSnapshot::EMPTY);
        if tick % 30 != 0 {
            continue;
        }
        for slot in 0..usize::from(field.race.core.sim.world.ship_count) {
            let position = field.race.nozzle_of(slot).expect("a nozzle");
            let place = field.race.core.sim.world.ships[slot].physics.body.position;
            let reach = position.distance(place);
            assert!(reach < trail::NOZZLE_REACH, "craft {slot}: {reach}");
            farthest = farthest.max(reach);
            let head = Some(TrailHead {
                position,
                alpha: 1.0,
            });
            let exhaust = field.race.exhaust_of(slot);
            for law in [TrailLaw::Ramped, TrailLaw::Baked] {
                let mut whole = Vec::new();
                exhaust.extend_trail_vertices(&mut whole, head, right, up, law);
                if !exhaust.ribbon_into(&mut kept, head, right, up, law) {
                    assert!(whole.is_empty());
                    continue;
                }
                let mut corners = Vec::new();
                for layer in kept.layers() {
                    assert!(trail::corners(
                        &kept,
                        layer,
                        |colour| colour,
                        |at, uv, colour| corners.push(bits(at.to_array(), uv, colour)),
                    ));
                }
                let indices = &trail::TRIANGLES[..kept.layers().len() * trail::LAYER_INDICES];
                let drawn: Vec<Bits> = indices.iter().map(|&i| corners[usize::from(i)]).collect();
                let engines: Vec<Bits> = whole
                    .iter()
                    .map(|v| {
                        let [r, g, b, _] = v.colour;
                        bits(v.position, v.texcoord, [r, g, b])
                    })
                    .collect();
                assert_eq!(drawn, engines, "craft {slot}, tick {tick}, {law:?}");
                compared += drawn.len();
            }
        }
    }
    println!("the farthest nozzle is {farthest} away");
    assert!(compared > 50_000, "only {compared} corners compared");
}

/// Red if the strip leaves out a triangle of the list, adds one, or draws them in another order.
#[test]
fn the_strip_is_the_layers_triangles_in_their_order() {
    let sorted = |t: &[u16]| {
        let mut t = [t[0], t[1], t[2]];
        t.sort_unstable();
        t
    };
    let strip: Vec<_> = trail::STRIP
        .windows(3)
        .map(sorted)
        .filter(|[a, b, c]| a != b && b != c)
        .collect();
    let list: Vec<_> = trail::TRIANGLES[..trail::LAYER_INDICES]
        .chunks(3)
        .map(sorted)
        .collect();
    assert_eq!(strip, list);
}
