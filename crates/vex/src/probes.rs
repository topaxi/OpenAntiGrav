//! HD's `.probes`: the baked environment probes a craft's hull is lit from.
//!
//! **The environment maps a Wipeout HD hull samples are disc data, not a render.**
//! The original's live `paraboloidIblTex` (64x32) and `paraboloidReflectionTex`
//! (128x64) are a weighted blend of a few neighbouring probes of this file,
//! picked by the craft's position and written by an SPU job. Measured on RPCS3
//! (Harimau on Talon's Junction): the live maps equal `0.652 * probe[852] +
//! 0.340 * probe[854]` to an RMS of 0.4-0.65 of 255, and eleven more samples of a
//! drive round the circuit fit the same way at 0.4-0.5.
//!
//! ```text
//! u32 BE  count           862 on Talon's Junction
//! u32 BE  16              the stride of the position table
//! f32 BE  position[count][4]       x y z z (the fourth repeats z)
//! u8      irradiance[count][1536]  64x32, 12 bytes per 4x4 block
//! u8      reflection[count][6144]  128x64, same block format
//! u8      unread[count][24]        read by the loader, meaning unread
//! f32 BE  gain[count]              the light's gain, 0..1
//! u8      ambient[count][3]        the light's colour, R G B
//! ```
//!
//! Talon's Junction closes exactly at the tail; a longer circuit can carry more
//! after it (Sol 2's reversed file is 123,632 bytes over), which this reader
//! leaves alone: the loader (`0x003c1120`) reads the tail's arrays and stops.
//!
//! A block is two `BGR888` endpoints (6 bytes) then sixteen 3-bit indices, least
//! significant first, row-major inside the block; a texel is
//! `c0 + (c1 - c0) * index / 7`. Blocks run row-major across the image.
//!
//! The probes come in left/right pairs (entries `2k` and `2k + 1`, about 20 units
//! apart across the track), a section every 12-23 units along it. The craft's
//! weights are bilinear over the four probes of the two sections its position
//! falls between, clamped at the edges ([`Probes::locate`]).
//!
//! Confidence: layout, block format and the blend **85** (the file holds at least
//! the layout on all 28 files, closes exactly on Talon's Junction, and the decoded
//! blend reproduces the live maps); the locate law **70** (over 52 pauses of two drives the best position lag is
//! 0, 1 or 2 ticks for 4, 41 and 7 of them, 50 land within 10 of 255, and two, at tight
//! corners, blend a section pair this law does not: `tests/probes_ground_truth.rs`).
//!
//! The last two arrays are the scene light HD's lit particles take
//! ([`Probes::scene_lights`]); the `24n` before them is not read here.

use std::fmt;

/// The irradiance map's size in texels: `paraboloidIblTex`.
pub const IRRADIANCE_SIZE: (usize, usize) = (64, 32);
/// The reflection map's size in texels: `paraboloidReflectionTex`.
pub const REFLECTION_SIZE: (usize, usize) = (128, 64);

const IRRADIANCE_BYTES: usize = 1536;
const REFLECTION_BYTES: usize = 6144;
const UNREAD_PER_PROBE: usize = 24;
const TAIL_PER_PROBE: usize = UNREAD_PER_PROBE + 4 + 3;
/// `0x3f733333`, the light's base gain (`RibbonEffects_SampleLighting`'s `lfs 0x5b8c(r2)`).
const LIGHT_GAIN: f32 = 0.95;
/// `0x3b808081`, the byte-to-unit scale the sample multiplies by (`*0x0079bfb0`).
const BYTE_SCALE: f32 = f32::from_bits(0x3b80_8081);
const HEADER: usize = 8;
const STRIDE: u32 = 16;

/// Why a `.probes` file was refused.
#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// Shorter than its own header.
    Truncated,
    /// The second header word is not [`STRIDE`].
    Stride(u32),
    /// Shorter than the table, both image sets and the tail the loader reads.
    Length { expected: usize, found: usize },
    /// An odd count: probes come in left/right pairs.
    OddCount(usize),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated => write!(f, "probes: shorter than the header"),
            Self::Stride(s) => write!(f, "probes: stride word {s}, expected {STRIDE}"),
            Self::Length { expected, found } => {
                write!(f, "probes: {found} bytes, the layout closes at {expected}")
            }
            Self::OddCount(n) => write!(
                f,
                "probes: {n} entries, left/right pairs need an even count"
            ),
        }
    }
}

impl std::error::Error for Error {}

