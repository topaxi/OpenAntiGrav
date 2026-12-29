//! The light a track file's side roads author, for the hull of a craft on one.
//!
//! [`oag_race::Course::light_scale_at`] reads the ring alone: a craft on the other road of a fork
//! takes the ring's nearest point, whose light can be a tunnel's under an open sky. A track file
//! has roads of its own light to choose from, so its hulls take the nearest one's
//! (`docs/formats/track-file.md`, "Hull lights"). Drawn only: the race and its hash never read it.

use oag_core::math::Vec3;
use oag_race::Course;
use oag_vex::track::{AiTrack, basis, blend_light_bytes};

/// One segment of a road: the chord of its curve and the light its four control points blend.
#[derive(Debug, Clone, PartialEq)]
struct Stretch {
    from: Vec3,
    along: Vec3,
    light: [[u8; 4]; 4],
    side: bool,
}

impl Stretch {
    /// The chord's nearest point to `at`: how far off, squared, and where along it.
    fn nearest(&self, at: Vec3) -> (f32, f32) {
        let off = at - self.from;
        let t = off.dot(self.along) / self.along.length_squared().max(f32::MIN_POSITIVE);
        let t = t.clamp(0.0, 1.0);
        ((off - self.along * t).length_squared(), t)
    }
}

/// Every road of a track that forks, empty for one that does not.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BranchLight {
    stretches: Vec<Stretch>,
}

impl BranchLight {
    /// The roads of `ai`, those `course` runs over told from the ones beside it.
    #[must_use]
    pub fn new(ai: &AiTrack, course: &Course) -> Self {
        let ring: Vec<u16> = (0..course.len())
            .filter_map(|index| course.path_of(index))
            .collect();
        let mut stretches = Vec::new();
        for (path, id) in ai.paths.iter().zip(0u16..) {
            let side = !ring.contains(&id);
            for segment in 0..path.points.len() {
                let (Some(from), Some(to), Some(light)) = (
                    path.sample(segment, 0.0),
                    path.sample(segment, 1.0),
                    path.light_controls(segment),
                ) else {
                    continue;
                };
                let from = Vec3::from_array(from.pos);
                stretches.push(Stretch {
                    from,
                    along: Vec3::from_array(to.pos) - from,
                    light,
                    side,
                });
            }
        }
        if stretches.iter().all(|stretch: &Stretch| !stretch.side) {
            return Self::default();
        }
        Self { stretches }
    }

    /// The light scale of the side road nearest to `at`, height counted, or `None` where the
    /// circuit's own ring is nearer or nothing forks.
    #[must_use]
    pub fn at(&self, at: Vec3) -> Option<[u8; 4]> {
        let mut best = (f32::INFINITY, 0.0, None);
        for stretch in &self.stretches {
            let (off, t) = stretch.nearest(at);
            if off < best.0 {
                best = (off, t, Some(stretch));
            }
        }
        let (_, t, road) = best;
        let road = road.filter(|road| road.side)?;
        Some(blend_light_bytes(&basis(t), road.light))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oag_vex::track::{Junction, Path, SplinePoint};

    const BRIGHT: u8 = 240;
    const DARK: u8 = 60;

    fn road(places: &[[f32; 3]], light: u8, ends: (usize, usize)) -> Path {
        let mut point: SplinePoint = oag_trackfile::fixture::oval().ai.paths[0].points[0];
        point.light_scale = [light; 4];
        let on = |&pos: &[f32; 3]| SplinePoint { pos, ..point };
        Path {
            points: places.iter().map(on).collect(),
            max_spacing: 40.0,
            entry: Some(ends.0),
            exit: Some(ends.1),
        }
    }

    /// A dark ring road under a bright side road that climbs `height` over it, and the rest of
    /// the lap.
    fn forked(height: f32) -> AiTrack {
        let along = |y: f32| -> Vec<[f32; 3]> {
            let arch = |x: f32| y * (std::f32::consts::PI * x / 400.0).sin();
            (0..=10)
                .map(|i| [i as f32 * 40.0, arch(i as f32 * 40.0), 0.0])
                .collect()
        };
        let back = [[440.0, 0.0, 60.0], [200.0, 0.0, 200.0], [-40.0, 0.0, 60.0]];
        AiTrack {
            version: 0x107,
            paths: vec![
                road(&along(0.0), DARK, (0, 1)),
                road(&along(height), BRIGHT, (0, 1)),
                road(&back, DARK, (1, 0)),
            ],
            junctions: vec![
                Junction {
                    prev: [Some(2), None],
                    next: [Some(0), Some(1)],
                },
                Junction {
                    prev: [Some(0), Some(1)],
                    next: [Some(2), None],
                },
            ],
        }
    }

    fn table(ai: &AiTrack) -> BranchLight {
        BranchLight::new(ai, &Course::from_track(ai, None).expect("a ring"))
    }

    #[test]
    fn a_craft_on_the_side_road_takes_its_light_and_one_under_it_the_rings() {
        let lights = table(&forked(40.0));
        let over = lights.at(Vec3::new(200.0, 42.0, 6.0)).expect("the bridge");
        // The blend truncates (`oag_vex::track::blend_light_scale`).
        assert!(
            over.iter().all(|b| (BRIGHT - 8..=BRIGHT).contains(b)),
            "{over:?}"
        );
        assert_eq!(lights.at(Vec3::new(200.0, 3.0, 6.0)), None);
        assert_eq!(lights.at(Vec3::new(200.0, 3.0, 190.0)), None);
    }

    #[test]
    fn a_track_that_never_forks_has_no_table() {
        let ai = oag_trackfile::fixture::oval().ai;
        let lights = table(&ai);
        assert_eq!(lights, BranchLight::default());
        assert_eq!(lights.at(Vec3::ZERO), None);
    }

    #[test]
    fn a_races_hull_on_the_side_road_is_drawn_in_its_light_and_the_race_never_knows() {
        let ai = forked(40.0);
        let mut view = crate::tests::fixture_view();
        view.scenery_fx.branch_light = table(&ai);
        let setup = || crate::tests::setup(oag_physics::Handling::default());
        let dressed = crate::Race::start(setup(), view, Default::default());
        let bare = crate::Race::start(setup(), crate::tests::fixture_view(), Default::default());
        let on_the_bridge = |mut race: crate::Race| {
            let body = &mut race.core.sim.world.ships[0].physics.body;
            body.position = Vec3::new(200.0, 42.0, 0.0);
            (race.ship_hull_scale(0), race.core.sim.state_hash())
        };
        let (lit, hash) = on_the_bridge(dressed);
        let (ring, plain) = on_the_bridge(bare);
        assert_ne!(lit, ring);
        assert_eq!(hash, plain);
    }
}
