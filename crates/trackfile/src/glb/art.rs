//! The art meshes of a glb: `oag/art/<n>` nodes, one `TRIANGLES` primitive each,
//! with the material and shadow role as node extras (ADR-0076).

use gltf::accessor::Iter;
use gltf::mesh::Semantic;
use serde_json::{Value, json};

use super::{
    Bin, ELEMENT_ARRAY_BUFFER, Error, TRIANGLES, UINT, anim, extras_of, identity, same_len,
};
use crate::art::{Art, ArtMaterial, ArtMesh, Blend, PadPlate, ShadowRole};

pub(super) const PREFIX: &str = "oag/art/";

/// Writes the art mesh nodes and answers each one's glb node index, in mesh
/// order.
pub(super) fn write(
    bin: &mut Bin,
    art: &Art,
    push: &mut impl FnMut(&str, Vec<Value>, Option<Value>) -> usize,
) -> Result<Vec<usize>, Error> {
    art.validate()?;
    let mut nodes = Vec::with_capacity(art.meshes.len());
    for (n, m) in art.meshes.iter().enumerate() {
        let idx: Vec<u8> = m.indices.iter().flat_map(|i| i.to_le_bytes()).collect();
        let attrs = json!({
            "POSITION": bin.positions(&m.positions),
            "NORMAL": bin.floats(&m.normals, "VEC3"),
            "TEXCOORD_0": bin.floats(&m.texcoords, "VEC2"),
            "COLOR_0": bin.floats(&m.colours, "VEC4"),
        });
        let indices = bin.add(
            &idx,
            UINT,
            "SCALAR",
            m.indices.len(),
            ELEMENT_ARRAY_BUFFER,
            None,
        );
        let mut extras = json!({
            "oag_name": m.name,
            "oag_blend": m.material.blend.tag(),
            "oag_culled": m.material.culled,
            "oag_lit": m.material.lit,
            "oag_shadow": m.shadow.tag(),
        });
        if let Some(t) = m.material.texture {
            extras["oag_texture"] = json!(t);
        }
        if let Some(r) = m.material.alpha_ref {
            extras["oag_alpha_ref"] = json!(r);
        }
        if let Some(g) = m.material.glow {
            extras["oag_glow"] = json!(g);
        }
        if let Some(t) = m.material.shine {
            extras["oag_shine"] = json!(t);
        }
        if let Some(waves) = m.material.water {
            extras["oag_water"] = if waves == ArtMaterial::WAVES {
                json!(true)
            } else {
                json!(waves)
            };
        }
        if let Some(rate) = m.scroll {
            extras["oag_scroll"] = json!(rate);
        }
        if m.layer != 0 {
            extras["oag_layer"] = json!(m.layer);
        }
        if let Some(pad) = m.pad {
            extras["oag_pad"] = json!(pad.tag());
        }
        if let Some(index) = m.pad_index {
            extras["oag_pad_index"] = json!(index);
        }
        if let Some(section) = m.section {
            extras["oag_section"] = json!(section);
        }
        if let Some(shader) = &m.shader {
            extras["oag_shader"] = json!(shader);
        }
        nodes.push(push(
            &format!("{PREFIX}{n}"),
            vec![json!({ "attributes": attrs, "indices": indices, "mode": TRIANGLES })],
            Some(extras),
        ));
    }
    Ok(nodes)
}

