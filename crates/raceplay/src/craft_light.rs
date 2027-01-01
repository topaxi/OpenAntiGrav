//! What a craft's hull is lit by, for any renderer: the circuit's ambient and directional
//! lights and the point and spot lights beside the craft, dimmed by the light scale of the
//! spline under it (`docs/ghidra/functions/psp-pulse-usa/scene-light.md`).
//!
//! The desktop's shader takes the same terms through its uniforms
//! (`Race::ship_hull_scale`, `Race::ship_hull_points`); a port with fixed-function or
//! vertex-shader lights takes [`HullRig::craft_light`].

use oag_core::math::Vec3;
use oag_gameplay::MAX_SHIPS;
use oag_mesh::hull_lights::{HULL_LIGHTS, HullLights, ge_byte};
use oag_mesh::hull_points::HullPointLights;
use oag_vex::vex;

use crate::sim_race::SimRace;

/// A circuit's lights as a hull reads them, at the bare colour bytes.
#[derive(Debug, Clone)]
pub struct HullRig {
    /// The ambient and directional lights ([`HullLights::from_track`] at scale 256).
    pub lights: HullLights,
    /// The point and spot lights, with the slots the directionals leave them.
    pub points: HullPointLights,
}

/// One light on a craft.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Directed {
    /// The unit vector towards the light, in world space.
    pub towards: [f32; 3],
    /// Its diffuse colour, `0..=1`.
    pub colour: [f32; 3],
}

/// What one craft stands in: a vertex's colour is
/// `clamp(ambient + sum(colour_i * max(0, N . towards_i)))`, and replaces the hull's own.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CraftLight {
    pub ambient: [f32; 3],
    /// The first [`Self::count`] are lit: the circuit's directionals, then its point and
    /// spot lights in the builder's order.
    pub lights: [Directed; HULL_LIGHTS],
    pub count: usize,
}

impl CraftLight {
    /// The lit ones.
    #[must_use]
    pub fn lit(&self) -> &[Directed] {
        &self.lights[..self.count]
    }
}

impl HullRig {
    /// The lights a circuit's `track.vex` authors, `None` when it authors neither an
    /// ambient nor a directional one.
    #[must_use]
    pub fn from_track(data: &[u8], nodes: &[vex::Node]) -> Option<Self> {
        let lights = HullLights::from_track(data, nodes, 256)?;
        let directionals = directionals(&lights);
        Some(Self {
            lights,
            points: HullPointLights::from_track(data, nodes, directionals),
        })
    }

    /// [`Self::from_track`] of a `track.vex` file, `None` too where it will not parse.
    #[must_use]
    pub fn from_vex(data: &[u8]) -> Option<Self> {
        Self::from_track(data, &vex::nodes(data).ok()?)
    }

    /// Colours the hull's extra pass with the circuit's own light, where the craft's title does
    /// (`oag_title::Looks::hull_shine_lit`); without this call it is drawn white.
    pub fn light_shine(&mut self, data: &[u8], nodes: &[vex::Node]) {
        self.points.pass = oag_mesh::hull_lights::HullPassColour::from_track(data, nodes);
    }

    /// How many of the circuit's directional lights are on.
    #[must_use]
    pub fn directionals(&self) -> usize {
        directionals(&self.lights)
    }

    /// The light on a craft at `at` under the four spline `scale` bytes
    /// ([`light_scale`]; `[255; 4]` where the course has not located it), with the scenery
    /// clock at `seconds`.
    #[must_use]
    pub fn craft_light(&self, scale: [u8; 4], at: [f32; 3], seconds: f32) -> CraftLight {
        let [ambient_scale, directional_scale, point, spot] = scale;
        // The rig holds the bare bytes.
        let scaled = |colour: [f32; 4], scale: u8| {
            [0, 1, 2].map(|k| ge_byte((colour[k] * 255.0 + 0.5) as u8, u16::from(scale)))
        };
        let mut out = CraftLight {
            ambient: scaled(self.lights.ambient, ambient_scale),
            ..CraftLight::default()
        };
        let on = (self.lights.direction.iter().zip(self.lights.diffuse))
            .filter(|(direction, _)| direction[3] > 0.5)
            .map(|(&[x, y, z, _], colour)| Directed {
                towards: [x, y, z],
                colour: scaled(colour, directional_scale),
            });
        let points = (self.points.at(at, seconds, [point, spot]))
            .into_iter()
            .filter(|slot| *slot != [0.0; 4])
            .map(|[x, y, z, packed]| {
                let packed = packed as u32;
                Directed {
                    towards: [x, y, z],
                    colour: [0, 8, 16].map(|shift| ((packed >> shift) & 255) as f32 / 255.0),
                }
            });
        for light in on.chain(points).take(HULL_LIGHTS) {
            out.lights[out.count] = light;
            out.count += 1;
        }
        out
    }
}

fn directionals(lights: &HullLights) -> usize {
    lights.direction.iter().filter(|d| d[3] > 0.5).count()
}

/// The four spline light-scale bytes under the craft in `slot`, which is at `at`, or `None`
/// for a circuit with no course or a craft it cannot place.
///
/// The standing's ring index where a tick has set one, else `before` (a caller's own earlier
/// fix), else a search of the whole course: a posed capture runs no tick, and a race's first
/// frame is drawn before its first. Read only, the standing is simulation state.
#[must_use]
pub fn light_scale(
    core: &SimRace,
    slot: usize,
    at: Vec3,
    before: Option<usize>,
) -> Option<[u8; 4]> {
    let course = core.sim.course.as_deref()?;
    let index = match core.sim.world.ships[slot].standing.course_index {
        Some(index) => index as usize,
        None => match before {
            Some(index) => index,
            None => search(core, at)?,
        },
    };
    course.light_scale_at(index, at)
}

/// The ring index under `at` by a search of the whole course.
fn search(core: &SimRace, at: Vec3) -> Option<usize> {
    let course = core.sim.course.as_deref()?;
    Some(course.locate(at, None)?.index)
}

/// Where each craft stands on the course before the first tick has said, for
/// [`light_scale`]'s `before`: a search of the whole course, too dear for every picture.
#[must_use]
pub fn located(core: &SimRace) -> [Option<usize>; MAX_SHIPS] {
    core::array::from_fn(|slot| search(core, core.sim.world.ships[slot].physics.body.position))
}

#[cfg(test)]
mod tests;
