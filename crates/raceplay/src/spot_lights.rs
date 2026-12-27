//! The uniform block of a circuit's spot lights (`oag_mesh_render::mesh_render::spot_table`),
//! laid out once at race load: the lights do not move. Which of them light anything is a
//! per-view question (`docs/rendering/hd-spot-lights.md`, "Which lights a draw takes").

use oag_core::math::frustum::Frustum;
use oag_core::math::{Mat4, Vec3, Vec4};
use oag_mesh::mesh::SpotSet;
use oag_mesh_render::mesh_render::spot_table::{self, SpotEntry};
use oag_rcs::rcsmodel::{SPOTS_PER_CHUNK, SpotLight};

/// The block's words for `set`, or `None` for a circuit that has no spot light.
#[must_use]
pub fn words(set: Option<&SpotSet>) -> Option<Vec<u32>> {
    let set = set?;
    let lights: Vec<SpotEntry> = set
        .lights
        .iter()
        .enumerate()
        .map(|(index, light)| SpotEntry {
            position: light.position,
            outer: light.outer,
            inverse_range: light.inverse_range,
            // The original's per-frame pass scales only the table's first record
            // (`docs/rendering/hd-spot-lights.md`, "Colour").
            colour: match index {
                0 => std::array::from_fn(|i| light.colour[i] * set.colour_scale[i]),
                _ => light.colour,
            },
            specular_scale: set.specular_scale,
            proj: light.proj,
        })
        .collect();
    Some(spot_table::words(&lights, &set.cookie))
}

/// One spot light as the per-view questions see it: whether it is in view, which craft it touches
/// and the projection its shadow map is drawn through.
#[derive(Debug, Clone)]
pub struct Lamp {
    pub position: Vec3,
    /// The radius of the sphere the original tests against the view frustum:
    /// `outer / cos(cone angle / 2)`.
    cull_radius: f32,
    outer: f32,
    /// World to the lamp's clip space ([`clip_from_world`]).
    pub matrix: Mat4,
    frustum: Frustum,
}

/// `light`'s own projection: its cookie matrix with the coordinate put back into clip space, near
/// plane 1 and far plane the outer radius
/// (`docs/ghidra/functions/ps3-hdfury-eu/spot-shadow-maps.md`, "The projection"). The authored
/// matrix's own depth row has another near plane, which the engine rebuilds over.
fn clip_from_world(light: &SpotLight) -> Mat4 {
    let depth = light.outer / (light.outer - 1.0);
    let column = |[u, v, _, w]: [f32; 4]| Vec4::new(2.0 * u - w, w - 2.0 * v, depth * w, w);
    let [x, y, z, at] = light.proj.map(column);
    Mat4::from_cols(x, y, z, at - Vec4::new(0.0, 0.0, depth, 0.0))
}

/// Every light of `set` the block holds.
#[must_use]
pub fn lamps(set: &SpotSet) -> Vec<Lamp> {
    set.lights
        .iter()
        .take(spot_table::MAX_SPOTS)
        .map(|light| {
            let matrix = clip_from_world(light);
            Lamp {
                position: Vec3::from_array(light.position),
                cull_radius: light.outer / (light.cone_angle * 0.5).cos(),
                outer: light.outer,
                matrix,
                frustum: Frustum::from_view_projection(matrix),
            }
        })
        .collect()
}

/// Bit `i` set where `frustum` holds lamp `i`'s sphere.
#[must_use]
pub fn visible(lamps: &[Lamp], frustum: &Frustum) -> u32 {
    lamps
        .iter()
        .enumerate()
        .filter(|(_, lamp)| frustum.intersects_sphere(lamp.position, lamp.cull_radius))
        .fold(0, |mask, (i, _)| mask | 1 << i)
}

/// The two lamps a craft takes, nearest the eye first.
pub type Taken = [Option<u8>; SPOTS_PER_CHUNK];

/// The lamps the craft bounded by `centre` and `radius` takes: the first two of `order` whose
/// reach and cone its sphere touches. They light it and it casts into both
/// (`docs/ghidra/functions/ps3-hdfury-eu/spot-shadow-maps.md`, "Which lamps a craft takes").
#[must_use]
pub fn taken(lamps: &[Lamp], order: &[u8], centre: Vec3, radius: f32) -> Taken {
    let mut touching = order.iter().copied().filter(|&index| {
        let lamp = &lamps[usize::from(index)];
        centre.distance(lamp.position) <= lamp.outer + radius
            && lamp.frustum.intersects_sphere(centre, radius)
    });
    std::array::from_fn(|_| touching.next())
}

/// The lamps of `mask`, nearest `eye` first.
#[must_use]
pub fn nearest_first(lamps: &[Lamp], mask: u32, eye: Vec3) -> Vec<u8> {
    let mut order: Vec<u8> = (0..lamps.len() as u8)
        .filter(|&i| mask >> i & 1 != 0)
        .collect();
    let distance = |i: &u8| lamps[usize::from(*i)].position.distance_squared(eye);
    order.sort_by(|a, b| distance(a).total_cmp(&distance(b)));
    order
}

