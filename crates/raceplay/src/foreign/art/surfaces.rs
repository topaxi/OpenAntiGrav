//! The meshes of a track file's art that name a mod's shader (`oag_shader`), as the triangle
//! lists the shader is drawn over them with. The meshes stay in the track model, which draws
//! their material whether or not the shader can be drawn.

use std::sync::Arc;

use oag_mesh::mesh::{GpuVertex, ModelTexture, Texels, TextureSlots};
use oag_trackfile::art::{Art, Blend};

/// One mesh a shader is named for.
#[derive(Debug, Clone)]
pub struct Surface {
    /// The mesh's name, for the loader report.
    pub mesh: String,
    /// The `[shaders]` key it names.
    pub shader: String,
    /// A triangle list, the track model's own vertex bytes.
    pub vertices: Vec<GpuVertex>,
    /// Whether the material is single sided.
    pub culled: bool,
    /// A cut-out material's alpha-test reference: the shader is discarded where the material is.
    pub cutout: Option<f32>,
    /// The material's decoded texture, `(width, height, rgba)`.
    pub texture: Option<(u32, u32, Vec<u8>)>,
}

/// The surfaces of `art`. A mesh that moves, is a pad plate, or has a see-through material
/// keeps its material alone and says so: the first two are not where the mesh shader would put
/// them, and a shader over a blended material would not sort with what is behind it.
#[must_use]
pub fn surfaces(art: &Art, textures: &TextureSlots, report: &mut Vec<String>) -> Vec<Surface> {
    let mut out = Vec::new();
    for mesh in &art.meshes {
        let Some(shader) = &mesh.shader else {
            continue;
        };
        let refuse = |why: &str| {
            format!(
                "track shader {shader} on mesh {:?} left out: {why}; its material draws alone",
                mesh.name
            )
        };
        if mesh.transform.is_some() || mesh.pad.is_some() {
            report.push(refuse("the mesh moves or is a pad plate"));
            continue;
        }
        if !matches!(mesh.material.blend, Blend::Opaque | Blend::Cutout) {
            report.push(refuse(
                "its material is see-through (only opaque and cut-out)",
            ));
            continue;
        }
        let texture = match mesh.material.texture {
            None => None,
            Some(t) => match textures.get(t).and_then(Option::as_ref) {
                // The track model leaves out a mesh whose texture did not resolve.
                None => continue,
                Some(texture) => match rgba(texture) {
                    Some(rgba) => Some(rgba),
                    None => {
                        report.push(refuse("its texture is not an RGBA picture"));
                        continue;
                    }
                },
            },
        };
        let vertices = mesh
            .indices
            .iter()
            .map(|&i| super::vertex(mesh, i as usize, 0.0))
            .collect();
        out.push(Surface {
            mesh: mesh.name.clone(),
            shader: shader.clone(),
            vertices,
            culled: mesh.material.culled,
            cutout: (mesh.material.blend == Blend::Cutout)
                .then(|| f32::from(mesh.material.alpha_ref.unwrap_or(0)) / 255.0),
            texture,
        });
    }
    out
}

fn rgba(texture: &Arc<ModelTexture>) -> Option<(u32, u32, Vec<u8>)> {
    let base = match &texture.texels {
        Texels::Rgba8(base) => base,
        Texels::Chain(levels) | Texels::Authored(levels) => levels.first()?,
        _ => return None,
    };
    Some((texture.width, texture.height, base.clone()))
}
