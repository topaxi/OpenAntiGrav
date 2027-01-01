//! `ship-<team>.craft`, a sidecar of a hull's pack: its airbrake flaps and its normals.
//!
//! For each side a hinge (16 floats, column-major) and the draws that swing on it, then
//! four bytes a vertex in the draws' order: the normal, and 127 for a lit vertex.

use alloc::vec::Vec;

/// One airbrake flap: the hinge's pose in the craft's space and the draws that are all flap.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Flap {
    pub hinge: [f32; 16],
    pub draws: Vec<u16>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Craft<'a> {
    /// Left, then right. A side the craft has none of swings no draw.
    pub flaps: [Flap; 2],
    pub normals: &'a [u8],
}

#[must_use]
pub fn write(craft: &Craft<'_>) -> Vec<u8> {
    let mut out = Vec::new();
    for flap in &craft.flaps {
        for value in flap.hinge {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out.extend_from_slice(&(flap.draws.len() as u16).to_le_bytes());
        for draw in &flap.draws {
            out.extend_from_slice(&draw.to_le_bytes());
        }
    }
    out.extend_from_slice(craft.normals);
    out
}

#[must_use]
pub fn read(mut bytes: &[u8]) -> Option<Craft<'_>> {
    let mut flaps = [Flap::default(), Flap::default()];
    for flap in &mut flaps {
        for value in &mut flap.hinge {
            let (head, tail) = bytes.split_first_chunk::<4>()?;
            (*value, bytes) = (f32::from_le_bytes(*head), tail);
        }
        let (head, tail) = bytes.split_first_chunk::<2>()?;
        bytes = tail;
        for _ in 0..u16::from_le_bytes(*head) {
            let (head, tail) = bytes.split_first_chunk::<2>()?;
            flap.draws.push(u16::from_le_bytes(*head));
            bytes = tail;
        }
    }
    Some(Craft {
        flaps,
        normals: bytes,
    })
}
