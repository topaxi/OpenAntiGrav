//! The circuit as the disc holds it: `track.vex`'s batches handed to the GE where they lie,
//! with its palettised textures. Only the finest tier of each detail group, at rest, culled
//! by the authored visibility sections and the frustum.

use alloc::vec::Vec;
use core::ffi::c_void;

use glam::{Mat4, Vec3};
use oag_console_pack as pack;
use oag_vex::vex;
use psp::sys::{self, ClutPixelFormat, GuPrimitive, MipmapLevel, TexturePixelFormat, VertexType};

use crate::scene::Weight;
use crate::{camera, gu};

#[repr(C, align(16))]
#[derive(Clone, Copy)]
struct Block([u8; 16]);

/// A copy of `bytes` on 16 bytes, for the GE to read.
struct Aligned(Vec<Block>);

impl Aligned {
    fn new(bytes: &[u8]) -> Self {
        let mut blocks = vec![Block([0; 16]); bytes.len().div_ceil(16)];
        // SAFETY: the blocks hold at least `bytes.len()` bytes.
        unsafe {
            core::ptr::copy_nonoverlapping(bytes.as_ptr(), blocks.as_mut_ptr().cast(), bytes.len());
        }
        Self(blocks)
    }

    fn at(&self, offset: usize) -> *const u8 {
        // SAFETY: the callers stay inside what was copied.
        unsafe { self.0.as_ptr().cast::<u8>().add(offset) }
    }
}

struct Texture {
    width: u16,
    height: u16,
    bits: u8,
    swizzled: bool,
    palette: Aligned,
    entries: usize,
    /// Each level's offset in `texels` and its row in pixels.
    levels: Vec<(usize, u16)>,
    texels: Aligned,
    lod_code: f32,
}

struct Piece {
    /// Where the vertices are in the file.
    at: usize,
    count: usize,
    strip: bool,
    kind: u32,
    model: Mat4,
    centre: [f32; 3],
    radius: f32,
    texture: Option<usize>,
    material: pack::Material,
    culled: bool,
    writes_depth: bool,
    /// The visibility section its node is in, as a bit; every bit for one in none.
    sections: u64,
    /// Opaque, then cut out, then blended; within one, by the mesh's layer.
    order: (u8, u32),
}

pub struct Circuit {
    file: Aligned,
    textures: Vec<Option<Texture>>,
    pieces: Vec<Piece>,
    pub vertices: usize,
}

const LEVEL_NAMES: [MipmapLevel; 8] = [
    MipmapLevel::None,
    MipmapLevel::Level1,
    MipmapLevel::Level2,
    MipmapLevel::Level3,
    MipmapLevel::Level4,
    MipmapLevel::Level5,
    MipmapLevel::Level6,
    MipmapLevel::Level7,
];

impl Circuit {
    /// Nothing, to let a loaded one's memory go.
    pub fn empty() -> Self {
        Self {
            file: Aligned::new(&[]),
            textures: Vec::new(),
            pieces: Vec::new(),
            vertices: 0,
        }
    }

