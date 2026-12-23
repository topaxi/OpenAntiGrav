//! HD / Fury's shockwave rings: the blocks its Plasma and Bomb hand `Shockwave_Add` and
//! `Shockwave_AddAt`, read live on RPCS3
//! (`docs/ghidra/functions/ps3-hdfury-eu/plasma.md`, "The blocks, read live").

use oag_title::Origin;
use oag_title::shockwave::{Shape, Shockwave, Shockwaves};

const WHITE: [f32; 3] = [1.0; 3];

const fn shape(dist: [f32; 2], radii: [f32; 4], colour: [f32; 3]) -> Shape {
    Shape {
        dist,
        radii,
        colour,
    }
}

/// The blocks at `0x00993e54`, `0x00993ec4`, `0x009940a0`, `0x00994110`, `0x0099455c` and
/// `0x009945cc`. The Quake's, the Absorb's and the craft end's blocks are not read.
pub static SHOCKWAVES: Shockwaves = Shockwaves {
    bomb: [
        Shockwave {
            from: shape([0.0, 4.0], [0.0; 4], [1.0, 0.9, 1.0]),
            to: shape([0.0, 4.0], [16.66, 33.33, 33.33, 53.33], WHITE),
            delay: 0.0,
            life: 1.3,
            fade_in: 0.1,
            fade_out: 0.3,
            alpha: 1.0,
            ease_radii: 5.0,
            ease_dist: 0.9,
            ease_colour: 2.0,
            depth_bias: 0.0,
        },
        Shockwave {
            from: shape([0.0, 3.0], [0.0, 1.0, 2.0, 3.0], WHITE),
            to: shape([0.0, 0.0], [63.33, 64.0, 65.33, 66.66], WHITE),
            delay: 0.0,
            life: 1.3,
            fade_in: 0.0,
            fade_out: 1.0,
            alpha: 1.0,
            ease_radii: 1.5,
            ease_dist: 0.9,
            ease_colour: 2.0,
            depth_bias: 0.0,
        },
    ],
    plasma_hit: &[
        Shockwave {
            from: shape([0.0, 0.0], [0.0, 25.0, 25.0, 30.0], [1.0, 0.7, 1.0]),
            to: shape([-20.0, -20.0], [0.0, 1.0, 1.0, 30.0], [1.0, 0.7, 1.0]),
            delay: 0.0,
            life: 1.5,
            fade_in: 1.3,
            fade_out: 0.1,
            alpha: 1.0,
            ease_radii: 1.0,
            ease_dist: 0.07,
            ease_colour: 2.0,
            depth_bias: 0.0,
        },
        Shockwave {
            from: shape([0.0, 20.0], [0.0; 4], [1.0, 0.9, 1.0]),
            to: shape([0.0, 0.0], [25.0, 50.0, 50.0, 80.0], WHITE),
            delay: 0.0,
            life: 1.3,
            fade_in: 0.2,
            fade_out: 0.3,
            alpha: 1.0,
            ease_radii: 5.0,
            ease_dist: 0.9,
            ease_colour: 2.0,
            depth_bias: 0.0,
        },
    ],
    plasma_launch: [
        launch([0.0, 4.0, 4.0, 5.0], [0.0, 1.0, 1.0, 5.0]),
        launch([0.0, 0.5, 0.5, 1.5], [0.0, 1.0, 1.0, 1.5]),
    ],
    quake: None,
    absorb: None,
    craft_end: None,
    origin: Origin::Measured,
};

/// One of the Plasma's two charge rings, which differ in their radii alone.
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
