//! The Quake's wave on the circuit's vertices: the ones the race names this tick
//! (`n3ds_drive::road`) moved in place, the last tick's put back first. `circuit.ripple`
//! says where the converter put each of them.

use crate::gpu;
use n3ds_drive::road::Lift;
use oag_console_pack::ripple::{self, Entry};

pub struct Road {
    map: Vec<Entry>,
    /// The vertices standing off their authored place, with where each stood.
    standing: Vec<(u32, [f32; 3])>,
}

impl Road {
    /// From a `circuit.ripple`; `None` for bytes that are not one.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        Some(Self {
            map: ripple::read(bytes)?,
            standing: Vec::new(),
        })
    }

    /// Moves `vertices` to what `lifts` says. Waits for the GPU first, and only where there is
    /// something to move or to put back.
    pub fn apply(&mut self, screen: &mut gpu::Gpu, vertices: &mut gpu::Linear, lifts: &[Lift]) {
        if lifts.is_empty() && self.standing.is_empty() {
            return;
        }
        screen.settle();
        vertices.patch(|vertices: &mut [gpu::Vertex]| {
            let (mut first, mut end) = (usize::MAX, 0);
            // Backwards, so a vertex two spans lift ends where it was before either.
            for (at, place) in self.standing.drain(..).rev() {
                let at = at as usize;
                vertices[at].at = place;
                (first, end) = (first.min(at), end.max(at + 1));
            }
            let mut near = 0;
            for &(class, source, lift) in lifts {
                for at in ripple::of(&self.map, class, source, &mut near) {
                    let Some(vertex) = vertices.get_mut(at as usize) else {
                        continue;
                    };
                    self.standing.push((at, vertex.at));
                    for (axis, by) in vertex.at.iter_mut().zip(lift) {
                        *axis += by;
                    }
                    (first, end) = (first.min(at as usize), end.max(at as usize + 1));
                }
            }
            first.min(end)..end
        });
    }
}
