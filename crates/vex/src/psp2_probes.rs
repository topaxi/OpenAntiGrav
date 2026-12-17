//! Wipeout 2048's `track.probes`: per-probe 6-face IBL cubes and `64x32` PVRTC-II paraboloid
//! reflection maps (decoded by `oag_texture::gxt::decode_pvrtii_4bpp`).
//!
//! Layout (little-endian):
//! - `0x00`: `count: u32`
//! - `0x04`: `version: u32` (`2`)
//! - `0x08..0x10`: 8 bytes (unused)
//! - `count * [f32; 4]`: probe world positions `(x, y, z, 0)`
//! - `count * [[f32; 3]; 6]`: 6-face RGB IBL cube (`+X, -X, +Y, -Y, +Z, -Z`)
//! - `count * [u8; 1024]`: `64x32` PVRTC-II 4 bpp paraboloid reflection texture

use std::fmt;

const HEADER: usize = 16;
const VERSION: u32 = 2;
const POS_BYTES: usize = 16;
const IBL_BYTES: usize = 72;
const IMAGE_BYTES: usize = 1024;
const RECORD_BYTES: usize = POS_BYTES + IBL_BYTES + IMAGE_BYTES;
pub const REFLECTION_WIDTH: usize = 64;
pub const REFLECTION_HEIGHT: usize = 32;

/// What the hull's blended cube is multiplied by (`g_light_probe_scale`).
pub const HULL_CUBE_SCALE: f32 = 2.0;

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// `dot(v, along) / |along|^2` clamped to `0..=1`; 0 for a zero-length `along`.
fn fraction(v: [f32; 3], along: [f32; 3]) -> f32 {
    let len2 = dot(along, along);
    if len2 > 0.0 {
        (dot(v, along) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Why a 2048 `track.probes` file was refused.
#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Truncated,
    Version(u32),
    Length { expected: usize, found: usize },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated => write!(f, "2048 probes: shorter than 16-byte header"),
            Self::Version(v) => write!(f, "2048 probes: version {v}, expected {VERSION}"),
            Self::Length { expected, found } => {
                write!(f, "2048 probes: {found} bytes, expected {expected}")
            }
        }
    }
}

impl std::error::Error for Error {}

/// Every probe of a 2048 circuit's `track.probes`.
#[derive(Debug, Clone)]
pub struct Psp2Probes {
    positions: Vec<[f32; 3]>,
    ibl: Vec<[[f32; 3]; 6]>,
    reflection_images: Vec<u8>,
}

