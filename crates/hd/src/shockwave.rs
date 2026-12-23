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
    // The Bomb's two rings (`0x0099455c`, `0x009945cc`) and the Plasma blast's
    // (`0x009940a0`, `0x00994110`, whose depth biases are 0.2 and 0.4) are left out: drawn, the
    // Bomb's brighten a sky the original leaves clear and the Plasma's are whiter inside than the
    // original's (`plasma.md`, "What `Shockwave_Draw` hands a blast slot").
    bomb: &[],
    plasma_hit: &[],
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
