//! Reads the display lists a program hands to the graphics chip and boils each down to a line,
//! so that two builds can be compared picture by picture.

use crate::memory::{Memory, VIDEO};

/// What one list comes to.
pub struct Digest {
    /// Of its commands and everything they point at. Addresses do not count.
    pub commands: u64,
    pub words: u32,
    /// Of the vertices of every triangle in the order drawn, and how many effect triangles
    /// there were. Those that are black, so add nothing, do not count.
    pub vertices: u64,
    pub triangles: u32,
    /// Of the chip's whole state at every draw.
    pub state: u64,
}

const EMPTY: u64 = 0xcbf2_9ce4_8422_2325;
/// A list this long never ended.
const LONGEST: u32 = 200_000;
const RECTANGLES: u32 = 6;
/// The effects' vertices: coordinates and position as floats, colour of 32 bits.
const EFFECT: u32 = 0x19f;

fn mix(hash: &mut u64, value: u32) {
    *hash = (*hash ^ u64::from(value)).wrapping_mul(0x0100_0000_01b3);
}

fn mix_bytes(hash: &mut u64, bytes: &[u8]) {
    for part in bytes.chunks(4) {
        let mut word = [0; 4];
        word[..part.len()].copy_from_slice(part);
        mix(hash, u32::from_le_bytes(word));
    }
}

/// The bytes of a vertex of the type `kind`.
fn vertex_size(kind: u32) -> u32 {
    let part = |at: u32, mask: u32| kind >> at & mask;
    let width = |format: u32| [0, 1, 2, 4][format as usize];
    let colour = match part(2, 7) {
        0 => 0,
        7 => 4,
        _ => 2,
    };
    let parts = [
        (width(part(0, 3)), 2),
        (colour, 1),
        (width(part(5, 3)), 3),
        (width(part(7, 3)), 3),
    ];
    let mut size: u32 = 0;
    let mut widest = 1;
    for (width, count) in parts.into_iter().filter(|p| p.0 > 0) {
        size = size.next_multiple_of(width) + width * count;
        widest = widest.max(width);
    }
    size.next_multiple_of(widest)
}

struct Reader {
    digest: Digest,
    registers: [u32; 256],
    matrices: [[u32; 16]; 4],
    matrix_at: [usize; 4],
    base: u32,
    vertices: u32,
    indices: u32,
}

/// Reads the list at `address` to its end.
pub fn read(memory: &mut Memory, address: u32) -> Digest {
    let mut reader = Reader {
        digest: Digest {
            commands: EMPTY,
            words: 0,
            vertices: EMPTY,
            triangles: 0,
            state: EMPTY,
        },
        registers: [0; 256],
        matrices: [[0; 16]; 4],
        matrix_at: [0; 4],
        base: 0,
        vertices: 0,
        indices: 0,
    };
    let mut at = address;
    let mut back = Vec::new();
    while reader.digest.words <= LONGEST {
        let word = memory.word(at);
        at += 4;
        reader.digest.words += 1;
        let (command, value) = (word >> 24, word & 0x00ff_ffff);
        match command {
            0x08 => at = reader.base | value,
            0x0a => {
                back.push(at);
                at = reader.base | value;
            }
            0x0b => at = back.pop().expect("a list returned that was not called"),
            0x0c => break,
            _ => {}
        }
        let counts = reader.command(memory, command, value);
        mix(&mut reader.digest.commands, counts.unwrap_or(0));
    }
    reader.digest
}

impl Reader {
    /// What of the command counts: not an address, for one.
    fn command(&mut self, memory: &mut Memory, command: u32, value: u32) -> Option<u32> {
        let whole = command << 24 | value;
        match command {
            0x01 => self.vertices = self.base | value,
            0x02 => self.indices = self.base | value,
            0x08 | 0x0a | 0x0b => {}
            0x10 => self.base = value << 8 & 0xff00_0000,
            0x04 => {
                self.state(memory, value);
                self.triangles(memory, value);
                self.draw(memory, value);
                return Some(whole);
            }
            0x3a | 0x3c | 0x3e | 0x40 => {
                self.matrix_at[(command as usize - 0x3a) / 2] = value as usize & 15;
                return Some(whole);
            }
            0x3b | 0x3d | 0x3f | 0x41 => {
                let which = (command as usize - 0x3b) / 2;
                self.matrices[which][self.matrix_at[which] & 15] = value;
                self.matrix_at[which] += 1;
                return Some(whole);
            }
            // Nothing, the clock of the texture unit and its two flushes: no state.
            0x00 | 0xc4 | 0xcb | 0xcc => return Some(whole),
            0xa0..0xb2 => {
                self.registers[command as usize] = value;
                return self.texture(memory, command, value);
            }
            _ => {
                self.registers[command as usize] = value;
                return Some(whole);
            }
        }
        None
    }

