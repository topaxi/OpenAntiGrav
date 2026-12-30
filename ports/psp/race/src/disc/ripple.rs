//! The Quake's wave on the circuit from the ISO: the vertices the race names this tick
//! (`n3ds_drive::road`) moved in the file's own copy, the last tick's put back first. The GE
//! draws that copy, so it is waited for before a write, and only while there is a wave.

use super::Circuit;
use crate::gu;
use alloc::vec::Vec;
use glam::{Mat3, Vec3};
use n3ds_drive::road::Lift;
use oag_raceplay::MovableBatch;
use psp::sys;

/// What a position's `i16` of 32768 stands for before the piece's matrix.
const WHOLE: f32 = 32768.0;

/// Where the circuit's movable batches are, and what stands lifted.
#[derive(Default)]
pub(super) struct Road {
    /// Per class, each batch with the piece that draws it.
    batches: [Vec<(MovableBatch, usize)>; 3],
    /// Each lifted position's place in the file, with what stood there.
    standing: Vec<(u32, [i16; 3])>,
}

impl Circuit {
    /// Finds the batches of `data`, the file this circuit was read from, that a Quake's wave
    /// can lift, and says what became of it.
    pub fn lay_road(&mut self, data: &[u8]) -> Option<std::string::String> {
        let batches = match oag_raceplay::quake_movable_batches(data) {
            Ok(batches) => batches,
            Err(why) => {
                return Some(std::format!("no road for the Quake's wave: {why}"));
            }
        };
        self.road = Road::default();
        for (class, batches) in batches.into_iter().enumerate() {
            self.road.batches[class] = batches
                .into_iter()
                .filter_map(|batch| {
                    let piece = self.pieces.iter().position(|p| p.at == batch.at as usize)?;
                    Some((batch, piece))
                })
                .collect();
        }
        None
    }

    /// Moves the vertices `lifts` names, after putting back the last call's.
    #[inline(never)]
    pub fn lift_road(&mut self, lifts: &[Lift]) {
        if lifts.is_empty() && self.road.standing.is_empty() {
            return;
        }
        // The GE, a picture behind, reads the file's own vertices.
        gu::idle();
        let mut road = core::mem::take(&mut self.road);
        let mut touched = Vec::new();
        // Backwards, so a vertex two spans lift ends where it was before either.
        for (at, place) in road.standing.drain(..).rev() {
            self.put(at, place);
            touched.push((at, 6));
        }
        // The batch of the last lift, its matrix undone.
        let mut held: Option<(u8, MovableBatch, Mat3)> = None;
        for &(class, index, lift) in lifts {
            let same = held.is_some_and(|(was, batch, _)| {
                was == class && index.wrapping_sub(batch.first) < batch.count
            });
            if !same {
                let batches = &road.batches[usize::from(class)];
                let next = batches.partition_point(|(batch, _)| batch.first <= index);
                let Some(&(batch, piece)) = batches[..next]
                    .last()
                    .filter(|(batch, _)| index - batch.first < batch.count)
                else {
                    continue;
                };
                let piece = &self.pieces[piece];
                let world = piece.node.and_then(|node| self.worlds.get(node));
                let model = world.map_or(piece.model, |world| *world * piece.model);
                held = Some((class, batch, Mat3::from_mat4(model).inverse()));
                touched.push((batch.at, batch.count * u32::from(batch.stride)));
            }
            let Some((_, batch, back)) = held else {
                continue;
            };
            let at = batch.at
                + (index - batch.first) * u32::from(batch.stride)
                + u32::from(batch.position);
            let stood = self.position(at);
            road.standing.push((at, stood));
            let by = back * Vec3::from(lift) * WHOLE;
            let mut moved = stood;
            for (axis, by) in moved.iter_mut().zip(by.to_array()) {
                // Rounded to the nearest; the cast saturates.
                *axis = axis.saturating_add((by + if by < 0.0 { -0.5 } else { 0.5 }) as i16);
            }
            self.put(at, moved);
        }
        for (at, len) in touched {
            // SAFETY: inside the file's copy.
            unsafe {
                sys::sceKernelDcacheWritebackRange(self.file.at(at as usize).cast(), len);
            }
        }
        self.road = road;
    }

    fn position(&self, at: u32) -> [i16; 3] {
        let mut read = [0_i16; 3];
        // SAFETY: a position inside a batch's vertices, which `from_vex` read from the file
        // this copy was made of.
        unsafe {
            self.file
                .at(at as usize)
                .copy_to_nonoverlapping(read.as_mut_ptr().cast(), 6);
        }
        read
    }

    fn put(&mut self, at: u32, position: [i16; 3]) {
        // SAFETY: as `position`.
        unsafe {
            self.file
                .at_mut(at as usize)
                .copy_from_nonoverlapping(position.as_ptr().cast(), 6);
        }
    }
}
