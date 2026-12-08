//! The spherical-harmonic ambient an Omega hull is lit from.
//!
//! The circuit's `track.shprobes` ([`oag_vex::shprobes`]) blended at each craft's position, one
//! row of a small table per grid slot: nine rgb coefficients, then `(K, Ks, 1, 0)` with
//! `Ship diffuse brightness` and its `(shadow)` twin. The hull's pixel program evaluates
//! `(Ks + (K - Ks) * shadow) * max(0.01, SH(n))` from its row
//! (`mesh/shaders/shade.wesl`, `sh_hull_ambient`; `docs/ghidra/functions/ps4-omega-eu/hull-tone.md`).
//! **Not a render of our scene**: the original's coefficients are this file's too, so a circuit
//! with no file binds no table and leaves every hull on its constant ambient.
//!
//! The table is bound beside the shadow maps (`mesh_render::ShadowMaps::sh_probes`) and a hull
//! names its row through the same `env_layer` HD's environment probes use.

use std::cell::RefCell;

use oag_gpu::writes::Writes;
use oag_mesh::mesh_render::{
    ENV_PROBE_FORMAT, ENV_PROBE_LAYERS, ENV_PROBE_SIZE, SH_PROBE_BYTES, SH_PROBE_ROW, SH_PROBE_ROWS,
};
use oag_vex::psp2_probes::Psp2Probes;
use oag_vex::shprobes::{ShProbes, Taps};

/// Which title's probe source backs [`HullSh`].
#[derive(Debug, Clone)]
pub enum ProbeSource {
    Omega {
        probes: ShProbes,
        /// `Lighting.Ship diffuse brightness`.
        k: f32,
        /// Its `(shadow)` twin, `k` where the file authors none.
        ks: f32,
    },
    Psp2 {
        probes: Psp2Probes,
        /// `Lighting.Ship diffuse brightness`.
        diffuse_k: f32,
        /// `Lighting.Ship reflect brightness`.
        reflect_k: f32,
        /// `Lighting.Ship specular brightness`.
        specular_k: f32,
        /// `Lighting.Ship specular power`.
        specular_power: f32,
    },
}

/// The two states of `OAG_DEBUG_HULL_SHADE_STATE`, the two knockouts of the hull's shadow term
/// (`docs/ghidra/functions/ps4-omega-eu/hull-tone.md`, "The shadow term, read by knockout"):
/// the sun colour at 0 and one ambient scale at 4, the other at 0. A leaves `K 4, Ks 0`, so the
/// hull draws `4 * shadow * SH`; B leaves `K 0, Ks 4`, so it draws `4 * (1 - shadow) * SH`.
/// The knockout law has no engine-light term (same page and section), so the engine light stays
/// off in both and no light is added to the sum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HullShadeState {
    A,
    B,
}

impl HullShadeState {
    /// The hull's `(K, Ks)` in this state.
    fn weights(self) -> (f32, f32) {
        match self {
            Self::A => (4.0, 0.0),
            Self::B => (0.0, 4.0),
        }
    }
}

/// The state `OAG_DEBUG_HULL_SHADE_STATE` names, read once. Unset, or any other text, is none and
/// leaves the hull alone.
fn hull_shade_state() -> Option<HullShadeState> {
    static STATE: std::sync::OnceLock<Option<HullShadeState>> = std::sync::OnceLock::new();
    *STATE.get_or_init(|| parse_hull_shade_state(std::env::var("OAG_DEBUG_HULL_SHADE_STATE").ok()))
}

/// The value of `OAG_DEBUG_HULL_SHADE_STATE` as a state: `a` or `b`, as typed or trimmed.
fn parse_hull_shade_state(value: Option<String>) -> Option<HullShadeState> {
    match value?.trim() {
        "a" => Some(HullShadeState::A),
        "b" => Some(HullShadeState::B),
        _ => None,
    }
}

/// The light a craft's hull is drawn with: `light` itself, or with the sun colour at 0 where
/// `OAG_DEBUG_HULL_SHADE_STATE` names a state. The circuit's own scene block keeps its light; the
/// zeroed light reaches every block built from the hull's scene, the Shine block (which also
/// draws the circuit's shine passes) included.
#[must_use]
pub(crate) fn hull_light(light: oag_mesh::mesh_render::Light) -> oag_mesh::mesh_render::Light {
    if hull_shade_state().is_some() {
        oag_mesh::mesh_render::Light {
            sun: [0.0; 3],
            ..light
        }
    } else {
        light
    }
}

