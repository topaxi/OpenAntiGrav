use super::*;
use oag_vex::world_lights::{PlacedLight, WorldLight};

/// Two directionals along x and y, ambient 100/255, and one point light 5 units up.
fn rig() -> HullRig {
    let mut lights = HullLights::OFF;
    lights.ambient = [100.0 / 255.0, 100.0 / 255.0, 100.0 / 255.0, 1.0];
    lights.direction[0] = [1.0, 0.0, 0.0, 1.0];
    lights.direction[1] = [0.0, 1.0, 0.0, 1.0];
    lights.diffuse[0] = [200.0 / 255.0, 0.0, 0.0, 0.0];
    lights.diffuse[1] = [0.0, 200.0 / 255.0, 0.0, 0.0];
    let point = PlacedLight::fixed(WorldLight {
        position: [0.0, 5.0, 0.0],
        colour: [0.0, 0.0, 1.0],
        inner_radius: 7.0,
        outer_radius: 15.0,
        cone: None,
    });
    HullRig {
        points: HullPointLights::from_lights(vec![point], 2),
        lights,
    }
}

fn bytes(colour: [f32; 3]) -> [u32; 3] {
    colour.map(|c| (c * 255.0).round() as u32)
}

#[test]
fn the_tunnels_scale_dims_the_ambient_and_the_directionals_apart() {
    let lit = rig().craft_light([127, 250, 255, 255], [100.0, 0.0, 0.0], 0.0);
    assert_eq!(bytes(lit.ambient), [49, 49, 49], "100 * 127 >> 8");
    assert_eq!(bytes(lit.lit()[0].colour), [195, 0, 0], "200 * 250 >> 8");
    assert_eq!(lit.count, 2, "the point light is far away");
}

#[test]
fn a_point_light_beside_the_craft_follows_the_directionals_scaled_by_its_own_byte() {
    let lit = rig().craft_light([255, 255, 128, 0], [0.0, 0.0, 0.0], 0.0);
    assert_eq!(lit.count, 3);
    assert_eq!(lit.lit()[0].towards, [1.0, 0.0, 0.0]);
    assert_eq!(lit.lit()[1].towards, [0.0, 1.0, 0.0]);
    assert_eq!(lit.lit()[2].towards, [0.0, 1.0, 0.0]);
    assert_eq!(bytes(lit.lit()[2].colour), [0, 0, 127], "255 * 128 >> 8");
}
