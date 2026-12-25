//! The PSP's section: the same textures and geometry as the 3DS's, in the GE's own forms.

use oag_console_pack as pack;

use super::Texture;

/// The GE's swizzle: blocks of 16 bytes by 8 rows, one row of blocks after another.
fn swizzle(width: usize, height: usize, rgba: &[u8], format: pack::PspFormat) -> Vec<u8> {
    let row = width * 2;
    let mut out = vec![0; row * height];
    for y in 0..height {
        for x in 0..width {
            let p = &rgba[(y * width + x) * 4..][..4];
            let [r, g, b, a] = [p[0], p[1], p[2], p[3]].map(u16::from);
            let texel = match format {
                pack::PspFormat::Rgb565 => (b >> 3) << 11 | (g >> 2) << 5 | r >> 3,
                pack::PspFormat::Rgba4444 => {
                    (a >> 4) << 12 | (b >> 4) << 8 | (g >> 4) << 4 | r >> 4
                }
            };
            let byte = x * 2;
            let at = (y / 8 * (row / 16) + byte / 16) * 128 + (y % 8) * 16 + byte % 16;
            out[at..][..2].copy_from_slice(&texel.to_le_bytes());
        }
    }
    out
}

struct Swizzled {
    width: u16,
    height: u16,
    format: pack::PspFormat,
    lod_code: f32,
    levels: Vec<Vec<u8>>,
}

pub struct Blocks {
    textures: Vec<Swizzled>,
    geometry: Vec<(Vec<u8>, Vec<u8>)>,
}

impl Blocks {
    /// From the 3DS's vertices (position, coordinate with `t` up, colour) and the textures'
    /// RGBA8 levels. The GE takes `v = 0` as the first row and sides up to 512 texels.
    pub fn new(textures: &[Texture], geometry: &[(Vec<u8>, Vec<u8>)]) -> Self {
        let textures = textures
            .iter()
            .map(|t| {
                let (mut width, mut height) = (usize::from(t.width), usize::from(t.height));
                let format = match t.format {
                    pack::PicaFormat::Rgb565 => pack::PspFormat::Rgb565,
                    pack::PicaFormat::Rgba4444 => pack::PspFormat::Rgba4444,
                };
                let mut rgba: Vec<std::borrow::Cow<'_, [u8]>> =
                    t.rgba.iter().map(|l| l.as_slice().into()).collect();
                while width > 512 || height > 512 {
                    if rgba.len() > 1 {
                        rgba.remove(0);
                    } else {
                        let halved =
                            super::resize(width, height, &rgba[0], (width / 2, height / 2));
                        rgba[0] = halved.into();
                    }
                    (width, height) = (width / 2, height / 2);
                }
                Swizzled {
                    width: width as u16,
                    height: height as u16,
                    format,
                    lod_code: t.lod_code,
                    levels: rgba
                        .iter()
                        .enumerate()
                        .map(|(level, l)| swizzle(width >> level, height >> level, l, format))
                        .collect(),
                }
            })
            .collect();
        let geometry = geometry
            .iter()
            .map(|(vertices, indices)| {
                let reordered = vertices
                    .as_chunks::<{ pack::PICA_VERTEX }>()
                    .0
                    .iter()
                    .flat_map(|v| {
                        let t = f32::from_le_bytes([v[16], v[17], v[18], v[19]]);
                        let mut out = [0; pack::PSP_VERTEX];
                        out[..4].copy_from_slice(&v[12..16]);
                        out[4..8].copy_from_slice(&(1.0 - t).to_le_bytes());
                        out[8..12].copy_from_slice(&v[20..24]);
                        out[12..].copy_from_slice(&v[..12]);
                        out
                    })
                    .collect();
                (reordered, indices.clone())
            })
            .collect();
        Self { textures, geometry }
    }

