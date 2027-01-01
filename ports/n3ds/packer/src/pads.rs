//! The circuit's speed and weapon pads, which the desktop draws as models of their own,
//! put behind the circuit's in the same pack.

use anyhow::{Result, ensure};
use oag_mesh::mesh::{self, DrawCall, Model};
use std::ops::Range;

/// The vertices of each weapon pad once it is part of the circuit's model, in the order the
/// race counts the pads (`oag_mesh::mesh::Model::node_vertex_ranges`).
#[derive(Default)]
pub struct WeaponPads(Vec<Range<u32>>);

/// Where the speed pads' and the weapon pads' vertices start in the circuit's model.
#[derive(Default, Clone, Copy)]
pub struct Bases {
    pub speed: u32,
    pub weapon: u32,
}

impl WeaponPads {
    /// The weapon pad `vertex` belongs to.
    pub fn of(&self, vertex: u32) -> Option<u16> {
        let at = self.0.iter().position(|range| range.contains(&vertex))?;
        u16::try_from(at).ok()
    }
}

/// Puts `blob`'s pads behind the draws of `model`, the circuit built from the same file.
pub fn append(model: &mut Model, name: &str, blob: &[u8]) -> Result<(WeaponPads, Bases)> {
    let speed = add(model, mesh::build_pads(name, blob, None)?)?;
    let weapon = mesh::build_weapon_pads(name, blob, None)?;
    let ranges = weapon.node_vertex_ranges.clone();
    let base = add(model, weapon)?;
    let pads = WeaponPads(
        ranges
            .into_iter()
            .map(|r| r.start + base..r.end + base)
            .collect(),
    );
    Ok((
        pads,
        Bases {
            speed,
            weapon: base,
        },
    ))
}

/// Appends one class of pads, returning where its vertices start. The textures are the
/// file's own under the same ordinals, and the animated nodes the file's in the same
/// order; only the texture transforms are each model's own.
fn add(model: &mut Model, mut pads: Model) -> Result<u32> {
    let base = model.vertices.len() as u32;
    if pads.indices.is_empty() {
        return Ok(base);
    }
    ensure!(
        pads.anim_nodes.len() == model.anim_nodes.len(),
        "the pads' animated nodes are not the circuit's"
    );
    let (tracks, looks) = (model.anim_tracks.len() as u32, model.looks.len() as u16);
    let index = model.indices.len() as u32;
    for vertex in &mut pads.vertices {
        if vertex.anim != 0 {
            vertex.anim += tracks;
        }
    }
    model.anim_tracks.append(&mut pads.anim_tracks);
    model.looks.append(&mut pads.looks);
    model.vertices.append(&mut pads.vertices);
    model.indices.extend(pads.indices.iter().map(|i| i + base));
    for (to, from) in [
        (&mut model.draws, pads.draws),
        (&mut model.alpha_tested_draws, pads.alpha_tested_draws),
        (&mut model.transparent_draws, pads.transparent_draws),
    ] {
        for mut call in from {
            if let Some(slot) = call.texture {
                ensure!(
                    model.textures.get(slot).is_some_and(Option::is_some),
                    "a pad's texture {slot} is not the circuit's"
                );
            }
            call.range = call.range.start + index..call.range.end + index;
            if call.look.index != 0 {
                call.look.index += looks;
                call.look.vertices = call.look.vertices.start + base..call.look.vertices.end + base;
            }
            let call: DrawCall = call;
            to.push(call);
        }
    }
    Ok(base)
}
