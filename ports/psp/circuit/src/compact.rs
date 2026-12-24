//! The pack's draws rewritten at load for less work a triangle: 16-bit positions and
//! coordinates, 16-bit colour where nothing is lost, strips, and optionally no triangle longer
//! than the guard band forgives.
//!
//! Positions of every draw lie on one grid, a power of two apart, about one origin. A vertex two
//! draws share then has the same numbers under the same matrix in both and lands on the same
//! place of the screen. With an origin for each draw it lands a hair apart, and single pixels
//! of what is behind show along the seam.

use alloc::vec::Vec;

use glam::{Mat4, Quat, Vec3};
use oag_console_pack as pack;
use psp::sys::VertexType;

/// The edges a split draw leaves alone, in world units, and how long an edge may be for
/// each unit the camera stays away from it.
const SHORT: f32 = 48.0;
const PER_DISTANCE: f32 = 4.0;

#[derive(Clone, Copy)]
struct Vertex {
    uv: [f32; 2],
    colour: u32,
    position: [f32; 3],
}

/// Every draw's vertices and indices, in two blocks: the `psp` crate's allocator makes a
/// kernel block for each allocation, so thousands of small ones do not fit.
pub struct Set {
    /// Each draw starts on 16 bytes, as the GE wants it.
    vertices: Vec<u128>,
    indices: Vec<u16>,
    pub draws: Vec<Draw>,
}

impl Set {
    pub fn vertices(&self, draw: &Draw) -> *const u8 {
        self.vertices[draw.vertex_at..].as_ptr().cast()
    }

    pub fn indices(&self, draw: &Draw) -> &[u16] {
        &self.indices[draw.index_at..][..draw.index_count]
    }

    /// Writes `rgb` over every vertex colour of `draw`, the alpha kept, and returns the
    /// bytes written through, for the caller to write back from the cache.
    #[allow(dead_code)] // the circuit viewer recolours nothing
    pub fn recolour(&mut self, draw: usize, rgb: [u8; 3]) -> Option<(*const u8, usize)> {
        let draw = self.draws.get(draw)?;
        let narrow = draw.kind.contains(VertexType::COLOR_5650)
            && !draw.kind.contains(VertexType::COLOR_8888);
        let (stride, unique) = (if narrow { 12 } else { 16 }, draw.unique as usize);
        let blocks = &mut self.vertices[draw.vertex_at..];
        let len = (unique * stride).min(blocks.len() * 16);
        // SAFETY: a `u128` block is 16 bytes of any value, and `len` is inside them.
        let bytes =
            unsafe { core::slice::from_raw_parts_mut(blocks.as_mut_ptr().cast::<u8>(), len) };
        for vertex in bytes.chunks_exact_mut(stride) {
            // Two 16-bit coordinates stand first.
            if narrow {
                let [r, g, b] = rgb;
                let colour = to_565_near(r, g, b);
                vertex[4..6].copy_from_slice(&colour.to_le_bytes());
            } else {
                vertex[4..7].copy_from_slice(&rgb);
            }
        }
        Some((bytes.as_ptr(), bytes.len()))
    }

    pub fn sent(&self) -> usize {
        self.draws.iter().map(|d| d.index_count).sum()
    }

    pub fn triangles(&self) -> u32 {
        self.draws.iter().map(|d| d.triangles).sum()
    }
}

pub struct Draw {
    vertex_at: usize,
    index_at: usize,
    pub index_count: usize,
    pub strip: bool,
    pub kind: VertexType,
    pub model: Mat4,
    pub uv_scale: [f32; 2],
    pub uv_offset: [f32; 2],
    pub unique: u32,
    pub triangles: u32,
}

/// Where 16-bit positions lie in the world.
#[derive(Clone, Copy)]
pub struct Grid {
    pub step: f32,
    origin: [f32; 3],
}