    pub fn section(&self) -> pack::Psp<'_> {
        pack::Psp {
            textures: self
                .textures
                .iter()
                .map(|t| pack::PspTexture {
                    width: t.width,
                    height: t.height,
                    format: t.format,
                    lod_code: t.lod_code,
                    levels: t.levels.iter().map(Vec::as_slice).collect(),
                })
                .collect(),
            geometry: self
                .geometry
                .iter()
                .map(|(vertices, indices)| pack::PspGeometry { vertices, indices })
                .collect(),
        }
    }
}

/// What the GE may not draw right, counted over the views round the circuit with the PSP's
/// screen (480x272, the same camera as the program, the visibility sets on).
///
/// The GE's drawing space is 4096 pixels square with the screen in its middle. `near` are
/// triangles with vertices on both sides of the near plane, `guard` triangles wholly in front
/// of it with a corner outside that space.
pub fn clipping(built: &pack::Pack<'_>, near_plane: f32) {
    let path = super::camera::Path::new(&built.path);
    let tan_y = (super::camera::FOV_Y * 0.5).tan();
    let tan_x = tan_y * 480.0 / 272.0;
    let (mut views, mut distance) = (0_u64, 0.0);
    let (mut near_sum, mut near_most, mut guard_sum, mut guard_most) = (0_u64, 0, 0_u64, 0);
    let mut hit = vec![(false, false); built.draws.len()];
    while distance < path.length() {
        let view = path.view(distance);
        let in_sight = path.visible(distance);
        let (mut near, mut guard) = (0_u64, 0_u64);
        for (i, (draw, geometry)) in built.draws.iter().zip(&built.psp.geometry).enumerate() {
            if draw.sections & in_sight == 0
                || !super::camera::sees_in(&view, tan_x, tan_y, draw.centre, draw.radius)
            {
                continue;
            }
            let corners: Vec<oag_core::math::Vec3> = geometry
                .vertices
                .as_chunks::<{ pack::PSP_VERTEX }>()
                .0
                .iter()
                .map(|v| {
                    let p = [12, 16, 20]
                        .map(|at| f32::from_le_bytes([v[at], v[at + 1], v[at + 2], v[at + 3]]));
                    view.transform_point3(oag_core::math::Vec3::from_array(p))
                })
                .collect();
            for triangle in geometry.indices.as_chunks::<6>().0 {
                let p = [0, 2, 4].map(|at| {
                    corners[usize::from(u16::from_le_bytes([triangle[at], triangle[at + 1]]))]
                });
                let behind = p.iter().filter(|p| -p.z < near_plane).count();
                // Wholly off one side of the screen: nothing to lose.
                let off = |value: fn(&oag_core::math::Vec3) -> f32, tan: f32| {
                    p.iter().all(|p| value(p) > -p.z * tan)
                        || p.iter().all(|p| value(p) < p.z * tan)
                };
                if behind == 3 || off(|p| p.x, tan_x) || off(|p| p.y, tan_y) {
                    continue;
                }
                if behind > 0 {
                    near += 1;
                    hit[i].0 = true;
                } else if p.iter().any(|p| {
                    let x = 240.0 * p.x / (-p.z * tan_x);
                    let y = 136.0 * p.y / (-p.z * tan_y);
                    x.abs() > 2048.0 || y.abs() > 2048.0
                }) {
                    guard += 1;
                    hit[i].1 = true;
                }
            }
        }
        near_sum += near;
        guard_sum += guard;
        near_most = near_most.max(near);
        guard_most = guard_most.max(guard);
        views += 1;
        distance += 3.0;
    }
    let crossing = hit.iter().filter(|h| h.0).count();
    let dropped = hit.iter().filter(|h| h.1).count();
    println!(
        "PSP clipping over {views} views: triangles across the near plane ({near_plane}) mean {} max {near_most}, \
         past the guard band mean {} max {guard_most}; draws that ever cross {crossing}, ever pass the band {dropped}, of {}",
        near_sum / views,
        guard_sum / views,
        built.draws.len()
    );
}