    pub fn load(source: &str, track: &str) -> Result<Self, std::string::String> {
        let mut disc = oag_source::title::open_source(source, Vec::new(), Vec::new())
            .map_err(|e| format!("{e:#}"))?;
        let data = disc.archives.read_name(track).map_err(|e| e.to_string())?;
        let text = |e: vex::Error| e.to_string();
        let nodes = vex::nodes(&data).map_err(text)?;
        let classes = vex::classes_of(&data).map_err(text)?;
        let world = vex::world_transforms(&data, &nodes);
        let textures = textures(&data, &nodes).map_err(text)?;
        // The desktop's placement (`oag_render::pvs::DrawSections::place`).
        let pvs = oag_vex::pvs::TrackPvs::from_nodes(&data, &nodes).map_err(|e| e.to_string())?;
        let governing =
            oag_vex::pvs::governing_sections(&data, &nodes).map_err(|e| e.to_string())?;

        // Each node's place among its parent's children.
        let mut seen = vec![0_usize; nodes.len()];
        let ordinal: Vec<usize> = nodes
            .iter()
            .map(|node| {
                node.parent.map_or(0, |parent| {
                    seen[parent] += 1;
                    seen[parent] - 1
                })
            })
            .collect();
        let coarse = |mut index: usize| {
            while let Some(parent) = nodes[index].parent {
                if Some(nodes[parent].class_id) == classes.lod_group && ordinal[index] > 0 {
                    return true;
                }
                index = parent;
            }
            false
        };

        let mut pieces = Vec::new();
        let mut vertices = 0;
        for (index, node) in nodes.iter().enumerate() {
            if Some(node.class_id) != classes.mesh || coarse(index) {
                continue;
            }
            let payload = &data[node.payload()];
            let materials = vex::mesh_materials(payload);
            let layer = vex::mesh_layer(payload, vex::LAYER_SCENE).unwrap_or(vex::LAYER_DEFAULT);
            let place = Mat4::from_cols_array(&world[index]);
            let sections = governing
                .get(index)
                .copied()
                .flatten()
                .filter(|&id| pvs.declares(id))
                .map_or(u64::MAX, |id| 1 << id);
            let grown = place
                .x_axis
                .truncate()
                .length()
                .max(place.y_axis.truncate().length())
                .max(place.z_axis.truncate().length());
            for list in [0, 1] {
                for span in vex::mesh_batch_spans(payload, list).map_err(text)? {
                    let batch = span.batch;
                    let (lo, hi) = (Vec3::from(batch.bounds.0), Vec3::from(batch.bounds.1));
                    let texture = materials
                        .get(usize::from(batch.material_index))
                        .copied()
                        .flatten()
                        .map(|m| m.texture as usize)
                        .filter(|&t| textures.get(t).is_some_and(Option::is_some));
                    let blend = if !batch.is_transparent() {
                        pack::Blend::Opaque
                    } else if batch.blend_class() == Some(vex::BlendClass::Additive) {
                        pack::Blend::Additive
                    } else {
                        pack::Blend::Alpha
                    };
                    // Half a step above the authored reference: `material` truncates it.
                    let alpha_ref = batch
                        .alpha_test_reference()
                        .map_or(0.0, |r| (f32::from(r) + 0.5) / 255.0);
                    let kind = u32::from(batch.vertex_type);
                    vertices += span.vertex_count;
                    pieces.push(Piece {
                        at: node.payload().start + span.vertex_bytes.start,
                        count: span.vertex_count,
                        strip: batch.primitive_type == vex::PRIM_TRIANGLE_STRIP,
                        kind,
                        // The GE reads a 16-bit position as a fraction of 32768, as the
                        // batch's own scale expects.
                        model: place * Mat4::from_scale(Vec3::splat(batch.scale)),
                        centre: place.transform_point3((lo + hi) * 0.5).to_array(),
                        radius: (hi - lo).length() * 0.5 * grown,
                        texture,
                        sections,
                        culled: batch.is_culled(),
                        writes_depth: blend == pack::Blend::Opaque,
                        order: (
                            match (blend, batch.is_alpha_tested()) {
                                (pack::Blend::Opaque, false) => 0,
                                (pack::Blend::Opaque, true) => 1,
                                _ => 2,
                            },
                            layer,
                        ),
                        material: pack::Material {
                            surface: pack::Surface::Other,
                            blend,
                            alpha_ref,
                            glow: 0.0,
                        },
                    });
                }
            }
        }
        pieces.sort_by_key(|p| p.order);
        Ok(Self {
            file: Aligned::new(&data),
            textures,
            pieces,
            vertices,
        })
    }

    pub fn batches(&self) -> usize {
        self.pieces.len()
    }

