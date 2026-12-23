//! Omega's shockwave rings: the parameter blocks its executable fills, patch 1.07
//! (`docs/ghidra/functions/ps4-omega-eu/shockwave.md`, "The blocks").

use oag_title::Origin;
use oag_title::shockwave::{Ripple, Ripples};

/// What the blocks differ in; the rest is one value across all of them.
const RING: Ripple = Ripple {
    strength: [0.0; 2],
    from: [0.0; 4],
    to: [0.0; 4],
    delay: 0.0,
    life: 1.0,
    fade_in: 0.0,
    fade_out: 0.1,
    alpha: 1.0,
    ease_radii: 1.5,
    ease_strength: 0.9,
    depth_bias: -1.0,
    frequency: 20.0,
    wave: 0.3,
    damping: -0.05,
};

/// The Plasma's launch pair: seen from outside and from inside the craft.
const LAUNCH: Ripple = Ripple {
    life: 1.2,
    fade_in: 0.3,
    fade_out: 0.3,
    ease_radii: 0.7,
    ease_strength: 0.4,
    ..RING
};

/// The blocks, at `0x01a86300`, `0x01a86360`, `0x01a87e80`, `0x01a88140`, `0x01a882c0`,
/// `0x01a886b0`, `0x01a88710`, `0x01a891c0`, `0x01a899a0`, `0x019b8bd0` and `0x02196170`.
pub static RIPPLES: Ripples = Ripples {
    bomb: &[
        Ripple {
            strength: [250.0; 2],
            from: [0.0, 0.5, 1.0, 1.5],
            to: [5.0, 7.0, 15.0, 17.0],
            life: 0.5,
            ease_radii: 1.0,
            wave: 0.1,
            ..RING
        },
        Ripple {
            strength: [300.0, 250.0],
            from: [0.0, 3.0, 6.0, 8.0],
            to: [25.0, 26.0, 31.0, 32.0],
            delay: 0.4,
            life: 1.3,
            fade_in: 0.15,
            fade_out: 0.25,
            wave: 0.05,
            damping: -0.06,
            ..RING
        },
    ],
    plasma_hit: &[Ripple {
        strength: [100.0; 2],
        from: [0.0, 1.0, 2.0, 3.0],
        to: [63.33, 64.0, 65.33, 66.66],
        delay: 0.05,
        frequency: 25.0,
        wave: 0.5,
        ..RING
    }],
    plasma_launch: [
        Ripple {
            strength: [30.0; 2],
            from: [0.0, 4.0, 4.0, 5.0],
            to: [0.0, 1.0, 1.0, 5.0],
            ..LAUNCH
        },
        Ripple {
            strength: [150.0; 2],
            from: [0.0, 0.5, 0.5, 1.5],
            to: [0.0, 1.0, 1.0, 1.5],
            ..LAUNCH
        },
    ],
    mine: &[Ripple {
        strength: [150.0; 2],
        from: [5.0, 7.0, 10.0, 15.0],
        to: [7.0, 12.0, 15.0, 20.0],
        delay: 0.1,
        life: 0.5,
        frequency: 25.0,
        wave: 0.05,
        damping: -0.06,
        ..RING
    }],
    rocket: &[Ripple {
        strength: [100.0; 2],
        from: [7.0, 10.0, 15.0, 20.0],
        to: [10.0, 15.0, 25.0, 30.0],
        delay: 0.1,
        life: 0.5,
        frequency: 25.0,
        wave: 0.05,
        damping: -0.06,
        ..RING
    }],
    missile: &[Ripple {
        strength: [30.0, 40.0],
        from: [0.0, 1.0, 2.0, 3.0],
        to: [15.0, 16.0, 16.0, 20.0],
        fade_out: 0.15,
        ..RING
    }],
    missile_bounce: &[Ripple {
        strength: [100.0; 2],
        from: [0.0, 1.0, 2.0, 3.0],
        to: [5.0, 8.0, 10.0, 12.0],
        life: 0.7,
        fade_out: 0.15,
        ease_strength: 1.0,
        damping: -0.125,
        ..RING
    }],
    absorb: Some(Ripple {
        strength: [0.0, 1.0],
        from: [0.0, 0.75, 0.75, 1.0],
        to: [0.0, 0.2, 0.2, 0.2],
        life: 0.6,
        fade_in: 0.2,
        fade_out: 0.2,
        ease_radii: 0.1,
        ease_strength: 0.6,
        ..RING
    }),
    craft_end: Some(Ripple {
        strength: [1.0; 2],
        to: [10.0, 20.0, 30.0, 40.0],
        life: 3.0,
        fade_out: 0.2,
        ease_radii: 1.2,
        ease_strength: 3.0,
        ..RING
    }),
    origin: Origin::Measured,
};

#[cfg(test)]
mod tests;