/// One probe set: every probe of a circuit direction.
#[derive(Debug, Clone)]
pub struct Probes {
    positions: Vec<[f32; 3]>,
    irradiance: Vec<u8>,
    reflection: Vec<u8>,
    gain: Vec<f32>,
    ambient: Vec<[u8; 3]>,
}

/// Up to four probes and the weights a position blends them with. The weights sum
/// to one; entries with weight zero are not listed.
#[derive(Debug, Clone, PartialEq)]
pub struct Taps {
    pub probes: [usize; 4],
    pub weights: [f32; 4],
}

fn be_u32(b: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn be_f32(b: &[u8], at: usize) -> f32 {
    f32::from_bits(be_u32(b, at))
}

pub(crate) fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn mid(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        (a[0] + b[0]) * 0.5,
        (a[1] + b[1]) * 0.5,
        (a[2] + b[2]) * 0.5,
    ]
}

pub(crate) fn lerp(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// The fraction of `axis` that `from_origin` reaches, clamped to `0..=1`; a
/// degenerate axis reads as the start.
pub(crate) fn project01(from_origin: [f32; 3], axis: [f32; 3]) -> f32 {
    let len2 = dot(axis, axis);
    if len2 <= f32::EPSILON {
        return 0.0;
    }
    (dot(from_origin, axis) / len2).clamp(0.0, 1.0)
}

impl Probes {
    /// Reads a whole `.probes` file.
    ///
    /// # Errors
    ///
    /// [`Error`] when the header, the stride word or the total length disagree
    /// with the layout in the module doc.
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() < HEADER {
            return Err(Error::Truncated);
        }
        let count = be_u32(bytes, 0) as usize;
        let stride = be_u32(bytes, 4);
        if stride != STRIDE {
            return Err(Error::Stride(stride));
        }
        let expected = HEADER
            + count * (STRIDE as usize + IRRADIANCE_BYTES + REFLECTION_BYTES + TAIL_PER_PROBE);
        if bytes.len() < expected {
            return Err(Error::Length {
                expected,
                found: bytes.len(),
            });
        }
        if !count.is_multiple_of(2) {
            return Err(Error::OddCount(count));
        }
        let positions = (0..count)
            .map(|i| {
                let at = HEADER + i * STRIDE as usize;
                [
                    be_f32(bytes, at),
                    be_f32(bytes, at + 4),
                    be_f32(bytes, at + 8),
                ]
            })
            .collect();
        let irr_at = HEADER + count * STRIDE as usize;
        let refl_at = irr_at + count * IRRADIANCE_BYTES;
        let gain_at = refl_at + count * (REFLECTION_BYTES + UNREAD_PER_PROBE);
        let ambient_at = gain_at + count * 4;
        Ok(Self {
            positions,
            irradiance: bytes[irr_at..refl_at].to_vec(),
            reflection: bytes[refl_at..refl_at + count * REFLECTION_BYTES].to_vec(),
            gain: (0..count).map(|i| be_f32(bytes, gain_at + 4 * i)).collect(),
            ambient: (0..count)
                .map(|i| {
                    let at = ambient_at + 3 * i;
                    [bytes[at], bytes[at + 1], bytes[at + 2]]
                })
                .collect(),
        })
    }

    /// How many probes the file holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.positions.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.positions.is_empty()
    }

    /// Probe `i`'s world position.
    #[must_use]
    pub fn position(&self, i: usize) -> [f32; 3] {
        self.positions[i]
    }

    /// Probe `i`'s light colour and gain, as the file stores them.
    #[must_use]
    pub fn light_record(&self, i: usize) -> ([u8; 3], f32) {
        (self.ambient[i], self.gain[i])
    }

    /// The scene light HD's lit particles and rocket ribbons take, one per section
    /// ([`SceneLights`]).
    #[must_use]
    pub fn scene_lights(&self) -> SceneLights {
        let sections = self.sections();
        SceneLights {
            centres: (0..sections).map(|s| self.centre(s)).collect(),
            lights: (0..sections)
                .map(|s| {
                    let probe = 2 * s;
                    let scale = self.gain[probe] * LIGHT_GAIN + LIGHT_GAIN;
                    self.ambient[probe].map(|byte| {
                        let unit = (f32::from(byte) * BYTE_SCALE * scale).clamp(0.0, 1.0);
                        (unit * 255.0) as u8
                    })
                })
                .collect(),
        }
    }

    fn nearest_section(&self, p: [f32; 3]) -> usize {
        nearest((0..self.sections()).map(|s| self.centre(s)), p)
    }

    fn sections(&self) -> usize {
        self.positions.len() / 2
    }

    fn centre(&self, section: usize) -> [f32; 3] {
        mid(self.positions[2 * section], self.positions[2 * section + 1])
    }

    /// The probes a position blends and their weights: bilinear over the two
    /// sections the position lies between, along the track by the projection on
    /// the line between the section centres and across it by the projection on
    /// the left-right axis, both clamped. Confidence 70, see the module doc; the
    /// original uses a position one to two frames old, which this does not.
    ///
    /// An empty set returns a single zero-weight tap on probe 0.
    #[must_use]
    pub fn locate(&self, p: [f32; 3]) -> Taps {
        let sections = self.sections();
        if sections == 0 {
            return Taps {
                probes: [0; 4],
                weights: [0.0; 4],
            };
        }
        let nearest = self.nearest_section(p);
        let (a, b) = if sections == 1 {
            (0, 0)
        } else if nearest + 1 == sections
            || (nearest > 0
                && dot(
                    sub(p, self.centre(nearest)),
                    sub(self.centre(nearest + 1), self.centre(nearest)),
                ) < 0.0)
        {
            (nearest - 1, nearest)
        } else {
            (nearest, nearest + 1)
        };
        let u = project01(sub(p, self.centre(a)), sub(self.centre(b), self.centre(a)));
        let left = lerp(self.positions[2 * a], self.positions[2 * b], u);
        let right = lerp(self.positions[2 * a + 1], self.positions[2 * b + 1], u);
        let v = project01(sub(p, left), sub(right, left));
        Taps {
            probes: [2 * a, 2 * b, 2 * a + 1, 2 * b + 1],
            weights: [(1.0 - u) * (1.0 - v), u * (1.0 - v), (1.0 - u) * v, u * v],
        }
    }

    /// The blend of `taps` over the irradiance map, 64x32 `RGBA8`, alpha 255.
    #[must_use]
    pub fn blend_irradiance(&self, taps: &Taps) -> Vec<u8> {
        blend(&self.irradiance, IRRADIANCE_BYTES, IRRADIANCE_SIZE, taps)
    }

    /// The blend of `taps` over the reflection map, 128x64 `RGBA8`, alpha 255.
    #[must_use]
    pub fn blend_reflection(&self, taps: &Taps) -> Vec<u8> {
        blend(&self.reflection, REFLECTION_BYTES, REFLECTION_SIZE, taps)
    }

    /// Probe `i`'s irradiance map alone, 64x32 `RGBA8`.
    #[must_use]
    pub fn irradiance(&self, i: usize) -> Vec<u8> {
        decode(
            &self.irradiance[i * IRRADIANCE_BYTES..][..IRRADIANCE_BYTES],
            IRRADIANCE_SIZE.0,
        )
    }

    /// Probe `i`'s reflection map alone, 128x64 `RGBA8`.
    #[must_use]
    pub fn reflection(&self, i: usize) -> Vec<u8> {
        decode(
            &self.reflection[i * REFLECTION_BYTES..][..REFLECTION_BYTES],
            REFLECTION_SIZE.0,
        )
    }
}