impl Grid {
    /// The finest power of two apart on which every draw fits in 16 bits about one origin.
    pub fn new(geometry: &[pack::PspGeometry<'_>]) -> Self {
        let every = geometry
            .iter()
            .flat_map(|g| g.vertices.chunks_exact(pack::PSP_VERTEX).map(read));
        let (low, high) = bounds(every);
        let half = (0..3).fold(1.0_f32, |half, k| half.max((high[k] - low[k]) * 0.5));
        let mut step = 1.0 / 1024.0;
        while half / step > 30_000.0 {
            step *= 2.0;
        }
        // On a coarse multiple of the step, so the matrix holds it exactly.
        let coarse = step * 512.0;
        let origin = core::array::from_fn(|k| {
            let middle = if low[k] <= high[k] {
                (low[k] + high[k]) * 0.5
            } else {
                0.0
            };
            libm::roundf(middle / coarse) * coarse
        });
        Self { step, origin }
    }
}

fn read(v: &[u8]) -> Vertex {
    let f = |at: usize| f32::from_le_bytes([v[at], v[at + 1], v[at + 2], v[at + 3]]);
    Vertex {
        uv: [f(0), f(4)],
        colour: u32::from_le_bytes([v[8], v[9], v[10], v[11]]),
        position: [f(12), f(16), f(20)],
    }
}

fn bounds(vertices: impl Iterator<Item = Vertex>) -> ([f32; 3], [f32; 3]) {
    let mut low = [f32::MAX; 3];
    let mut high = [f32::MIN; 3];
    for v in vertices {
        for axis in 0..3 {
            low[axis] = low[axis].min(v.position[axis]);
            high[axis] = high[axis].max(v.position[axis]);
        }
    }
    (low, high)
}

fn midpoint(a: &Vertex, b: &Vertex) -> Vertex {
    let half = |a: f32, b: f32| (a + b) * 0.5;
    let [a0, a1, a2, a3] = a.colour.to_le_bytes();
    let [b0, b1, b2, b3] = b.colour.to_le_bytes();
    let mean = |a: u8, b: u8| ((u16::from(a) + u16::from(b)) / 2) as u8;
    Vertex {
        uv: [half(a.uv[0], b.uv[0]), half(a.uv[1], b.uv[1])],
        colour: u32::from_le_bytes([mean(a0, b0), mean(a1, b1), mean(a2, b2), mean(a3, b3)]),
        position: [
            half(a.position[0], b.position[0]),
            half(a.position[1], b.position[1]),
            half(a.position[2], b.position[2]),
        ],
    }
}

/// The camera's distance to the edge `a` to `b`, over samples of its path.
fn distance(path: &[[f32; 3]], a: [f32; 3], b: [f32; 3]) -> f32 {
    let along: [f32; 3] = core::array::from_fn(|k| b[k] - a[k]);
    let squared = along.iter().map(|v| v * v).sum::<f32>().max(1.0);
    let mut best = f32::MAX;
    for p in path {
        let t = ((0..3).map(|k| (p[k] - a[k]) * along[k]).sum::<f32>() / squared).clamp(0.0, 1.0);
        let apart: [f32; 3] = core::array::from_fn(|k| a[k] + t * along[k] - p[k]);
        best = best.min(apart.iter().map(|v| v * v).sum());
    }
    libm::sqrtf(best)
}

/// Halves the edges that could leave the guard band: longer than [`SHORT`] and longer than
/// [`PER_DISTANCE`] times the camera's closest pass. The rule looks at the edge alone, so both
/// triangles beside it cut it at the same place.
fn split(vertices: &mut Vec<Vertex>, triangles: &mut Vec<[u16; 3]>, path: &[[f32; 3]]) {
    // Each long edge met, and its midpoint if it is cut.
    let mut middles: Vec<((u16, u16), Option<u16>)> = Vec::new();
    let mut todo = core::mem::take(triangles);
    todo.reverse();
    'triangle: while let Some(t) = todo.pop() {
        let mut edges: [(f32, usize); 3] = core::array::from_fn(|i| {
            let a = vertices[usize::from(t[i])].position;
            let b = vertices[usize::from(t[(i + 1) % 3])].position;
            ((0..3).map(|k| (a[k] - b[k]) * (a[k] - b[k])).sum(), i)
        });
        edges.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
        for (squared, i) in edges {
            if squared <= SHORT * SHORT || vertices.len() >= 65_535 {
                break;
            }
            let [a, b, c] = [t[i], t[(i + 1) % 3], t[(i + 2) % 3]];
            let edge = (a.min(b), a.max(b));
            let middle = match middles.binary_search_by_key(&edge, |m| m.0) {
                Ok(at) => middles[at].1,
                Err(at) => {
                    let (from, to) = (vertices[usize::from(edge.0)], vertices[usize::from(edge.1)]);
                    let near = distance(path, from.position, to.position) * PER_DISTANCE;
                    let new = (squared > near * near).then(|| {
                        vertices.push(midpoint(&from, &to));
                        (vertices.len() - 1) as u16
                    });
                    middles.insert(at, (edge, new));
                    new
                }
            };
            if let Some(middle) = middle {
                todo.push([middle, b, c]);
                todo.push([a, middle, c]);
                continue 'triangle;
            }
        }
        triangles.push(t);
    }
}