/// The SPU lights a craft's hull is drawn with: `lights` itself, or none where
/// `OAG_DEBUG_HULL_SHADE_STATE` names a state. The knockout law has no engine-light term
/// (`docs/ghidra/functions/ps4-omega-eu/hull-tone.md`, "The shadow term, read by knockout"), and
/// an added light in both states would pull their ratio toward one half.
#[must_use]
pub(crate) fn hull_spu_lights(
    lights: oag_mesh::mesh_render::SpuLights,
) -> oag_mesh::mesh_render::SpuLights {
    if hull_shade_state().is_some() {
        oag_mesh::mesh_render::SpuLights::none()
    } else {
        lights
    }
}

/// The six faces the 2048 hull program reads from the blended cube: the `+Y` face is
/// `ibl2 + ibl3` (the secondary program's `add sa4, sa4, sa6`), `-Y` stays `ibl3`
/// (`docs/ghidra/functions/vita-2048-eu-v104/hull-colour.md`, "The shader, corrected").
fn hull_faces(mut cube: [[f32; 3]; 6]) -> [[f32; 3]; 6] {
    for ch in 0..3 {
        cube[2][ch] += cube[3][ch];
    }
    cube
}

/// A circuit's probes and the weights its `.envsettings` authors.
#[derive(Debug, Clone)]
pub struct HullSh {
    pub source: ProbeSource,
}

const CRAFTS: usize = SH_PROBE_ROWS;
const TEXELS: usize = SH_PROBE_ROW;

impl HullSh {
    fn is_psp2(&self) -> bool {
        matches!(self.source, ProbeSource::Psp2 { .. })
    }

    fn taps(&self, position: [f32; 3]) -> Taps {
        match &self.source {
            ProbeSource::Omega { probes, .. } => probes.locate(position),
            ProbeSource::Psp2 { probes, .. } => Taps {
                from: probes.nearest(position),
                to: 0,
                weight: 0.0,
            },
        }
    }

    /// Evaluates the probe row for a craft at `position`.
    pub fn row(&self, position: [f32; 3]) -> [f32; TEXELS * 4] {
        self.row_of(self.taps(position), position)
    }

    fn row_of(&self, taps: Taps, position: [f32; 3]) -> [f32; TEXELS * 4] {
        match &self.source {
            ProbeSource::Omega { probes, k, ks } => {
                let coefficients = probes.blend(taps);
                let mut row = [0.0; TEXELS * 4];
                for (texel, rgb) in row
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .zip(coefficients.as_chunks::<3>().0)
                {
                    texel[..3].copy_from_slice(rgb);
                }
                let (k, ks) = hull_shade_state().map_or((*k, *ks), HullShadeState::weights);
                row[(TEXELS - 1) * 4..].copy_from_slice(&[k, ks, 1.0, 0.0]);
                row
            }
            ProbeSource::Psp2 {
                probes,
                diffuse_k,
                reflect_k,
                specular_k,
                specular_power,
            } => {
                let ibl = hull_faces(probes.hull_cube(position));
                let mut row = [0.0; TEXELS * 4];
                for (i, face) in ibl.iter().enumerate() {
                    row[i * 4..i * 4 + 3].copy_from_slice(face);
                }
                row[6 * 4..6 * 4 + 4].copy_from_slice(&[*specular_k, *specular_power, 0.0, 0.0]);
                row[(TEXELS - 1) * 4..].copy_from_slice(&[*diffuse_k, *reflect_k, 2.0, 0.0]);
                row
            }
        }
    }
}

/// A 2048 row as written: its reflection probe and the row itself.
type Psp2Written = (usize, [f32; TEXELS * 4]);

/// The table on the GPU and what each craft's row was last written from.
#[derive(Debug)]
pub struct ShAmbient {
    hull: HullSh,
    buffer: wgpu::Buffer,
    env_texture: Option<wgpu::Texture>,
    env_view: Option<wgpu::TextureView>,
    /// The taps each row holds, so a craft that has not moved between probes writes nothing.
    written: RefCell<[Option<Taps>; CRAFTS]>,
    /// The row and reflection probe each 2048 row holds: its cube moves with the craft between
    /// the probe segments, which the taps do not name.
    written_psp2: RefCell<[Option<Psp2Written>; CRAFTS]>,
}

