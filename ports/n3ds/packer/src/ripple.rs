//! `--ripple`: where each vertex the Quake's wave can lift ends up in the packed circuit
//! (`oag_console_pack::ripple`).

use crate::pads::Bases;
use oag_console_pack::ripple::{self, Entry};

/// The vertices to keep track of while the circuit is packed, and where they went.
#[derive(Default)]
pub struct Road {
    /// The road's, the speed pads' and the weapon pads' movable vertices, sorted, each
    /// numbered within its class and with its group (`oag_raceplay::quake_movable`).
    movable: [Vec<(u32, u32)>; 3],
    bases: Bases,
    /// The vertices of the draws already written.
    written: u32,
    entries: Vec<Entry>,
}

impl Road {
    /// The movable vertices of the circuit file `blob`; none, with the reason printed, where
    /// it authors no spans.
    pub fn of(blob: &[u8], bases: Bases) -> Self {
        let movable = oag_raceplay::quake_movable(blob).unwrap_or_else(|why| {
            println!("no road for the Quake to lift: {why}");
            Default::default()
        });
        Self {
            movable,
            bases,
            ..Self::default()
        }
    }

    /// The class of the model's vertex `index`, its number there and its group, if the
    /// wave can lift it.
    fn of_model(&self, index: u32) -> Option<(u8, u32, u32)> {
        let (class, source) = if index >= self.bases.weapon {
            (2, index - self.bases.weapon)
        } else if index >= self.bases.speed {
            (1, index - self.bases.speed)
        } else {
            (0, index)
        };
        let movable = &self.movable[usize::from(class)];
        let at = movable.binary_search_by_key(&source, |m| m.0).ok()?;
        Some((class, source, movable[at].1))
    }

    /// What two packed vertices must share besides their bytes to be one: nothing for a
    /// vertex that stands still, and its group for one the wave lifts.
    pub fn apart(&self, index: u32) -> u32 {
        self.of_model(index).map_or(0, |(_, _, group)| group + 1)
    }

    /// Notes that the model's vertex `index` became vertex `local` of the draw being built,
    /// a new one: a vertex merged into another moves with that one.
    pub fn note(&mut self, index: u32, local: u16) {
        if let Some((class, source, _)) = self.of_model(index) {
            self.entries.push(Entry {
                class,
                source,
                packed: self.written + u32::from(local),
            });
        }
    }

    /// A draw of `vertices` vertices has been written.
    pub fn draw_written(&mut self, vertices: usize) {
        self.written += vertices as u32;
    }

    /// The sidecar, where any vertex can be lifted.
    pub fn sidecar(&self) -> Option<Vec<u8>> {
        (!self.entries.is_empty()).then(|| {
            println!("{} vertices the Quake's wave can lift", self.entries.len());
            ripple::write(&self.entries)
        })
    }
}
