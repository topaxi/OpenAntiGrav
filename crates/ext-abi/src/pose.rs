//! Where each craft is and which way it moves: the fourth per-craft record, after the options.
//! Copies of the body the simulation holds at the end of the tick the call follows, as
//! `f32` triples in world units; an empty slot's record is zero (check the active mask).

use crate::{MAX_CRAFTS, get_u32, put_u32};

/// Where the pose records start: after the options.
pub const POSE_AT: usize = crate::OPTIONS_AT + crate::OPTIONS_LEN;
/// One pose record: position, forward, up and velocity, three `f32` each.
pub const POSE_LEN: usize = 48;
/// Within a pose record: the world position.
pub const POSE_POSITION: usize = 0;
/// Within a pose record: the heading, a unit vector along the craft's forward axis.
pub const POSE_FORWARD: usize = 12;
/// Within a pose record: the craft's up axis, a unit vector.
pub const POSE_UP: usize = 24;
/// Within a pose record: the linear velocity, units a second.
pub const POSE_VELOCITY: usize = 36;

const _: () = assert!(POSE_AT + POSE_LEN * MAX_CRAFTS <= crate::IO_LEN);

/// One slot's body, as the simulation holds it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Pose {
    /// The world position.
    pub position: [f32; 3],
    /// The heading: the craft's forward axis.
    pub forward: [f32; 3],
    /// The craft's up axis.
    pub up: [f32; 3],
    /// The linear velocity, units a second.
    pub velocity: [f32; 3],
}

fn put_triple(record: &mut [u8; POSE_LEN], at: usize, v: [f32; 3]) {
    for (i, x) in v.into_iter().enumerate() {
        put_u32(record, at + 4 * i, x.to_bits());
    }
}

fn get_triple(record: &[u8; POSE_LEN], at: usize) -> [f32; 3] {
    [0, 1, 2].map(|i| f32::from_bits(get_u32(record, at + 4 * i)))
}

impl Pose {
    /// The record.
    #[must_use]
    pub fn encode(&self) -> [u8; POSE_LEN] {
        let mut record = [0; POSE_LEN];
        put_triple(&mut record, POSE_POSITION, self.position);
        put_triple(&mut record, POSE_FORWARD, self.forward);
        put_triple(&mut record, POSE_UP, self.up);
        put_triple(&mut record, POSE_VELOCITY, self.velocity);
        record
    }

    /// The pose a record describes.
    #[must_use]
    pub fn decode(record: &[u8; POSE_LEN]) -> Self {
        Self {
            position: get_triple(record, POSE_POSITION),
            forward: get_triple(record, POSE_FORWARD),
            up: get_triple(record, POSE_UP),
            velocity: get_triple(record, POSE_VELOCITY),
        }
    }
}

/// A pose with every field distinct, for the layout fold and the round trip.
#[cfg(test)]
pub(crate) fn sample() -> Pose {
    Pose {
        position: [120.5, -3.25, 4096.0],
        forward: [0.0, 0.5, -0.75],
        up: [0.25, 1.0, 0.0],
        velocity: [-310.0, 2.5, 88.125],
    }
}

/// The section's offsets, for the layout fold.
#[cfg(test)]
pub(crate) fn layout_words() -> [u32; 6] {
    [
        POSE_AT,
        POSE_LEN,
        POSE_POSITION,
        POSE_FORWARD,
        POSE_UP,
        POSE_VELOCITY,
    ]
    .map(|at| at as u32)
}

#[test]
fn a_pose_decodes_to_what_was_encoded() {
    assert_eq!(Pose::decode(&sample().encode()), sample());
}
