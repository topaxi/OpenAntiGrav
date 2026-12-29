//! The falls' water height, as a texture: tiling value noise with its slopes, so the shader
//! has a surface to light and the mip chain flattens it with distance instead of sparkling.

/// Texels a side.
const SIDE: u32 = 256;
/// Noise cells a side in the coarse octave; the shader's world sizes are of one of these.
pub const CELLS: u32 = 16;

fn hash(x: u32, y: u32, seed: u32) -> f32 {
    let mut h = x
        .wrapping_mul(0x8da6_b343)
        .wrapping_add(y.wrapping_mul(0xd816_3841))
        .wrapping_add(seed.wrapping_mul(0xcb1a_b31f));
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h >> 8) as f32 / 16_777_216.0
}

fn value(x: f32, y: f32, cells: u32, seed: u32) -> f32 {
    let (cx, cy) = (x.floor() as u32, y.floor() as u32);
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (fx, fy) = (ease(x.fract()), ease(y.fract()));
    let at = |dx: u32, dy: u32| hash((cx + dx) % cells, (cy + dy) % cells, seed);
    let top = at(0, 0) + (at(1, 0) - at(0, 0)) * fx;
    let bottom = at(0, 1) + (at(1, 1) - at(0, 1)) * fx;
    top + (bottom - top) * fy
}

fn height(x: u32, y: u32) -> f32 {
    let at = |cells: u32, seed: u32| {
        let scale = cells as f32 / SIDE as f32;
        value(x as f32 * scale, y as f32 * scale, cells, seed)
    };
    at(CELLS, 1) * 0.62 + at(CELLS * 2, 2) * 0.26 + at(CELLS * 4, 3) * 0.12
}

/// `R` the height, `G` and `B` its slopes across and down (`0.5` flat), side and texels.
#[must_use]
pub fn texels() -> (u32, Vec<u8>) {
    let heights: Vec<f32> = (0..SIDE * SIDE)
        .map(|i| height(i % SIDE, i / SIDE))
        .collect();
    let at = |x: u32, y: u32| heights[((y % SIDE) * SIDE + x % SIDE) as usize];
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    // A slope of one height unit a cell is full scale.
    let per_cell = SIDE as f32 / CELLS as f32 / 2.0;
    let mut out = Vec::with_capacity((SIDE * SIDE * 4) as usize);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let dx = (at(x + 1, y) - at(x + SIDE - 1, y)) * per_cell;
            let dy = (at(x, y + 1) - at(x, y + SIDE - 1)) * per_cell;
            out.extend([
                byte(at(x, y)),
                byte(0.5 + 0.5 * dx),
                byte(0.5 + 0.5 * dy),
                255,
            ]);
        }
    }
    (SIDE, out)
}