    /// The batches in a section of `in_sight` that the camera can see.
    pub fn draw(
        &self,
        screen: &mut gu::Gpu,
        view: &Mat4,
        tan: (f32, f32),
        in_sight: u64,
        weight: &mut Weight,
    ) {
        let mut bound = None;
        for piece in &self.pieces {
            if piece.sections & in_sight == 0
                || !camera::sees_in(view, tan.0, tan.1, piece.centre, piece.radius)
            {
                continue;
            }
            screen.material(&piece.material, piece.culled, piece.writes_depth);
            if bound != Some(piece.texture) {
                bound = Some(piece.texture);
                match piece.texture.and_then(|t| self.textures[t].as_ref()) {
                    Some(texture) => bind(screen, texture),
                    None => screen.texture(None),
                }
            }
            weight.draws += 1;
            weight.vertices += piece.count as u32;
            weight.triangles += if piece.strip {
                piece.count.saturating_sub(2) as u32
            } else {
                piece.count as u32 / 3
            };
            // SAFETY: the vertices are inside the file's copy, which was written back, and
            // the flags are the ones the file declares for them.
            unsafe {
                sys::sceGuTexScale(1.0, 1.0);
                sys::sceGuTexOffset(0.0, 0.0);
                // Batches without a colour of their own take this one.
                sys::sceGuColor(0xffd1_c7bf);
                sys::sceGuSetMatrix(sys::MatrixMode::Model, &gu::matrix(piece.model));
                sys::sceGuDrawArray(
                    if piece.strip {
                        GuPrimitive::TriangleStrip
                    } else {
                        GuPrimitive::Triangles
                    },
                    VertexType::from_bits_truncate(piece.kind as i32) | VertexType::TRANSFORM_3D,
                    piece.count as i32,
                    core::ptr::null(),
                    self.file.at(piece.at).cast::<c_void>(),
                );
            }
        }
    }
}

fn textures(data: &[u8], nodes: &[vex::Node]) -> Result<Vec<Option<Texture>>, vex::Error> {
    let lods = vex::texture_lods(data)?;
    Ok(vex::stored_textures(data, nodes)?
        .into_iter()
        .enumerate()
        .map(|(i, stored)| {
            let t = stored?;
            let mut levels = Vec::new();
            let mut at = 0;
            for level in 0..usize::from(t.mip_count).clamp(1, LEVEL_NAMES.len()) {
                let (w, h) = ((t.width >> level).max(1), (t.height >> level).max(1));
                let stride = vex::texture_row_stride(w, t.bits_per_pixel);
                // A level below 8 texels is narrower than the GE's row; stop before it.
                if at + stride * usize::from(h) > t.texels.len() || (level > 0 && w.min(h) < 8) {
                    break;
                }
                let row = stride * 8 / usize::from(t.bits_per_pixel);
                levels.push((at, row as u16));
                at += stride * usize::from(h);
            }
            let lod = lods.get(i).copied().flatten();
            Some(Texture {
                width: t.width,
                height: t.height,
                bits: t.bits_per_pixel,
                swizzled: t.flags & 1 != 0,
                palette: Aligned::new(t.palette),
                entries: t.palette.len() / 4,
                levels,
                texels: Aligned::new(t.texels),
                lod_code: oag_mesh::mesh::texlod_code::texlod_vertex_code(lod, u32::from(t.width)),
            })
        })
        .collect())
}

fn bind(screen: &mut gu::Gpu, texture: &Texture) {
    // SAFETY: state calls inside a frame; palette and texels live as long as the circuit
    // and were written back.
    unsafe {
        sys::sceGuEnable(sys::GuState::Texture2D);
        sys::sceGuClutMode(ClutPixelFormat::Psm8888, 0, 0xff, 0);
        sys::sceGuClutLoad((texture.entries / 8) as i32, texture.palette.at(0).cast());
        sys::sceGuTexMode(
            if texture.bits == 4 {
                TexturePixelFormat::PsmT4
            } else {
                TexturePixelFormat::PsmT8
            },
            texture.levels.len() as i32 - 1,
            0,
            i32::from(texture.swizzled),
        );
        for (level, (&(at, row), name)) in texture.levels.iter().zip(LEVEL_NAMES).enumerate() {
            sys::sceGuTexImage(
                name,
                i32::from((texture.width >> level).max(1)),
                i32::from((texture.height >> level).max(1)),
                i32::from(row),
                texture.texels.at(at).cast(),
            );
        }
    }
    screen.sampling(texture.levels.len(), texture.lod_code);
}