/// One art mesh node. A rest pose other than the identity is kept in
/// [`ArtMesh::transform`]; the caller refuses it unless an animation moves the
/// node, and a transform given as a matrix is refused here.
pub(super) fn read(index: usize, node: &gltf::Node<'_>, blob: &[u8]) -> Result<ArtMesh, Error> {
    let record = format!("{PREFIX}{index}");
    let transform = if identity(node) {
        None
    } else {
        Some(anim::trs_of(node).ok_or_else(|| Error::Transformed {
            record: record.clone(),
        })?)
    };
    let mesh = node
        .mesh()
        .ok_or_else(|| Error::Glb(format!("{record}: the node has no mesh")))?;
    let mut prims = mesh.primitives();
    let (Some(prim), None) = (prims.next(), prims.next()) else {
        return Err(Error::Glb(format!(
            "{record}: expected exactly one primitive"
        )));
    };
    if prim.mode() != gltf::mesh::Mode::Triangles {
        return Err(Error::accessor(&record, "mode", "not TRIANGLES"));
    }
    let floats = |semantic: Semantic, name: &str| -> Result<gltf::Accessor<'_>, Error> {
        prim.get(&semantic)
            .ok_or_else(|| Error::accessor(&record, name, "missing"))
    };
    let positions: Vec<[f32; 3]> =
        Iter::new(floats(Semantic::Positions, "POSITION")?, |_| Some(blob))
            .map(Iterator::collect)
            .ok_or_else(|| Error::accessor(&record, "POSITION", "not float VEC3"))?;
    let normals: Vec<[f32; 3]> = Iter::new(floats(Semantic::Normals, "NORMAL")?, |_| Some(blob))
        .map(Iterator::collect)
        .ok_or_else(|| Error::accessor(&record, "NORMAL", "not float VEC3"))?;
    let texcoords: Vec<[f32; 2]> = Iter::new(floats(Semantic::TexCoords(0), "TEXCOORD_0")?, |_| {
        Some(blob)
    })
    .map(Iterator::collect)
    .ok_or_else(|| Error::accessor(&record, "TEXCOORD_0", "not float VEC2"))?;
    let colours: Vec<[f32; 4]> = Iter::new(floats(Semantic::Colors(0), "COLOR_0")?, |_| Some(blob))
        .map(Iterator::collect)
        .ok_or_else(|| Error::accessor(&record, "COLOR_0", "not float VEC4"))?;
    for (name, len) in [
        ("NORMAL", normals.len()),
        ("TEXCOORD_0", texcoords.len()),
        ("COLOR_0", colours.len()),
    ] {
        same_len(&record, name, len, positions.len())?;
    }
    let indices: Vec<u32> = prim
        .indices()
        .and_then(|a| Iter::<u32>::new(a, |_| Some(blob)))
        .ok_or_else(|| Error::accessor(&record, "indices", "missing or not unsigned int SCALAR"))?
        .collect();

    let extras = extras_of(node).unwrap_or(Value::Null);
    let text = |key: &str| extras.get(key).and_then(Value::as_str);
    let flag =
        |key: &str, default: bool| extras.get(key).and_then(Value::as_bool).unwrap_or(default);
    let blend = match text("oag_blend") {
        None => Blend::Opaque,
        Some(tag) => Blend::from_tag(tag).ok_or_else(|| {
            Error::accessor(&record, "oag_blend", format!("unknown blend {tag:?}"))
        })?,
    };
    let shadow = match text("oag_shadow") {
        None => ShadowRole::Both,
        Some(tag) => ShadowRole::from_tag(tag).ok_or_else(|| {
            Error::accessor(
                &record,
                "oag_shadow",
                format!("unknown shadow role {tag:?}"),
            )
        })?,
    };
    let pad = text("oag_pad")
        .map(|tag| {
            PadPlate::from_tag(tag).ok_or_else(|| {
                Error::accessor(
                    &record,
                    "oag_pad",
                    format!("{tag:?} is not \"speedup\" or \"weapon\""),
                )
            })
        })
        .transpose()?;
    let pad_index = extras
        .get("oag_pad_index")
        .map(|v| {
            v.as_u64()
                .and_then(|i| u32::try_from(i).ok())
                .ok_or_else(|| Error::accessor(&record, "oag_pad_index", "not an index"))
        })
        .transpose()?;
    let index = |key: &str| {
        extras
            .get(key)
            .map(|v| {
                v.as_u64()
                    .and_then(|t| usize::try_from(t).ok())
                    .ok_or_else(|| Error::accessor(&record, key, "not an index"))
            })
            .transpose()
    };
    let texture = index("oag_texture")?;
    let byte = |key: &str| {
        extras
            .get(key)
            .map(|v| {
                v.as_u64()
                    .and_then(|r| u8::try_from(r).ok())
                    .ok_or_else(|| Error::accessor(&record, key, "not in 0..=255"))
            })
            .transpose()
    };
    let alpha_ref = byte("oag_alpha_ref")?;
    let glow = byte("oag_glow")?;
    let shine = index("oag_shine")?;
    let section = byte("oag_section")?;
    let scroll = extras
        .get("oag_scroll")
        .map(|v| {
            serde_json::from_value::<[f32; 2]>(v.clone())
                .ok()
                .filter(|rate| rate.iter().all(|r| r.is_finite()))
                .ok_or_else(|| Error::accessor(&record, "oag_scroll", "not two finite numbers"))
        })
        .transpose()?;
    let water = match extras.get("oag_water") {
        None | Some(Value::Bool(false)) => None,
        Some(Value::Bool(true)) => Some(ArtMaterial::WAVES),
        Some(v) => Some(
            v.as_f64()
                .map(|v| v as f32)
                .filter(|v| v.is_finite() && *v > 0.0)
                .ok_or_else(|| {
                    Error::accessor(&record, "oag_water", "neither true nor a size above zero")
                })?,
        ),
    };
    let layer = extras
        .get("oag_layer")
        .map(|v| {
            v.as_u64()
                .and_then(|l| u32::try_from(l).ok())
                .ok_or_else(|| {
                    Error::accessor(&record, "oag_layer", "not an unsigned 32-bit integer")
                })
        })
        .transpose()?
        .unwrap_or(0);
    Ok(ArtMesh {
        name: text("oag_name").unwrap_or("").to_string(),
        positions,
        normals,
        texcoords,
        colours,
        indices,
        material: ArtMaterial {
            texture,
            blend,
            culled: flag("oag_culled", true),
            lit: flag("oag_lit", false),
            alpha_ref,
            glow,
            shine,
            water,
        },
        shadow,
        layer,
        scroll,
        transform,
        pad,
        pad_index,
        section,
        shader: extras
            .get("oag_shader")
            .map(|v| {
                v.as_str()
                    .filter(|name| !name.is_empty())
                    .map(str::to_string)
                    .ok_or_else(|| Error::accessor(&record, "oag_shader", "not a name"))
            })
            .transpose()?,
    })
}