/// The third vertex, if `triangle` has the edge `a` to `b` in that order.
fn across(triangle: [u16; 3], a: u16, b: u16) -> Option<u16> {
    (0..3).find_map(|i| {
        (triangle[i] == a && triangle[(i + 1) % 3] == b).then(|| triangle[(i + 2) % 3])
    })
}

/// The list as one strip, runs joined by empty triangles, the order of drawing kept.
fn strip(triangles: &[[u16; 3]]) -> Vec<u16> {
    let mut out: Vec<u16> = Vec::new();
    let mut run = Vec::new();
    let mut i = 0;
    while i < triangles.len() {
        let t = triangles[i];
        // Begin so that the next triangle can follow, if any way round allows it.
        let turn = triangles
            .get(i + 1)
            .and_then(|&next| {
                (0..3).find(|&r| across(next, t[(r + 2) % 3], t[(r + 1) % 3]).is_some())
            })
            .unwrap_or(0);
        run.clear();
        run.extend([t[turn], t[(turn + 1) % 3], t[(turn + 2) % 3]]);
        i += 1;
        while let Some(&next) = triangles.get(i) {
            let (p, q) = (run[run.len() - 2], run[run.len() - 1]);
            let found = if (run.len() - 2) % 2 == 0 {
                across(next, p, q)
            } else {
                across(next, q, p)
            };
            let Some(x) = found else { break };
            run.push(x);
            i += 1;
        }
        if let Some(&last) = out.last() {
            out.push(last);
            out.push(run[0]);
            if out.len() % 2 == 1 {
                out.push(run[0]);
            }
        }
        out.extend_from_slice(&run);
    }
    out
}

fn to_565(colour: u32) -> Option<u16> {
    let [r, g, b, a] = colour.to_le_bytes();
    let exact = |v: u8, bits: u32| {
        let top = v >> (8 - bits);
        (top << (8 - bits) | top >> (2 * bits - 8)) == v
    };
    (a == 255 && exact(r, 5) && exact(g, 6) && exact(b, 5))
        .then(|| u16::from(r >> 3) | u16::from(g >> 2) << 5 | u16::from(b >> 3) << 11)
}

/// The nearest 16-bit colour.
fn to_565_near(r: u8, g: u8, b: u8) -> u16 {
    let near = |v: u8, top: u16| (u16::from(v) * top + 127) / 255;
    near(r, 31) | near(g, 63) << 5 | near(b, 31) << 11
}

