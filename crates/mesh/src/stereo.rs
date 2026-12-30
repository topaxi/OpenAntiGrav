//! Stereo 3D's eye law: two eyes from the game camera, parallel, each offset along the view's x
//! axis by `A` and its image shifted by `B` in clip space (ADR-0129 decisions 1 and 4;
//! `docs/rendering/stereo.md`, "The law lane 5b implements"). The pair comes from the title
//! (`oag_title::Looks::stereo`), scaled by the `3D Power` option and the screen width.
//!
//! [`Eye::view`] and [`Eye::projection`] are the only places an eye's matrices are made: the
//! frame plan holds what they return, and `RaceView` draws with the same, so the two agree to
//! the bit.

use oag_core::math::{Mat4, Vec3};

/// The original's fallback screen width when the TV reports none, in millimetres
/// (`docs/rendering/stereo.md`, "Screen width on a desktop").
pub const DEFAULT_SCREEN_WIDTH_MM: f32 = 900.0;

/// The interocular distance the law's constants encode, in millimetres.
const INTEROCULAR_MM: f32 = 65.0;

/// The constant the projection pair is multiplied by: 65 mm over the 900 mm fallback width.
const B_SCALE: f32 = INTEROCULAR_MM / 900.0;

/// What the player chose: how strong the depth is and how wide the screen is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Strength {
    /// `3D Power`, 0 to 100. 0 draws two equal eyes.
    pub power_percent: f32,
    /// The screen's width in millimetres; anything up to 1950 mm scales by 1.
    pub screen_width_mm: f32,
}

impl Default for Strength {
    fn default() -> Self {
        Self {
            power_percent: 100.0,
            screen_width_mm: DEFAULT_SCREEN_WIDTH_MM,
        }
    }
}

/// One camera kind's pair after the law: the view offset `a` and the clip shift `b`, both
/// unsigned.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EyePair {
    pub a: f32,
    pub b: f32,
}

/// 02.51's per-frame law (`docs/rendering/stereo.md`, "02.51's eye law"): `p = power / 100`,
/// `s = min(1, 65 / (width / 30))`, `A = s * clamp(4p/3) * base.a`,
/// `B = s * clamp(p) * (65 / 900) * base.b`.
#[must_use]
pub fn pair(base: oag_title::EyeBase, strength: Strength) -> EyePair {
    let p = strength.power_percent * 0.01;
    let s = strength.width_factor();
    let c4 = (4.0 * p / 3.0).clamp(0.0, 1.0);
    EyePair {
        a: s * c4 * base.a,
        b: strength.depth_share() * B_SCALE * base.b,
    }
}

impl Strength {
    /// `s`: what a screen wider than the law's interocular distance allows for scales by.
    fn width_factor(self) -> f32 {
        let per_30 = self.screen_width_mm / 30.0;
        if per_30 >= INTEROCULAR_MM {
            INTEROCULAR_MM / per_30
        } else {
            1.0
        }
    }

    /// How much of a depth authored for `3D Power` 100 is drawn: what the projection pair is
    /// scaled by, for a flat layer moved between the eyes rather than a camera.
    #[must_use]
    pub fn depth_share(self) -> f32 {
        self.width_factor() * (self.power_percent * 0.01).clamp(0.0, 1.0)
    }
}

/// Which eye: the left is drawn first and is eye 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    pub const BOTH: [Self; 2] = [Self::Left, Self::Right];

    /// The index of this eye's view in the frame plan.
    #[must_use]
    pub fn index(self) -> usize {
        match self {
            Self::Left => 0,
            Self::Right => 1,
        }
    }

    /// `e`: +1 for the left eye, -1 for the right (`stereo.md`, "Signs").
    fn sign(self) -> f32 {
        match self {
            Self::Left => 1.0,
            Self::Right => -1.0,
        }
    }
}

/// One eye of a stereo frame: which, and the pair it is offset by.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Eye {
    pub side: Side,
    pub pair: EyePair,
}

impl Eye {
    /// `view` moved by `e * A` along its own x: the left eye's world moves right, so its
    /// camera sits to the left.
    #[must_use]
    pub fn view(&self, view: Mat4) -> Mat4 {
        Mat4::from_translation(Vec3::new(self.side.sign() * self.pair.a, 0.0, 0.0)) * view
    }

    /// `projection` shifted by `-e * B` in clip x, times `w`: the left eye's image moves left,
    /// so the far field is uncrossed and sits `2 * B` of the half-width apart.
    #[must_use]
    pub fn projection(&self, projection: Mat4) -> Mat4 {
        Mat4::from_translation(Vec3::new(-self.side.sign() * self.pair.b, 0.0, 0.0)) * projection
    }