impl ShAmbient {
    /// The table, every row unflagged until its craft writes it.
    #[must_use]
    pub fn new(device: &wgpu::Device, hull: HullSh) -> Self {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("spherical-harmonic ambient"),
            size: SH_PROBE_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let (env_texture, env_view) = if hull.is_psp2() {
            let (w, h) = ENV_PROBE_SIZE;
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("2048 hull reflection probes"),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: ENV_PROBE_LAYERS,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: ENV_PROBE_FORMAT,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let view = tex.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            });
            (Some(tex), Some(view))
        } else {
            (None, None)
        };
        Self {
            hull,
            buffer,
            env_texture,
            env_view,
            written: RefCell::new(Default::default()),
            written_psp2: RefCell::new([None; CRAFTS]),
        }
    }

    /// The table, for `ShadowMaps::sh_probes`.
    #[must_use]
    pub fn buffer(&self) -> &wgpu::Buffer {
        &self.buffer
    }

    /// The reflection probe array for 2048's `track.probes`, or `None` on Omega.
    #[must_use]
    pub fn env_view(&self) -> Option<&wgpu::TextureView> {
        self.env_view.as_ref()
    }

    /// Whether this table is backed by 2048's `track.probes` (reflection in `env_probe_tex`).
    #[must_use]
    pub fn is_psp2(&self) -> bool {
        self.hull.is_psp2()
    }

    /// Writes the row of grid slot `craft` for a craft at `position`, and for 2048 also uploads
    /// the nearest probe's reflection map into `env_texture` layer `2 * craft + 1`.
    pub fn write(&self, queue: &dyn Writes, craft: usize, position: [f32; 3]) {
        if craft >= CRAFTS {
            return;
        }
        let taps = self.hull.taps(position);
        let row = self.hull.row_of(taps, position);
        if self.hull.is_psp2() {
            if self.written_psp2.borrow()[craft] == Some((taps.from, row)) {
                return;
            }
        } else if self.written.borrow()[craft] == Some(taps) {
            return;
        }
        queue.write_buffer(
            &self.buffer,
            (craft * TEXELS * 16) as u64,
            bytemuck::cast_slice(&row),
        );
        if let (ProbeSource::Psp2 { probes, .. }, Some(tex)) =
            (&self.hull.source, self.env_texture.as_ref())
        {
            let rgba = probes
                .reflection_raw(taps.from)
                .and_then(|raw| oag_texture::gxt::decode_pvrtii_4bpp(raw, 64, 32))
                .map(|px| upscale_2x_rgba(&px, 64, 32))
                .unwrap_or_else(|| vec![0u8; 128 * 64 * 4]);
            let (w, h) = ENV_PROBE_SIZE;
            let _ = ENV_PROBE_FORMAT;
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: tex,
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: 0,
                        z: (2 * craft + 1) as u32,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                &rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(w * 4),
                    rows_per_image: Some(h),
                },
                wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
            );
        }
        self.written.borrow_mut()[craft] = Some(taps);
        self.written_psp2.borrow_mut()[craft] = Some((taps.from, row));
    }
}

fn upscale_2x_rgba(src: &[[u8; 4]], w: usize, h: usize) -> Vec<u8> {
    let dw = w * 2;
    let dh = h * 2;
    let mut dst = vec![255u8; dw * dh * 4];
    for y in 0..dh {
        let sy = (y as f32 + 0.5) * 0.5 - 0.5;
        let y0 = sy.floor().clamp(0.0, (h - 1) as f32) as usize;
        let y1 = (y0 + 1).min(h - 1);
        let fy = (sy - y0 as f32).clamp(0.0, 1.0);
        for x in 0..dw {
            let sx = (x as f32 + 0.5) * 0.5 - 0.5;
            let x0 = sx.floor().clamp(0.0, (w - 1) as f32) as usize;
            let x1 = (x0 + 1).min(w - 1);
            let fx = (sx - x0 as f32).clamp(0.0, 1.0);
            let p00 = src[y0 * w + x0];
            let p10 = src[y0 * w + x1];
            let p01 = src[y1 * w + x0];
            let p11 = src[y1 * w + x1];
            let out = (y * dw + x) * 4;
            for c in 0..3 {
                let top = f32::from(p00[c]) * (1.0 - fx) + f32::from(p10[c]) * fx;
                let bot = f32::from(p01[c]) * (1.0 - fx) + f32::from(p11[c]) * fx;
                dst[out + c] = (top * (1.0 - fy) + bot * fy + 0.5) as u8;
            }
        }
    }
    dst
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_up_face_is_ibl2_plus_ibl3() {
        let mut cube = [[0.0; 3]; 6];
        for (i, face) in cube.iter_mut().enumerate() {
            *face = [0.1 * (i + 1) as f32; 3];
        }
        let faces = hull_faces(cube);
        assert!((faces[2][0] - 0.7).abs() < 1e-6, "{faces:?}");
        assert_eq!(faces[3], cube[3], "-Y is ibl3 alone");
        assert_eq!(faces[0], cube[0]);
        assert_eq!(faces[5], cube[5]);
    }

    #[test]
    fn hull_shade_state_parses_a_and_b_only() {
        let parse = |text: &str| parse_hull_shade_state(Some(text.to_owned()));
        assert_eq!(parse("a"), Some(HullShadeState::A));
        assert_eq!(parse(" b "), Some(HullShadeState::B));
        assert_eq!(parse("A"), None);
        assert_eq!(parse("ab"), None);
        assert_eq!(parse(""), None);
        assert_eq!(parse_hull_shade_state(None), None);
    }
}
