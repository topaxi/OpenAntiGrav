use super::*;
use oag_mesh::mesh::{pack_quake, unpack_quake};

fn light(x: f32, range: f32) -> SpuLight {
    SpuLight {
        position: [x, 0.0, 0.0, 1.0],
        colour: [1.0, 1.0, 1.0, range],
    }
}

fn mask_of(words: &[u32], bound: usize) -> u32 {
    (words[bound / 4] >> ((bound % 4) * 8)) & 0xff
}

#[test]
fn a_box_overlapping_eight_lights_keeps_the_first_six_in_list_order() {
    let bound = LightBound {
        lo: [-1.0; 3],
        hi: [1.0; 3],
    };
    let lights: Vec<SpuLight> = (0..8).map(|_| light(0.0, 5.0)).collect();
    let order: Vec<usize> = (0..8).collect();
    let words = table(
        &[bound],
        &lights,
        &order,
        (ORIGINAL_CAP, Overlap::SphereAgainstBox),
    );
    assert_eq!(mask_of(&words, 0), 0b0011_1111);
    let grid: Vec<usize> = (1..8).chain([0]).collect();
    let words = table(
        &[bound],
        &lights,
        &grid,
        (ORIGINAL_CAP, Overlap::SphereAgainstBox),
    );
    assert_eq!(mask_of(&words, 0), 0b0111_1110, "slots 7 and 0 drop");
}

#[test]
fn only_a_light_whose_sphere_reaches_the_box_counts_towards_the_cap() {
    let bound = LightBound {
        lo: [0.0; 3],
        hi: [1.0; 3],
    };
    let lights = [light(100.0, 5.0), light(3.0, 5.0), light(-3.0, 1.0)];
    let words = table(
        &[bound],
        &lights,
        &[0, 1, 2],
        (6, Overlap::SphereAgainstBox),
    );
    assert_eq!(mask_of(&words, 0), 0b010);
}

#[test]
fn a_light_the_cap_does_not_cover_always_passes() {
    let bound = LightBound {
        lo: [0.0; 3],
        hi: [1.0; 3],
    };
    let lights = [light(100.0, 1.0), light(0.5, 5.0)];
    let words = table(&[bound], &lights, &[0], (6, Overlap::SphereAgainstBox));
    assert_eq!(mask_of(&words, 0), 0b10);
}

#[test]
fn the_quake_lane_round_trips_the_lift_and_the_bound() {
    for (lifted, bound) in [
        (false, None),
        (true, None),
        (false, Some(0)),
        (true, Some(7000)),
    ] {
        assert_eq!(unpack_quake(pack_quake(lifted, bound)), (lifted, bound));
    }
    assert_eq!(pack_quake(true, None), 1.0);
    assert_eq!(pack_quake(false, None), 0.0);
}

#[test]
fn omegas_test_takes_the_lights_box_against_the_draws_bounding_sphere() {
    let bound = LightBound {
        lo: [0.0; 3],
        hi: [2.0, 2.0, 0.0],
    };
    // The bounding sphere is centred (1, 1, 0) of radius sqrt(2); a light 2.3 from its centre
    // with range 1 has a box reaching to 1.3 of it: inside the radius on the axis, and the
    // sphere test against the box (closest corner 1.3 from the light) does not agree.
    let far = [3.3, 1.0, 0.0];
    assert!(bound.reached_by(far, 1.0, Overlap::BoxAgainstSphere));
    assert!(!bound.reached_by(far, 1.0, Overlap::SphereAgainstBox));
    assert!(!bound.reached_by([5.0, 1.0, 0.0], 1.0, Overlap::BoxAgainstSphere));
}