/// The index of the point of `points` nearest `p` in three dimensions, the lower on a tie.
fn nearest(points: impl Iterator<Item = [f32; 3]>, p: [f32; 3]) -> usize {
    points
        .enumerate()
        .map(|(i, at)| {
            let d = sub(at, p);
            (i, dot(d, d))
        })
        .fold(
            (0, f32::INFINITY),
            |best, c| if c.1 < best.1 { c } else { best },
        )
        .0
}

/// The scene light of a circuit's sections, as HD's `RibbonEffects_SampleLighting` (`0x002a4280`)
/// returns it for a lit particle instance or a rocket ribbon. A position takes the section whose
/// centre (the midpoint of its left/right pair) is nearest in three dimensions, with no radius,
/// and that section's left probe's record: `trunc(clamp(rgb * BYTE_SCALE * 0.95 * (1 + gain),
/// 0, 1) * 255)` per channel. Ties go to the lower section, where the original's kd-tree order is
/// not reproduced. Confidence 88 (`docs/ghidra/functions/ps3-hdfury-eu/env-probes.md`, "The scene
/// light").
#[derive(Debug, Clone, Default)]
pub struct SceneLights {
    centres: Vec<[f32; 3]>,
    lights: Vec<[u8; 3]>,
}

impl SceneLights {
    /// The light at `p`, RGB bytes; black where the circuit has no sections.
    #[must_use]
    pub fn at(&self, p: [f32; 3]) -> [u8; 3] {
        if self.lights.is_empty() {
            return [0; 3];
        }
        self.lights[nearest(self.centres.iter().copied(), p)]
    }
}

