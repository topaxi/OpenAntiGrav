//! The sample table of `oag_raceplay`'s `spline.rs`: `Spline::from_track`, `nearest` and
//! `track_sample`. Copied, because that file reaches the rest of the race crate.

use oag_core::math::Vec3;
use oag_vex::track::{AiTrack, Sample};

use crate::spline_table::Positions;

const STEPS_PER_SEGMENT: usize = 4;

pub struct Spline {
    samples: Vec<Sample>,
    positions: Positions,
    paths: Vec<u16>,
}

impl Spline {
    pub fn from_track(ai: &AiTrack) -> Self {
        let mut samples = Vec::new();
        let mut paths = Vec::new();
        for (index, path) in ai.paths.iter().enumerate() {
            for segment in 0..path.points.len() {
                for step in 0..STEPS_PER_SEGMENT {
                    let t = step as f32 / STEPS_PER_SEGMENT as f32;
                    if let Some(sample) = path.sample(segment, t) {
                        samples.push(sample);
                        paths.push(index as u16);
                    }
                }
            }
        }
        Self {
            positions: Positions::new(samples.iter().map(|s| Vec3::from_array(s.pos)).collect()),
            samples,
            paths,
        }
    }

    pub fn nearest(&self, position: Vec3) -> Option<(usize, &Sample, f32)> {
        let (index, distance) = self.positions.nearest(position)?;
        Some((index, &self.samples[index], distance))
    }

    pub fn sample(&self, index: usize) -> Option<&Sample> {
        self.samples.get(index)
    }

    pub fn path_of(&self, index: usize) -> Option<u16> {
        self.paths.get(index).copied()
    }

    pub fn max_half_width(&self) -> f32 {
        self.samples.iter().fold(0.0, |widest, s| {
            widest.max(s.half_width_left).max(s.half_width_right)
        })
    }

    /// The sample as the magstrip hold wants it: lifted, with its axis.
    pub fn track_sample(sample: &Sample) -> oag_physics::TrackSample {
        let down = Vec3::from_array(sample.down);
        oag_physics::TrackSample {
            position: Vec3::from_array(sample.pos) - down * oag_vex::track::HOVER_LIFT,
            down,
        }
    }
}
