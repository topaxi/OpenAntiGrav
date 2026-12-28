//! The shadows a circuit casts on itself: its `Dynamic Shadow Occluder` hulls and the `shadow`
//! locator that says which way they fall and how dark they are.
//!
//! A `shadow` node's payload opens with the darkness as a float, and the shadow falls along the
//! negated second row of the node's world matrix. A circuit with no such node takes
//! [`DEFAULT_DIRECTION`] and [`DEFAULT_DARKNESS`]. See
//! `docs/ghidra/functions/psp-pure-usa/shadow-occluder.md`.

use oag_bytes::ByteOrder;

use crate::shadow_occluder::{DEFAULT_DARKNESS, Occluder};
use crate::vex;

/// `(1, -10, 2)` normalised: the direction the class registration writes.
pub const DEFAULT_DIRECTION: [f32; 3] = [
    f32::from_bits(0x3dc7_dd06),
    f32::from_bits(0xbf79_d448),
    f32::from_bits(0x3e47_dd06),
];

/// How far a volume starts from its hull along the direction, in units.
pub const NEAR_BIAS: f32 = 0.2;

/// The farthest a volume reaches. The original ends it at the first view plane it leaves by, so
/// every surface in view is inside its reach up to this cap.
pub const REACH: f32 = 1000.0;

/// Which way every shadow on a circuit falls and how dark it is, a craft's among them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowLight {
    /// The unit direction every shadow falls along.
    pub direction: [f32; 3],
    /// The share of a shadowed pixel's light taken away, `0..=1`.
    pub darkness: f32,
}

impl Default for ShadowLight {
    fn default() -> Self {
        Self {
            direction: DEFAULT_DIRECTION,
            darkness: DEFAULT_DARKNESS,
        }
    }
}

impl ShadowLight {
    /// What `model`'s `shadow` locator says, or `None` for a circuit with none, which takes the
    /// default.
    #[must_use]
    pub fn of_model(model: &[u8]) -> Option<Self> {
        let class = vex::classes_of(model).ok()?.shadow?;
        let nodes = vex::nodes(model).ok()?;
        let at = nodes.iter().rposition(|n| n.class_id == class)?;
        let world = vex::world_transforms(model, &nodes);
        let payload = &model[nodes[at].payload()];
        (payload.len() >= 4).then_some(())?;
        Some(Self {
            direction: falls_along(&world[at])?,
            darkness: ByteOrder::Little.f32(payload, 0),
        })
    }
}

/// What a circuit authors.
#[derive(Debug, Clone, PartialEq)]
pub struct TrackShadow {
    /// Which way its hulls' shadows fall and how dark they are.
    pub light: ShadowLight,
    /// The hulls placed in the world, under no `Anim Transform`.
    pub hulls: Vec<Occluder>,
    /// How many hulls an `Anim Transform` moves; they are not in [`Self::hulls`].
    pub moving: usize,
    /// How many payloads did not decode.
    pub unread: usize,
}

impl TrackShadow {
    /// `model`'s hulls and locator, or `None` for a file with no hull.
    #[must_use]
    pub fn of_model(model: &[u8]) -> Option<Self> {
        let classes = vex::classes_of(model).ok()?;
        let hull_class = classes.shadow_occluder?;
        let nodes = vex::nodes(model).ok()?;
        if !nodes.iter().any(|n| n.class_id == hull_class) {
            return None;
        }
        let placed = vex::anim_anchors(model, &nodes);
        let mut out = Self {
            light: ShadowLight::of_model(model).unwrap_or_default(),
            hulls: Vec::new(),
            moving: 0,
            unread: 0,
        };
        let world = vex::world_transforms(model, &nodes);
        for ((node, at), world) in nodes.iter().zip(&placed).zip(&world) {
            let payload = &model[node.payload()];
            if node.class_id == hull_class {
                if at.anchor.is_some() {
                    out.moving += 1;
                } else if let Some(hull) = Occluder::parse(payload, ByteOrder::Little) {
                    out.hulls.push(hull.placed(world));
                } else {
                    out.unread += 1;
                }
            }
        }
        Some(out)
    }

    /// What a shadowed pixel keeps: one less the darkness, which the original truncates to a byte.
    #[must_use]
    pub fn kept(&self) -> f32 {
        1.0 - (self.light.darkness.clamp(0.0, 1.0) * 255.0).trunc() / 255.0
    }
}

/// The negated second row of a locator's world matrix, normalised.
fn falls_along(world: &[f32; 16]) -> Option<[f32; 3]> {
    let down = [-world[4], -world[5], -world[6]];
    let length = down.iter().map(|x| x * x).sum::<f32>().sqrt();
    (length > 1e-6).then(|| down.map(|x| x / length))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_locator_points_its_shadow_down_its_second_row() {
        let mut world = vex::IDENTITY;
        assert_eq!(falls_along(&world), Some([0.0, -1.0, 0.0]));
        world[4] = 2.0;
        world[5] = 0.0;
        assert_eq!(falls_along(&world), Some([-1.0, 0.0, 0.0]));
        world[4] = 0.0;
        assert_eq!(falls_along(&world), None);
    }

    #[test]
    fn the_darkness_is_truncated_to_a_byte() {
        let shadow = TrackShadow {
            light: ShadowLight {
                darkness: 0.34,
                ..ShadowLight::default()
            },
            hulls: Vec::new(),
            moving: 0,
            unread: 0,
        };
        assert!((shadow.kept() - 169.0 / 255.0).abs() < 1e-6);
    }
}