/// The lamps that get a map: those of `order` some craft of `taken` casts into, eight at most.
#[must_use]
pub fn mapped(order: &[u8], taken: &[Taken]) -> Vec<u8> {
    order
        .iter()
        .copied()
        .filter(|&lamp| taken.iter().any(|craft| craft.contains(&Some(lamp))))
        .take(spot_table::LAMP_MAPS)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Chenghou's authored colour under its 0.8 scale: the first record is scaled and the
    /// second is not.
    #[test]
    fn only_the_first_light_takes_the_circuits_colour_scale() {
        let light = oag_rcs::rcsmodel::SpotLight {
            position: [0.0; 3],
            proj: [[0.0; 4]; 4],
            colour: [0.85, 0.83, 0.8],
            outer: 30.0,
            inverse_range: 0.2,
            cone_angle: std::f32::consts::FRAC_PI_2,
            cookie: String::new(),
            id: 0,
        };
        let set = SpotSet {
            lights: vec![light.clone(), light],
            cookie: vec![0; spot_table::COOKIE_SIZE.pow(2)],
            colour_scale: [0.8; 3],
            specular_scale: 1.0,
        };
        let words = words(Some(&set)).expect("a table");
        // The header, then seven vec4s a light; the colour is the second vec4.
        let red = |k: usize| f32::from_bits(words[spot_table::HEADER_WORDS + k * 28 + 4]);
        assert_eq!([red(0), red(1)], [0.85 * 0.8, 0.85]);
    }

    /// A lamp at `position` pointing straight down, its cone 90 degrees and its reach 30, laid out
    /// as Chenghou's are on the disc.
    fn downlight(position: [f32; 3]) -> SpotLight {
        let [x, y, z] = position;
        SpotLight {
            position,
            proj: [
                [-0.5, 0.0, 0.0, 0.0],
                [-0.5, -0.5, -1.0, -1.0],
                [0.0, -0.5, 0.0, 0.0],
                [0.5 * (x + y), 0.5 * (y + z), y - 0.005, y],
            ],
            colour: [1.0; 3],
            outer: 30.0,
            inverse_range: 0.2,
            cone_angle: std::f32::consts::FRAC_PI_2,
            cookie: String::new(),
            id: 0,
        }
    }

    fn rig(positions: &[[f32; 3]]) -> Vec<Lamp> {
        lamps(&SpotSet {
            lights: positions.iter().copied().map(downlight).collect(),
            cookie: Vec::new(),
            colour_scale: [1.0; 3],
            specular_scale: 1.0,
        })
    }

    #[test]
    fn a_light_whose_sphere_misses_the_frustum_loses_its_bit() {
        // The identity view-projection holds x, y in [-1, 1] and z in [0, 1]; a lamp's sphere is
        // 30 / cos(45 degrees), 42.4 units.
        let frustum = Frustum::from_view_projection(Mat4::IDENTITY);
        let lamps = rig(&[[0.0, 0.0, 0.5], [50.0, 0.0, 0.5], [40.0, 0.0, 0.5]]);
        assert_eq!(visible(&lamps, &frustum), 0b101);
    }

    /// The projection's near plane is 1 and its far plane the outer radius, and the cookie's
    /// middle is under the lamp.
    #[test]
    fn a_lamps_clip_space_runs_from_one_unit_to_its_outer_radius() {
        let matrix = rig(&[[5.0, 20.0, 7.0]])[0].matrix;
        for (below, depth) in [(1.0, 0.0), (30.0, 1.0), (2.0, 30.0 / 29.0 * 0.5)] {
            let ndc = matrix.project_point3(Vec3::new(5.0, 20.0 - below, 7.0));
            assert!(
                ndc.abs_diff_eq(Vec3::new(0.0, 0.0, depth), 1e-4),
                "{below}: {ndc}"
            );
        }
        // The cookie's `v` runs down the picture, so its top half is above the middle.
        let ndc = matrix.project_point3(Vec3::new(5.0, 10.0, 8.0));
        assert!(ndc.y > 0.0 && ndc.x.abs() < 1e-4, "{ndc}");
    }

    #[test]
    fn a_craft_takes_the_two_touching_lamps_nearest_the_eye() {
        // Lamps in a row, 5 units apart; the third is out of view.
        let lamps = rig(&[
            [0.0, 20.0, 0.0],
            [5.0, 20.0, 0.0],
            [10.0, 20.0, 0.0],
            [15.0, 20.0, 0.0],
        ]);
        let order = nearest_first(&lamps, 0b1011, Vec3::new(20.0, 0.0, 0.0));
        assert_eq!(order, [3, 1, 0]);
        let craft = |x: f32, y: f32| taken(&lamps, &order, Vec3::new(x, y, 0.0), 1.0);
        assert_eq!(craft(5.0, 0.0), [Some(3), Some(1)]);
        // Outside every cone, and past every reach.
        assert_eq!(craft(-30.0, 0.0), [None, None]);
        assert_eq!(craft(5.0, -20.0), [None, None]);
        // Inside the first lamp's cone alone.
        assert_eq!(craft(-10.0, 9.0), [Some(0), None]);
    }

    #[test]
    fn only_lamps_with_a_craft_get_a_map_and_no_more_than_eight() {
        let order: Vec<u8> = (0..12).rev().collect();
        assert_eq!(
            mapped(&order, &[[Some(3), None], [Some(7), Some(3)]]),
            [7, 3]
        );
        let all: Vec<Taken> = (0..12).map(|i| [Some(i), None]).collect();
        assert_eq!(mapped(&order, &all), [11, 10, 9, 8, 7, 6, 5, 4]);
        assert!(mapped(&order, &[]).is_empty());
    }
}
