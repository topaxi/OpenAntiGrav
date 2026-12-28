//! Where a whole pool's particles are, so that one out of sight costs a view no walk over them.
//!
//! The box is made while [`System::advance`] moves the particles and holds for any camera, so
//! for both eyes and for a look back. It holds each particle's quad with its size and the length
//! of its streak, as wide as [`ViewCone::sees_particle`] takes it: a pool this drops is one that
//! test drops every particle of. Whatever moves or resizes a particle outside a tick sets
//! [`Bounds::Unknown`], which every view sees.
//!
//! A size is bounded by the range and the keys of the file's own track, so a mod's effect is
//! held like a disc's, and one of endless size or in no real place is always seen.

use oag_core::math::Vec3;
use oag_pob::{Channel, ChannelMode};

use super::near::MOST_REACH;
use super::{Effect, Particle, System, ViewCone};

/// The box of a pool's particles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Bounds {
    /// Not known: seen by every view.
    Unknown,
    /// No particle.
    Nothing,
    Box {
        low: Vec3,
        high: Vec3,
    },
}

/// The largest half size `channel` gives a particle at any age.
pub(super) fn largest_size(channel: &Channel) -> f32 {
    let at = |value: f32| (channel.lo + (channel.hi - channel.lo) * value).abs();
    let ends = channel.lo.abs().max(channel.hi.abs());
    match channel.mode {
        ChannelMode::Random | ChannelMode::Constant => ends,
        ChannelMode::Keyframed | ChannelMode::Unknown(_) => channel
            .keys
            .iter()
            .fold(ends, |most, &(_, value)| most.max(at(value))),
    }
}

impl Bounds {
    /// Widens the box by a particle of at most `half` half a size.
    pub(super) fn take(&mut self, particle: &Particle, half: f32) {
        let middle = (particle.position + particle.origin) * 0.5;
        let apart = (particle.position - particle.origin).abs();
        // The sum of the sides is never less than the length, and needs no root.
        let radius = (apart.x + apart.y + apart.z) * 0.5 + half.abs() * MOST_REACH;
        if !(middle.is_finite() && radius.is_finite()) {
            *self = Self::Unknown;
        }
        let (near, far) = (middle - Vec3::splat(radius), middle + Vec3::splat(radius));
        *self = match *self {
            Self::Unknown => Self::Unknown,
            Self::Nothing => Self::Box {
                low: near,
                high: far,
            },
            Self::Box { low, high } => Self::Box {
                low: low.min(near),
                high: high.max(far),
            },
        };
    }

    /// Whether `cone` can see any of it.
    pub(super) fn seen_by(self, cone: &ViewCone) -> bool {
        match self {
            Self::Unknown => true,
            Self::Nothing => false,
            Self::Box { low, high } => {
                let across = (high - low) * 0.5;
                // A little over, so that rounding cannot drop what the particle's own test keeps.
                cone.sees((low + high) * 0.5, across.length() * 1.001 + 0.01)
            }
        }
    }
}

/// How many largest sizes a pool keeps: emitters past it share a place, which holds the larger.
pub(super) const SIZES: usize = 8;

/// Where the largest size of emitter `spec` is kept.
pub(super) fn size_place(spec: u16) -> usize {
    usize::from(spec) % SIZES
}

impl System {
    /// Takes the largest sizes of `effect`'s emitters. Once as it starts: a track that repeats
    /// over a particle's life has hundreds of keys.
    pub(super) fn measure(&mut self, effect: &Effect) {
        if self.live == 0 {
            self.largest = [0.0; SIZES];
        }
        for (spec, emitter) in (0..).zip(&effect.emitters) {
            let kept = &mut self.largest[size_place(spec)];
            *kept = kept.max(largest_size(&emitter.size));
        }
    }

    /// Whether `cone`, where a view has one, can see any of this pool.
    pub(super) fn in_sight(&self, cone: Option<&ViewCone>) -> bool {
        cone.is_none_or(|cone| self.bounds.seen_by(cone))
    }
}

#[cfg(test)]
mod tests;