/// Decodes one probe image of `width` texels to `RGBA8`.
fn decode(bytes: &[u8], width: usize) -> Vec<u8> {
    let blocks_per_row = width / 4;
    let height = bytes.len() / 12 / blocks_per_row * 4;
    let mut out = vec![255u8; width * height * 4];
    for (block, data) in bytes.as_chunks::<12>().0.iter().enumerate() {
        let (bx, by) = (block % blocks_per_row, block / blocks_per_row);
        let c0 = [f32::from(data[2]), f32::from(data[1]), f32::from(data[0])];
        let c1 = [f32::from(data[5]), f32::from(data[4]), f32::from(data[3])];
        let mut bits = 0u64;
        for (k, &byte) in data[6..12].iter().enumerate() {
            bits |= u64::from(byte) << (8 * k);
        }
        for t in 0..16 {
            let index = ((bits >> (3 * t)) & 7) as f32 / 7.0;
            let at = ((by * 4 + t / 4) * width + bx * 4 + t % 4) * 4;
            for c in 0..3 {
                out[at + c] = (c0[c] + (c1[c] - c0[c]) * index + 0.5) as u8;
            }
        }
    }
    out
}

fn blend(set: &[u8], bytes: usize, size: (usize, usize), taps: &Taps) -> Vec<u8> {
    let images: Vec<(Vec<u8>, f32)> = taps
        .probes
        .iter()
        .zip(&taps.weights)
        .filter(|(_, weight)| **weight > 0.0)
        .map(|(&probe, &weight)| (decode(&set[probe * bytes..][..bytes], size.0), weight))
        .collect();
    let refs: Vec<(&[u8], f32)> = images.iter().map(|(i, w)| (i.as_slice(), *w)).collect();
    mix(&refs)
}

/// The weighted blend of decoded `RGBA8` images of one size, normalised by the weights'
/// sum, alpha 255. What [`Probes::blend_irradiance`] does after decoding; a caller that
/// keeps decoded probes calls it directly.
#[must_use]
pub fn mix(images: &[(&[u8], f32)]) -> Vec<u8> {
    let (mut acc, mut out) = (Vec::new(), Vec::new());
    mix_into(images, &mut acc, &mut out);
    out
}

/// [`mix`] into `out`, with `acc` as its working memory: a caller that blends every frame
/// keeps both and allocates nothing.
pub fn mix_into(images: &[(&[u8], f32)], acc: &mut Vec<f32>, out: &mut Vec<u8>) {
    out.clear();
    let Some(&(first, _)) = images.first() else {
        return;
    };
    let norm = norm(images.iter().map(|&(_, weight)| weight));
    // One accumulator over the whole slice, an image at a time: the inner loop is a plain
    // widen-and-add the compiler vectorises, which a per-texel walk over the images is not.
    acc.clear();
    acc.resize(first.len(), 0.0);
    for &(image, weight) in images {
        let scale = weight * norm;
        for (sum, &byte) in acc.iter_mut().zip(image) {
            *sum += f32::from(byte) * scale;
        }
    }
    out.extend(acc.iter().map(|&v| (v + 0.5) as u8));
    for alpha in out.iter_mut().skip(3).step_by(4) {
        *alpha = 255;
    }
}

/// One over the sum of `weights`, added in order; zero where they sum to nothing.
fn norm(weights: impl Iterator<Item = f32>) -> f32 {
    let total: f32 = weights.sum();
    if total > 0.0 { 1.0 / total } else { 0.0 }
}

impl Taps {
    /// What [`mix`] multiplies each tap's texels by: its weight over the sum of the weights
    /// above zero, and zero for a tap [`mix`]'s callers leave out. For a blend done
    /// elsewhere (`oag_render::probe_blend`) that has to land on [`mix`]'s bytes.
    #[must_use]
    pub fn scales(&self) -> [f32; 4] {
        let norm = norm(self.weights.iter().copied().filter(|&weight| weight > 0.0));
        self.weights
            .map(|weight| if weight > 0.0 { weight * norm } else { 0.0 })
    }
}

#[cfg(test)]
mod tests;
