//! A hue swap: [`Tint`], and [`Effect::tinted`].
//!
//! A mod effect that asks for the colour of what it was fired from (`tint = "trail"`,
//! `docs/formats/mod-effect.md`) is authored in one hue and redrawn in another. A plain multiply by
//! the new colour would only darken an additive core, so the swap keeps each colour's luminance and
//! the strength of its chroma and replaces the chroma's direction: a white or grey stays as it was,
//! a saturated colour keeps its brightness and takes the new hue. Only the colour table is changed;
//! a sprite's own colour still multiplies in.

use super::Effect;

/// Rec. 709 luma weights; they sum to 1, so a chroma vector (rgb minus its luma) has none.
const LUMA: [f32; 3] = [0.2126, 0.7152, 0.0722];

fn luma(rgb: [f32; 3]) -> f32 {
    rgb[0] * LUMA[0] + rgb[1] * LUMA[1] + rgb[2] * LUMA[2]
}

/// A hue to draw in instead of the authored one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tint {
    /// The target colour's chroma direction: unit length, zero luma. All zero for a grey
    /// target, which desaturates.
    direction: [f32; 3],
}

impl Tint {
    /// The tint toward `colour`'s hue. Only the hue is read: its brightness and its strength of
    /// colour are not, so `[0.0, 0.03, 0.5]` and `[0.0, 0.3, 5.0]` are the same tint.
    #[must_use]
    pub fn towards(colour: [f32; 3]) -> Self {
        let y = luma(colour);
        let chroma = [colour[0] - y, colour[1] - y, colour[2] - y];
        let length = (chroma[0] * chroma[0] + chroma[1] * chroma[1] + chroma[2] * chroma[2]).sqrt();
        let direction = if length > 1e-6 {
            [chroma[0] / length, chroma[1] / length, chroma[2] / length]
        } else {
            [0.0; 3]
        };
        Self { direction }
    }

    /// `rgb` with the same luminance and the same chroma magnitude along the tint's direction.
    ///
    /// A channel that would go negative (a subtraction in an additive blend) shrinks the chroma
    /// instead of being clamped, which would move the luminance. A palette entry may exceed 1
    /// (an emitter's gain), so there is no ceiling.
    #[must_use]
    pub fn apply(self, rgb: [f32; 3]) -> [f32; 3] {
        let y = luma(rgb);
        let chroma = [rgb[0] - y, rgb[1] - y, rgb[2] - y];
        let mut strength =
            (chroma[0] * chroma[0] + chroma[1] * chroma[1] + chroma[2] * chroma[2]).sqrt();
        let floor = self.direction.iter().copied().fold(0.0, f32::min);
        if floor < 0.0 && y > 0.0 {
            strength = strength.min(y / -floor);
        }
        [
            y + strength * self.direction[0],
            y + strength * self.direction[1],
            y + strength * self.direction[2],
        ]
    }
}

impl Effect {
    /// A copy of this effect with the colour table of each emitter marked in `emitters` drawn in
    /// `tint`'s hue at its own brightness. Sprites are left as they are.
    #[must_use]
    pub fn tinted(&self, emitters: &[bool], tint: Tint) -> Self {
        let mut out = self.clone();
        for (spec, marked) in out.emitters.iter_mut().zip(emitters) {
            if !marked {
                continue;
            }
            for entry in spec.palette.iter_mut() {
                let [r, g, b] = tint.apply([entry[0], entry[1], entry[2]]);
                entry[..3].copy_from_slice(&[r, g, b]);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIOLET: [f32; 3] = [1.432, 0.855, 1.812];

    /// Only a marked emitter's table is redrawn, its alpha and the sprite untouched.
    #[test]
    fn only_a_marked_emitter_takes_the_hue_in_its_table() {
        let target = Tint::towards(VIOLET);
        let mut effect = (*crate::psys::tests::effect("blue", false, 1.0)).clone();
        effect.emitters.push(effect.emitters[0].clone());
        for spec in &mut effect.emitters {
            *spec.palette = [[0.6, 0.5, 1.0, 0.75]; 256];
        }

        let out = effect.tinted(&[true, false], target);

        let [r, g, b, a] = out.emitters[0].palette[0];
        assert_eq!([r, g, b], target.apply([0.6, 0.5, 1.0]));
        assert!(r > g, "red above green: purple, not cyan-blue");
        assert_eq!(a, 0.75, "alpha untouched");
        assert_eq!(out.emitters[1].palette[0], [0.6, 0.5, 1.0, 0.75]);
    }

    #[test]
    fn white_and_grey_stay_as_they_were() {
        let tint = Tint::towards(VIOLET);
        for grey in [[1.0; 3], [0.4; 3], [2.5; 3], [0.0; 3]] {
            let out = tint.apply(grey);
            for c in 0..3 {
                assert!((out[c] - grey[c]).abs() < 1e-5, "{grey:?} -> {out:?}");
            }
        }
    }

    #[test]
    fn a_blue_takes_the_target_hue_at_equal_luminance() {
        let blue = [0.1, 0.2, 1.0];
        let out = Tint::towards(VIOLET).apply(blue);
        assert!((luma(out) - luma(blue)).abs() < 1e-5, "{out:?}");
        assert!(out.iter().all(|c| *c >= 0.0), "{out:?}");
        // The chroma now points the way the target's does: red up, green down, blue up.
        let y = luma(out);
        let target = Tint::towards(VIOLET).direction;
        let chroma = [out[0] - y, out[1] - y, out[2] - y];
        let dot: f32 = (0..3).map(|c| chroma[c] * target[c]).sum();
        let length = chroma.iter().map(|c| c * c).sum::<f32>().sqrt();
        assert!((dot - length).abs() < 1e-4, "{chroma:?} vs {target:?}");
    }

    #[test]
    fn two_targets_of_one_hue_are_one_tint_and_two_hues_are_not() {
        let (small, large) = (
            Tint::towards([0.0, 0.03, 0.5]).direction,
            Tint::towards([0.0, 0.3, 5.0]).direction,
        );
        assert!(
            (0..3).all(|c| (small[c] - large[c]).abs() < 1e-5),
            "{small:?} {large:?}"
        );
        let blue = [0.1, 0.2, 1.0];
        assert_ne!(
            Tint::towards([1.0, 0.1, 0.1]).apply(blue),
            Tint::towards([0.1, 1.0, 0.1]).apply(blue)
        );
    }

    #[test]
    fn a_dark_vertex_shrinks_its_chroma_rather_than_going_negative() {
        let out = Tint::towards([1.0, 0.0, 0.0]).apply([0.0, 0.0, 0.2]);
        assert!(out.iter().all(|c| *c >= -1e-6), "{out:?}");
        assert!((luma(out) - luma([0.0, 0.0, 0.2])).abs() < 1e-5);
    }
}
