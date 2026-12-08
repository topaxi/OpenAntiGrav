use super::*;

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
    let words = table(&[bound], &lights, &order, ORIGINAL_CAP);
    assert_eq!(mask_of(&words, 0), 0b0011_1111);
    let grid: Vec<usize> = (1..8).chain([0]).collect();
    let words = table(&[bound], &lights, &grid, ORIGINAL_CAP);
    assert_eq!(mask_of(&words, 0), 0b0111_1110, "slots 7 and 0 drop");
}

#[test]
fn only_a_light_whose_sphere_reaches_the_box_counts_towards_the_cap() {
    let bound = LightBound {
        lo: [0.0; 3],
        hi: [1.0; 3],
    };
    let lights = [light(100.0, 5.0), light(3.0, 5.0), light(-3.0, 1.0)];
    let words = table(&[bound], &lights, &[0, 1, 2], 6);
    assert_eq!(mask_of(&words, 0), 0b010);
}

#[test]
fn a_light_the_cap_does_not_cover_always_passes() {
    let bound = LightBound {
        lo: [0.0; 3],
        hi: [1.0; 3],
    };
    let lights = [light(100.0, 1.0), light(0.5, 5.0)];
    let words = table(&[bound], &lights, &[0], 6);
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