impl Psp2Probes {
    /// Parses a 2048 `track.probes` blob.
    ///
    /// # Errors
    ///
    /// [`Error`] when the header, version, or byte length disagrees with the layout.
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() < HEADER {
            return Err(Error::Truncated);
        }
        let count = u32::from_le_bytes(bytes[0..4].try_into().unwrap()) as usize;
        let version = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
        if version != VERSION {
            return Err(Error::Version(version));
        }
        let expected = HEADER + count.saturating_mul(RECORD_BYTES);
        if bytes.len() != expected {
            return Err(Error::Length {
                expected,
                found: bytes.len(),
            });
        }
        let mut positions = Vec::with_capacity(count);
        let mut off = HEADER;
        for _ in 0..count {
            let x = f32::from_le_bytes(bytes[off..off + 4].try_into().unwrap());
            let y = f32::from_le_bytes(bytes[off + 4..off + 8].try_into().unwrap());
            let z = f32::from_le_bytes(bytes[off + 8..off + 12].try_into().unwrap());
            positions.push([x, y, z]);
            off += POS_BYTES;
        }
        let mut ibl = Vec::with_capacity(count);
        for _ in 0..count {
            let mut cube = [[0.0f32; 3]; 6];
            for face in &mut cube {
                for ch in face.iter_mut() {
                    *ch = f32::from_le_bytes(bytes[off..off + 4].try_into().unwrap());
                    off += 4;
                }
            }
            ibl.push(cube);
        }
        let reflection_images = bytes[off..].to_vec();
        Ok(Self {
            positions,
            ibl,
            reflection_images,
        })
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.positions.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.positions.is_empty()
    }

    /// The position of probe `node`.
    ///
    /// # Panics
    ///
    /// When `node` is not below [`Self::len`].
    #[must_use]
    pub fn position(&self, node: usize) -> [f32; 3] {
        self.positions[node]
    }

    /// The four nodes a craft at `position` is lit from and their weights, which sum to 1
    /// (`docs/ghidra/functions/vita-2048-eu-v104/hull-colour.md`, "The `ibl` writer" and "The
    /// reflection row").
    ///
    /// Nodes `2i` and `2i + 1` are the ends of segment `i`. `A` and `B` are the two segments whose
    /// midpoints are nearest `position`, `t` its clamped projection onto each and `w` its clamped
    /// projection onto the line between the two projected points: `A0 (1 - w)(1 - tA)`,
    /// `A1 (1 - w) tA`, `B0 w (1 - tB)`, `B1 w tB`. A file with one segment blends it with itself;
    /// one with none gives `None`.
    #[must_use]
    pub fn taps(&self, position: [f32; 3]) -> Option<[(usize, f32); 4]> {
        let segments = self.positions.len() / 2;
        let midpoint = |s: usize| {
            let (a, b) = (self.positions[2 * s], self.positions[2 * s + 1]);
            [
                (a[0] + b[0]) * 0.5,
                (a[1] + b[1]) * 0.5,
                (a[2] + b[2]) * 0.5,
            ]
        };
        let mut nearest = [(f32::MAX, usize::MAX); 2];
        for s in 0..segments {
            let d = sub(midpoint(s), position);
            let d2 = dot(d, d);
            if d2 < nearest[0].0 {
                nearest[1] = nearest[0];
                nearest[0] = (d2, s);
            } else if d2 < nearest[1].0 {
                nearest[1] = (d2, s);
            }
        }
        if nearest[0].1 == usize::MAX {
            return None;
        }
        let (a, b) = (nearest[0].1, nearest[1].1);
        let b = if b == usize::MAX { a } else { b };
        let (point_a, t_a) = self.project(a, position);
        let (point_b, t_b) = self.project(b, position);
        let w = fraction(sub(position, point_a), sub(point_b, point_a));
        Some([
            (2 * a, (1.0 - w) * (1.0 - t_a)),
            (2 * a + 1, (1.0 - w) * t_a),
            (2 * b, w * (1.0 - t_b)),
            (2 * b + 1, w * t_b),
        ])
    }

    /// The hull's six-colour ambient cube at `position`: the [`Self::taps`] blend of the nodes'
    /// colours, times [`HULL_CUBE_SCALE`]. Black for a file with no segment.
    #[must_use]
    pub fn hull_cube(&self, position: [f32; 3]) -> [[f32; 3]; 6] {
        let mut cube = [[0.0; 3]; 6];
        for (node, weight) in self.taps(position).into_iter().flatten() {
            for (out, face) in cube.iter_mut().zip(&self.ibl[node]) {
                for (v, c) in out.iter_mut().zip(face) {
                    *v += HULL_CUBE_SCALE * weight * c;
                }
            }
        }
        cube
    }

    /// The point of segment `s` nearest `position`, and its clamped parameter along the segment.
    fn project(&self, s: usize, position: [f32; 3]) -> ([f32; 3], f32) {
        let (a, b) = (self.positions[2 * s], self.positions[2 * s + 1]);
        let along = sub(b, a);
        let t = fraction(sub(position, a), along);
        (
            [
                a[0] + t * along[0],
                a[1] + t * along[1],
                a[2] + t * along[2],
            ],
            t,
        )
    }

    /// The 6-face IBL cube of probe `index`.
    #[must_use]
    pub fn ibl(&self, index: usize) -> [[f32; 3]; 6] {
        self.ibl.get(index).copied().unwrap_or([[0.0; 3]; 6])
    }

    /// The raw `1024`-byte `64x32` reflection map of probe `index`.
    #[must_use]
    pub fn reflection_raw(&self, index: usize) -> Option<&[u8]> {
        self.reflection_images
            .get(index * IMAGE_BYTES..(index + 1) * IMAGE_BYTES)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Four nodes, two segments along x: A from (0,0,0) to (2,0,0), B from (0,0,10) to (2,0,10).
    fn two_segments() -> Psp2Probes {
        let face = |v: f32| [[v; 3]; 6];
        Psp2Probes {
            positions: vec![
                [0.0, 0.0, 0.0],
                [2.0, 0.0, 0.0],
                [0.0, 0.0, 10.0],
                [2.0, 0.0, 10.0],
            ],
            ibl: vec![face(0.1), face(0.3), face(0.5), face(0.9)],
            reflection_images: Vec::new(),
        }
    }

    #[test]
    fn the_hull_cube_lerps_two_segments_and_doubles() {
        let probes = two_segments();
        // Halfway along both segments and a quarter of the way from A to B.
        let cube = probes.hull_cube([1.0, 0.0, 2.5]);
        let on_a = 0.2;
        let on_b = 0.7;
        let expected = 2.0 * (0.75 * on_a + 0.25 * on_b);
        for face in cube {
            for channel in face {
                assert!((channel - expected).abs() < 1e-6, "{channel} vs {expected}");
            }
        }
    }

    #[test]
    fn the_hull_cube_clamps_to_the_segment_ends_and_the_pair() {
        let probes = two_segments();
        let before = probes.hull_cube([-5.0, 0.0, -5.0]);
        assert!((before[0][0] - 2.0 * 0.1).abs() < 1e-6, "{before:?}");
        let beyond = probes.hull_cube([9.0, 0.0, 30.0]);
        assert!((beyond[0][0] - 2.0 * 0.9).abs() < 1e-6, "{beyond:?}");
    }

    #[test]
    fn the_taps_weigh_the_four_segment_ends() {
        // A quarter along both segments, a quarter of the way from A to B.
        let taps = two_segments().taps([0.5, 0.0, 2.5]).expect("two segments");
        let expected = [(0, 0.5625), (1, 0.1875), (2, 0.1875), (3, 0.0625)];
        for ((node, weight), (want, w)) in taps.into_iter().zip(expected) {
            assert_eq!(node, want);
            assert!((weight - w).abs() < 1e-6, "{taps:?}");
        }
    }

    #[test]
    fn an_empty_file_is_black() {
        let probes = Psp2Probes {
            positions: Vec::new(),
            ibl: Vec::new(),
            reflection_images: Vec::new(),
        };
        assert_eq!(probes.hull_cube([0.0; 3]), [[0.0; 3]; 6]);
        assert_eq!(probes.taps([0.0; 3]), None);
    }
}
