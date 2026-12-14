//! The look-at wobble of HD's, 2048's and Omega's station view
//! (`docs/ghidra/functions/ps3-hdfury-eu/destroy-camera.md`, row D5 and "The wobble's noise").
//!
//! Three channels of the original's `Noise_SampleFractal1D` (`0x0027e908`), which is Ken
//! Perlin's 1-D gradient noise: a shuffled permutation and `256` gradients in `[-1, 1)`, two
//! octaves at frequencies `1` and `2` with amplitudes `1` and `0.5`, sampled at
//! `time x 0.5 + seed + 4096`.
//!
//! **Chosen, not measured:** the tables and seeds are drawn from the caller's [`Rng`] (the
//! original draws them from `rand()` at run time), so no frame series matches the original's;
//! the time is the caller's seconds (the original reads a clock object at `0x00acf388` whose
//! unit is inferred from the speed `0.5` reading as a slow drift, not read).

use oag_core::math::Vec3;
use oag_core::rng::Rng;

/// Entries in each table.
const SIZE: usize = 256;

/// The offset the original adds to the argument (`N = 0x1000`).
const OFFSET: f64 = 4096.0;

/// Octaves summed per sample, `param[1]` of each channel.
pub const OCTAVES: u32 = 2;

/// Lattice steps per second, `param[2]`.
pub const SPEED: f32 = 0.5;

/// The scale on each channel's sum, `param[3]`.
pub const AMPLITUDE: f32 = 1.0;

/// The three channels' tables and seeds.
#[derive(Debug, Clone, PartialEq)]
pub struct Wobble {
    perm: Box<[u8; SIZE]>,
    gradients: Box<[f32; SIZE]>,
    seeds: [f32; 3],
}

impl Wobble {
    /// Tables and three seeds in `0..0x4000`, drawn from `rng` in the original's order:
    /// gradients, then the shuffle, then the seeds.
    #[must_use]
    pub fn new(rng: &mut Rng) -> Self {
        let mut gradients = Box::new([0.0_f32; SIZE]);
        for gradient in gradients.iter_mut() {
            *gradient = (rng.below(2 * SIZE as u32) as f32 - SIZE as f32) / SIZE as f32;
        }
        let mut perm = Box::new([0_u8; SIZE]);
        for (index, entry) in perm.iter_mut().enumerate() {
            *entry = index as u8;
        }
        for index in (1..SIZE).rev() {
            perm.swap(index, rng.below(SIZE as u32) as usize);
        }
        let mut seed = || rng.below(0x4000) as f32;
        let seeds = [seed(), seed(), seed()];
        Self {
            perm,
            gradients,
            seeds,
        }
    }

    /// The three channels at `seconds`, each within `+-1.5`.
    #[must_use]
    pub fn sample(&self, seconds: f32) -> Vec3 {
        let channel = |seed: f32| {
            let x = f64::from(seconds * SPEED + seed);
            let mut sum = 0.0;
            let mut amplitude = 1.0;
            for octave in 1..=OCTAVES {
                sum += amplitude * self.noise(x * f64::from(octave));
                amplitude *= 0.5;
            }
            sum * AMPLITUDE
        };
        Vec3::new(
            channel(self.seeds[0]),
            channel(self.seeds[1]),
            channel(self.seeds[2]),
        )
    }

    /// One octave: the two lattice gradients blended by `3t^2 - 2t^3`.
    fn noise(&self, argument: f64) -> f32 {
        let t = argument + OFFSET;
        let cell = t as u32 as usize % SIZE;
        let frac = (t - t.trunc()) as f32;
        let at = |index: usize| self.gradients[usize::from(self.perm[index % SIZE])];
        let near = frac * at(cell);
        let far = (frac - 1.0) * at(cell + 1);
        near + frac * frac * (3.0 - 2.0 * frac) * (far - near)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wobble() -> Wobble {
        Wobble::new(&mut Rng::new(7))
    }

    #[test]
    fn a_lattice_point_is_zero_and_the_noise_stays_inside_one() {
        let wobble = wobble();
        for cell in 0..40 {
            assert_eq!(wobble.noise(f64::from(cell)), 0.0);
        }
        for step in 0..4000 {
            let v = wobble.noise(f64::from(step) * 0.0137);
            assert!(v.abs() <= 1.0, "{v}");
        }
    }

    #[test]
    fn a_frame_moves_the_sample_smoothly_and_not_at_all_at_rest() {
        let wobble = wobble();
        assert_eq!(wobble.sample(3.0), wobble.sample(3.0));
        let mut moved = 0.0_f32;
        let mut previous = wobble.sample(0.0);
        for tick in 1..600 {
            let next = wobble.sample(tick as f32 / 60.0);
            let step = (next - previous).abs().max_element();
            assert!(step < 0.05, "{step} at tick {tick}");
            moved = moved.max((next - wobble.sample(0.0)).length());
            previous = next;
        }
        assert!(moved > 0.2, "the noise drifts: {moved}");
    }
}
