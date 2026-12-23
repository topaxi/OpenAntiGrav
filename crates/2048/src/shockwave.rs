//! 2048's shockwave rings: the parameter blocks its executable fills
//! (`docs/ghidra/functions/vita-2048-eu-v104/bomb-and-hit-effects.md`, "The shockwave ring").

use oag_title::Origin;
use oag_title::shockwave::{QuakeRings, Shape, Shockwave, Shockwaves};

const WHITE: [f32; 3] = [1.0; 3];

const fn shape(dist: [f32; 2], radii: [f32; 4], colour: [f32; 3]) -> Shape {
    Shape {
        dist,
        radii,
        colour,
    }
}

/// The wide thin ring of the Bomb's second block, which the Plasma's hit repeats.
const THIN: [f32; 4] = [63.33, 64.0, 65.33, 66.66];

/// The blocks, at `0x818ab978`, `0x818ab9e8`, `0x818aea18`, `0x818ad8d0`, `0x818ad940`,
/// `0x81948d58`, `0x81949688` and `0x8151fd10`.
pub static SHOCKWAVES: Shockwaves = Shockwaves {
    bomb: &[
        Shockwave {
            from: shape([0.0, 4.0], [0.0; 4], [1.0, 0.9, 1.0]),
            to: shape([0.0, 4.0], [16.66, 33.33, 33.33, 53.33], WHITE),
            delay: 0.0,
            life: 1.3,
            fade_in: 0.1,
            fade_out: 0.3,
            alpha: 0.5,
            ease_radii: 5.0,
            ease_dist: 0.9,
            ease_colour: 2.0,
            depth_bias: 0.0,
        },
        Shockwave {
            from: shape([0.0, 3.0], [0.0, 1.0, 2.0, 3.0], WHITE),
            to: shape([0.0, 0.0], THIN, WHITE),
            delay: 0.0,
            life: 1.3,
            fade_in: 0.0,
            fade_out: 1.0,
            alpha: 0.75,
            ease_radii: 1.5,
            ease_dist: 0.9,
            ease_colour: 2.0,
            depth_bias: 0.0,
        },
    ],
    plasma_hit: &[Shockwave {
        from: shape([0.0, 3.0], [0.0, 1.0, 2.0, 3.0], [0.5, 0.75, 1.0]),
        to: shape([0.0, 0.0], THIN, [0.0, 0.25, 1.0]),
        delay: 0.05,
        life: 0.65,
        fade_in: 0.0,
        fade_out: 0.375,
        alpha: 0.75,
        ease_radii: 1.5,
        ease_dist: 0.9,
        ease_colour: 2.0,
        depth_bias: 0.0,
    }],
    plasma_launch: [
        launch([0.0, 4.0, 4.0, 5.0], [0.0, 1.0, 1.0, 5.0]),
        launch([0.0, 0.5, 0.5, 1.5], [0.0, 1.0, 1.0, 1.5]),
    ],
    quake: Some(QuakeRings {
        ring: Shockwave {
            from: shape([0.1, 0.0], [0.0, 0.0, 8.0, 16.0], WHITE),
            to: shape([0.1, 0.0], [0.0, 0.0, 0.0, 16.0], WHITE),
            delay: 0.0,
            life: 1.0,
            fade_in: 0.0,
            fade_out: 0.2,
            alpha: 1.0,
            ease_radii: 1.0,
            ease_dist: 1.0,
            ease_colour: 2.0,
            depth_bias: 0.6,
        },
        every: 0.1,
        height: 3.0,
    }),
    absorb: Some(Shockwave {
        from: shape([0.0, 0.0], [0.0, 0.75, 0.75, 1.0], WHITE),
        to: shape([-1.0, -1.0], [0.0, 0.2, 0.2, 0.2], WHITE),
        delay: 0.0,
        life: 0.6,
        fade_in: 0.2,
        fade_out: 0.2,
        alpha: 1.0,
        ease_radii: 0.1,
        ease_dist: 0.6,
        ease_colour: 2.0,
        depth_bias: 0.6,
    }),
    craft_end: Some(Shockwave {
        from: shape([1.0, 1.0], [0.0; 4], WHITE),
        to: shape([1.0, 1.0], [10.0, 20.0, 30.0, 40.0], WHITE),
        delay: 0.0,
        life: 3.0,
        fade_in: 0.0,
        fade_out: 0.2,
        alpha: 1.0,
        ease_radii: 1.2,
        ease_dist: 3.0,
        ease_colour: 1.0,
        depth_bias: -1.0,
    }),
    origin: Origin::Measured,
};

const fn launch(from: [f32; 4], to: [f32; 4]) -> Shockwave {
    Shockwave {
        from: shape([0.0, -1.0], from, WHITE),
        to: shape([1.0, -2.5], to, [1.0, 0.8, 1.0]),
        delay: 0.0,
        life: 1.2,
        fade_in: 0.3,
        fade_out: 0.3,
        alpha: 1.0,
        ease_radii: 0.7,
        ease_dist: 0.4,
        ease_colour: 0.7,
        depth_bias: 0.1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn radii(ring: &Shockwave, elapsed: f32) -> [f32; 4] {
        ring.at(elapsed).expect("live").shape.radii
    }

    /// The Bomb's first ring is at its full size long before its end, the second grows on.
    #[test]
    fn the_bombs_rings_grow_by_their_own_exponents() {
        let [wide, thin] = SHOCKWAVES.bomb else {
            panic!("two rings")
        };
        assert_eq!(radii(wide, 0.0), [0.0; 4]);
        assert_eq!(radii(thin, 0.0), [0.0, 1.0, 2.0, 3.0]);
        // Half of 1.3 s: `0.5^(1/5)` and `0.5^(1/1.5)` of the way.
        let close = |got: [f32; 4], want: [f32; 4]| {
            let off = got.iter().zip(want).any(|(g, w)| (g - w).abs() > 0.01);
            assert!(!off, "{got:?}, the block says {want:?}");
        };
        close(radii(wide, 0.65), [14.503, 29.015, 29.015, 46.427]);
        close(radii(thin, 0.65), [39.896, 40.688, 41.896, 43.104]);
        // `dist2` of the thin one closes: `3 * (1 - 0.5^(1/0.9))`.
        let dist = thin.at(0.65).expect("live").shape.dist;
        assert!((dist[1] - 1.6111).abs() < 1e-3, "{dist:?}");
    }

    #[test]
    fn a_ring_fades_in_and_out_around_its_alpha() {
        let [wide, thin] = SHOCKWAVES.bomb else {
            panic!("two rings")
        };
        let alpha = |ring: &Shockwave, elapsed| ring.at(elapsed).map(|now| now.alpha);
        assert_eq!(alpha(wide, 0.0), Some(0.0));
        assert!((alpha(wide, 0.05).unwrap() - 0.25).abs() < 1e-5);
        assert_eq!(alpha(wide, 0.5), Some(0.5));
        assert!((alpha(wide, 1.15).unwrap() - 0.25).abs() < 1e-5);
        assert_eq!(alpha(thin, 0.0), Some(0.75), "no fade in");
        assert!((alpha(thin, 0.8).unwrap() - 0.375).abs() < 1e-5);
        assert_eq!(alpha(thin, 1.31), None);
    }

    #[test]
    fn the_plasmas_hit_waits_for_its_delay() {
        let hit = &SHOCKWAVES.plasma_hit[0];
        assert_eq!(hit.at(0.04), None);
        assert_eq!(radii(hit, 0.05), [0.0, 1.0, 2.0, 3.0]);
        assert_eq!(hit.at(0.71), None);
    }
}