    /// The address and the width of a texture's level, the ninth of which is the palette.
    fn level(&self, level: usize) -> (u32, u32) {
        let (low, high) = match level {
            8 => (0xb0, 0xb1),
            _ => (0xa0 + level, 0xa8 + level),
        };
        let high = self.registers[high];
        (self.registers[low] | (high >> 16 & 15) << 24, high & 0xffff)
    }

    /// A texture's address and width: its first bytes count in the address's place.
    fn texture(&mut self, memory: &mut Memory, command: u32, value: u32) -> Option<u32> {
        let level = match command {
            0xa8..=0xaf => command as usize - 0xa8,
            0xb1 => 8,
            _ => return None,
        };
        let (address, _) = self.level(level);
        if address >= VIDEO {
            mix_bytes(&mut self.digest.commands, memory.at(address, 32));
        }
        (level < 8).then_some(value & 0xffff)
    }

    fn state(&mut self, memory: &mut Memory, draw: u32) {
        let hash = &mut self.digest.state;
        mix(hash, draw);
        for (at, value) in self.registers.iter().enumerate() {
            if !(0xa0..0xb2).contains(&at) {
                mix(hash, *value);
            }
        }
        for value in self.matrices.iter().flatten() {
            mix(hash, *value);
        }
        for level in 0..9 {
            let (address, width) = self.level(level);
            mix(&mut self.digest.state, width);
            if address >= VIDEO {
                mix_bytes(&mut self.digest.state, memory.at(address, 32));
            }
        }
    }

    /// The type of the vertices, the size of one, and the indices if there are any.
    fn input(&self, memory: &mut Memory, count: u32) -> (u32, u32, Option<Vec<u32>>) {
        let kind = self.registers[0x12];
        let indexed = kind >> 11 & 3 == 2;
        let indices = indexed.then(|| {
            let (pairs, _) = memory.at(self.indices, count as usize * 2).as_chunks();
            pairs
                .iter()
                .map(|i| u16::from_le_bytes(*i).into())
                .collect()
        });
        (kind, vertex_size(kind), indices)
    }

    fn triangles(&mut self, memory: &mut Memory, draw: u32) {
        let count = draw & 0xffff;
        let (kind, size, indices) = self.input(memory, count);
        if draw >> 16 & 7 == RECTANGLES || size == 0 {
            return;
        }
        let order = indices.unwrap_or_else(|| (0..count).collect());
        let effect = kind & 0x80_01ff == EFFECT;
        for corners in order.chunks(if effect { 3 } else { 1 }) {
            let mut bytes = Vec::new();
            for corner in corners {
                let from = self.vertices + corner * size;
                bytes.extend_from_slice(memory.at(from, size as usize));
            }
            if effect {
                let mut light = 0;
                for vertex in bytes.chunks_mut(size as usize) {
                    light |= vertex[8] | vertex[9] | vertex[10];
                    vertex[11] = 0;
                }
                if light == 0 {
                    continue;
                }
                self.digest.triangles += 1;
            }
            mix_bytes(&mut self.digest.vertices, &bytes);
        }
    }

    fn draw(&mut self, memory: &mut Memory, draw: u32) {
        let count = draw & 0xffff;
        let (_, size, indices) = self.input(memory, count);
        if size == 0 {
            return;
        }
        let hash = &mut self.digest.commands;
        let indexed = indices.is_some();
        let mut used = count;
        if let Some(indices) = indices {
            used = indices.iter().max().map_or(0, |i| i + 1);
            for index in indices {
                mix(hash, index);
            }
            self.indices += count * 2;
        }
        if draw >> 16 & 7 != RECTANGLES {
            let bytes = (used * size) as usize & !3;
            mix_bytes(hash, memory.at(self.vertices, bytes));
        }
        if !indexed {
            self.vertices += count * size;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::BASE;

    #[test]
    fn sizes_of_vertices() {
        // The effects' vertex, and 16-bit coordinates, 565 colour and 16-bit position.
        assert_eq!(vertex_size(EFFECT), 24);
        assert_eq!(vertex_size(2 | 4 << 2 | 2 << 7), 12);
    }

    /// The same three vertices from two addresses are the same picture, others are not.
    #[test]
    fn an_address_does_not_count_and_a_vertex_does() {
        let mut memory = Memory::new();
        let mut digest = |vertices: u32, first: u32| {
            let at = vertices & 0x00ff_ffff;
            let list = [
                0x1008_0000,
                0x1200_0180,
                0x0100_0000 | at,
                0x0403_0003,
                0x0c00_0000,
            ];
            for (i, word) in list.into_iter().enumerate() {
                memory.set_word(BASE + 4 * i as u32, word);
            }
            for i in 0..9 {
                memory.set_word(vertices + 4 * i, first + i);
            }
            let digest = read(&mut memory, BASE);
            (digest.commands, digest.vertices, digest.state)
        };
        let one = digest(BASE + 0x1000, 1);
        assert_eq!(one, digest(BASE + 0x2000, 1));
        assert_ne!(one, digest(BASE + 0x1000, 2));
    }
}