    /// `view_projection` of a camera standing at the origin and looking down `-Z`, as a
    /// selection screen's craft is posed, through this eye: the offset goes in the view, which
    /// is the identity, and the shift after the projection.
    #[must_use]
    pub fn through(&self, view_projection: Mat4) -> Mat4 {
        self.projection(view_projection) * self.view(Mat4::IDENTITY)
    }
}

/// Both eyes of `pair`, in eye order.
#[must_use]
pub fn eyes(pair: EyePair) -> [Eye; 2] {
    Side::BOTH.map(|side| Eye { side, pair })
}

#[cfg(test)]
mod tests {
    use super::*;
    use oag_core::math::Vec4;

    const HD_RACE: oag_title::EyeBase = oag_title::EyeBase { a: 0.12, b: 0.5625 };

    #[test]
    fn hd_race_camera_at_full_power_is_the_measured_pair() {
        let pair = pair(HD_RACE, Strength::default());
        assert!((pair.a - 0.12).abs() < 1e-7, "{pair:?}");
        assert!((pair.b - 0.040625).abs() < 1e-7, "{pair:?}");
    }

    #[test]
    fn power_shrinks_b_linearly_and_a_only_below_75_percent() {
        let at = |power_percent| {
            pair(
                HD_RACE,
                Strength {
                    power_percent,
                    ..Strength::default()
                },
            )
        };
        assert_eq!(at(0.0), EyePair { a: 0.0, b: 0.0 });
        assert!((at(75.0).a - 0.12).abs() < 1e-6);
        assert!((at(50.0).a - 0.08).abs() < 1e-6);
        assert!((at(50.0).b - 0.040625 / 2.0).abs() < 1e-6);
    }

    #[test]
    fn a_screen_past_1950_mm_scales_both() {
        let wide = pair(
            HD_RACE,
            Strength {
                power_percent: 100.0,
                screen_width_mm: 3900.0,
            },
        );
        assert!((wide.a - 0.06).abs() < 1e-6, "{wide:?}");
        assert!((wide.b - 0.040625 / 2.0).abs() < 1e-6, "{wide:?}");
    }

    /// A point far down the view axis lands `2 * B * 640` pixels apart across a 1280-wide
    /// picture, the left eye's to the left: about 52 px for HD's race camera
    /// (`stereo.md`, "The check against the capture").
    #[test]
    fn far_field_disparity_is_two_b_of_the_half_width_uncrossed() {
        let pair = pair(HD_RACE, Strength::default());
        // A right-handed perspective, `w = -z`, 1.0 near.
        let projection = Mat4::from_cols(
            Vec4::new(1.0, 0.0, 0.0, 0.0),
            Vec4::new(0.0, 1.78, 0.0, 0.0),
            Vec4::new(0.0, 0.0, -1.0, -1.0),
            Vec4::new(0.0, 0.0, -2.0, 0.0),
        );
        let far = Vec4::new(0.0, 0.0, -1.0e5, 1.0);
        let column = |eye: Eye| {
            let clip = eye.projection(projection) * eye.view(Mat4::IDENTITY) * far;
            (clip.x / clip.w + 1.0) * 640.0
        };
        let [left, right] = eyes(pair).map(column);
        let disparity = right - left;
        assert!(
            (disparity - 2.0 * 0.040625 * 640.0).abs() < 0.1,
            "{disparity}"
        );
        assert!((disparity - 52.0).abs() < 0.1, "{disparity}");
    }

    /// Red if a selection screen's craft loses its depth: both eyes see a point at
    /// `A * m00 / B` where the mono camera does, and a nearer one crosses them.
    #[test]
    fn a_posed_craft_stands_in_depth() {
        let pair = EyePair { a: 0.2, b: 0.02 };
        let camera = oag_core::math::camera::perspective(1.0, 1.5, 1.0, 100.0);
        let far = pair.a * camera.to_cols_array_2d()[0][0] / pair.b;
        let across = |depth: f32| {
            let [left, right] = eyes(pair).map(|eye| {
                let at = eye.through(camera) * Vec4::new(0.0, 0.0, -depth, 1.0);
                at.x / at.w
            });
            right - left
        };
        assert!(across(far).abs() < 1e-6, "{}", across(far));
        assert!(across(far * 0.5) < -1e-3 && across(far * 2.0) > 1e-3);
    }
}