/// `guard` is the camera's path, to split against, or nothing to leave the triangles whole.
pub fn convert_all(
    geometry: &[pack::PspGeometry<'_>],
    grid: Grid,
    guard: Option<&[[f32; 3]]>,
    mut progress: impl FnMut(usize, usize),
) -> Set {
    let vertices: usize = geometry
        .iter()
        .map(|g| g.vertices.len() / pack::PSP_VERTEX)
        .sum();
    let indices: usize = geometry.iter().map(|g| g.indices.len() / 2).sum();
    let mut set = Set {
        vertices: Vec::with_capacity(vertices + vertices / 4),
        indices: Vec::with_capacity(indices + indices / 4),
        draws: Vec::with_capacity(geometry.len()),
    };
    for (i, source) in geometry.iter().enumerate() {
        progress(i, geometry.len());
        convert(&mut set, source, grid, guard);
    }
    set
}

fn convert(set: &mut Set, source: &pack::PspGeometry<'_>, grid: Grid, guard: Option<&[[f32; 3]]>) {
    // One index for one vertex, so that a strip can see which triangles share an edge.
    let bytes_of =
        |i: u16| &source.vertices[usize::from(i) * pack::PSP_VERTEX..][..pack::PSP_VERTEX];
    let count = source.vertices.len() / pack::PSP_VERTEX;
    let mut order: Vec<u16> = (0..count).map(|i| i as u16).collect();
    order.sort_unstable_by_key(|&i| bytes_of(i));
    let mut named = vec![0_u16; count];
    let mut vertices: Vec<Vertex> = Vec::with_capacity(count);
    for (at, &i) in order.iter().enumerate() {
        if at == 0 || bytes_of(order[at - 1]) != bytes_of(i) {
            vertices.push(read(bytes_of(i)));
        }
        named[usize::from(i)] = (vertices.len() - 1) as u16;
    }
    let mut triangles: Vec<[u16; 3]> = source
        .indices
        .chunks_exact(6)
        .map(|t| {
            let at = |i: usize| named[usize::from(u16::from_le_bytes([t[i], t[i + 1]]))];
            [at(0), at(2), at(4)]
        })
        .collect();
    if let Some(path) = guard {
        split(&mut vertices, &mut triangles, path);
    }

    let Grid { step, origin } = grid;
    let mut uv_low = [f32::MAX; 2];
    let mut uv_high = [f32::MIN; 2];
    for v in &vertices {
        for k in 0..2 {
            uv_low[k] = uv_low[k].min(v.uv[k]);
            uv_high[k] = uv_high[k].max(v.uv[k]);
        }
    }
    let range: [f32; 2] = core::array::from_fn(|k| (uv_high[k] - uv_low[k]).max(1.0 / 512.0));
    let narrow = vertices.iter().all(|v| to_565(v.colour).is_some());
    let stride = if narrow { 12 } else { 16 };
    let mut bytes = Vec::with_capacity(vertices.len() * stride);
    for v in &vertices {
        for k in 0..2 {
            let q = libm::roundf((v.uv[k] - uv_low[k]) / range[k] * 32_767.0) as u16;
            bytes.extend_from_slice(&q.to_le_bytes());
        }
        match to_565(v.colour) {
            Some(colour) if narrow => bytes.extend_from_slice(&colour.to_le_bytes()),
            _ => bytes.extend_from_slice(&v.colour.to_le_bytes()),
        }
        for k in 0..3 {
            let q = libm::roundf((v.position[k] - origin[k]) / step) as i16;
            bytes.extend_from_slice(&q.to_le_bytes());
        }
        bytes.resize(bytes.len().next_multiple_of(stride), 0);
    }
    let vertex_at = set.vertices.len();
    set.vertices.extend(bytes.chunks(16).map(|chunk| {
        let mut block = [0; 16];
        block[..chunk.len()].copy_from_slice(chunk);
        u128::from_le_bytes(block)
    }));

    let listed: Vec<u16> = triangles.iter().flatten().copied().collect();
    let stripped = strip(&triangles);
    let is_strip = stripped.len() < listed.len();
    let colour = if narrow {
        VertexType::COLOR_5650
    } else {
        VertexType::COLOR_8888
    };
    let sent = if is_strip { &stripped } else { &listed };
    let index_at = set.indices.len();
    set.indices.extend_from_slice(sent);
    set.draws.push(Draw {
        vertex_at,
        index_at,
        index_count: sent.len(),
        strip: is_strip,
        kind: VertexType::TEXTURE_16BIT
            | colour
            | VertexType::VERTEX_16BIT
            | VertexType::INDEX_16BIT
            | VertexType::TRANSFORM_3D,
        model: Mat4::from_scale_rotation_translation(
            Vec3::splat(step * 32_768.0),
            Quat::IDENTITY,
            Vec3::from_array(origin),
        ),
        uv_scale: range.map(|r| r * 32_768.0 / 32_767.0),
        uv_offset: uv_low,
        unique: vertices.len() as u32,
        triangles: triangles.len() as u32,
    });
}
