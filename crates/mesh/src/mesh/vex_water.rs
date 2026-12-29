//! `enhanced` water on a `.vex` circuit: this project's own sea for a title whose original
//! draws none.
//!
//! Pulse and Pure draw their sea as a plain textured mesh, and Pure its open sea in four passes
//! (`super::vex_sea`). Under `enhanced` the batches that bind a listed water texture
//! (`oag_title::water`) and the open sea are drawn with HD's sea law
//! (`super::rcs::water`, `docs/rendering/water.md`): two taps of a wave normal map scrolled in
//! opposite directions, light times a colour, a sun glint and a reflection: the circuit mirrored
//! by [`reflected`] about [`height`], or the sky where there is no planar target. The shader's
//! own branch is `shade.wesl`'s kind [`ENHANCED_KIND`].
//!
//! **Everything but the law's shape is this project's own, chosen, not measured**: the normal
//! map is generated ([`super::water_normal`]); the colour is the mean of the surface's own
//! texture; the taps run on the world's `x` and `z`, not the surface's texture coordinates
//! (a Pulse sea repeats its texture anywhere from sixteen times to once across a kilometre,
//! so the surface's own coordinates give no wave size), at [`WAVE_SIZE`] units a tile; the
//! reflectivity and the glint are tuned for the picture. No other disc is read.

pub mod in_view;

use std::sync::Arc;

use super::{DrawCall, Model, ModelTexture, Texels, slots, water_normal};
use crate::mesh::rcs::{Tap, lay, sea_block};

/// `program[1]` of an enhanced water entry: the family `shade.wesl` and `water.wesl` branch on.
/// HD's four families are 1 to 4.
pub const ENHANCED_KIND: f32 = 5.0;

/// The seed of the generated normal map.
const SEED: u32 = 0x5ea0_0001;

/// How many world units one tile of the normal map spans.
pub const WAVE_SIZE: f32 = 240.0;

/// The reflection's weight.
const REFLECTIVITY: f32 = 0.22;

/// The glint's power and colour.
const SPECULAR_POWER: f32 = 90.0;
const SPECULAR_COLOUR: [f32; 3] = [0.9, 0.95, 1.0];

/// What [`enhanced`] did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// The texture slots tagged as water.
    pub slots: usize,
    /// The draws laid over them, and their vertices.
    pub draws: usize,
    pub vertices: usize,
    /// Listed names no slot bound, and slots whose texels this cannot average.
    pub missing: Vec<String>,
    pub unread: usize,
}

/// A texture label against a listed name: the file name without its extension, any case.
fn names_match(label: &str, name: &str) -> bool {
    let file = label.rsplit(['\\', '/']).next().unwrap_or(label);
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    let wanted = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    stem.eq_ignore_ascii_case(wanted)
}

/// The mean of a texture's base level as `0..1` RGB, or `None` for texels this cannot read.
fn mean_colour(texture: &ModelTexture) -> Option<[f32; 3]> {
    let base: &[u8] = match &texture.texels {
        Texels::Rgba8(bytes) => bytes,
        Texels::Chain(levels) | Texels::Authored(levels) => levels.first()?,
        _ => return None,
    };
    let count = base.len() / 4;
    if count == 0 {
        return None;
    }
    let mut sum = [0u64; 3];
    for texel in base.as_chunks::<4>().0 {
        for (total, &byte) in sum.iter_mut().zip(texel) {
            *total += u64::from(byte);
        }
    }
    Some(sum.map(|total| total as f32 / (count as f32 * 255.0)))
}

/// The two taps: HD's sea (`Tap::sea`) with the scale in tiles per world unit, both carried
/// along the world velocity `flow` (world units a second, on `x` and `z`).
///
/// A tap fetches `p * scale + t * scroll` at world point `p`; the pattern moves with the
/// velocity `w` where the fetch is `(p - w t) * scale`, so each tap's scroll takes `-scale * w`
/// on top of its own drift. The two taps keep drifting against each other, now about the
/// flow: the picture is not stretched and the normal map is read as before. `size` is the units
/// one tile spans.
fn taps(flow: [f32; 2], size: f32) -> [Tap; 2] {
    let [a, b] = Tap::sea();
    let k = 1.0 / size;
    let scaled = |tap: Tap| {
        let scale = [tap.scale[0] * k, tap.scale[1] * k];
        Tap {
            scale,
            scroll: [
                tap.scroll[0] - scale[0] * flow[0],
                tap.scroll[1] - scale[1] * flow[1],
            ],
            ..tap
        }
    };
    [scaled(a), scaled(b)]
}

/// The steady rate, in texture units a second, of a texture-offset track: `None`
/// for a surface with no track, one that scales its coordinate, steps, or changes its pace.
///
/// A track that runs a ramp and stops a few frames before its loop wraps (every one on a water
/// surface) is read at its ramp's rate, so the wave motion carries on smoothly where the
/// original's picture steps back by the part of a tile it left out
/// (`docs/rendering/water.md`, "Enhanced: the water flows").
#[must_use]
pub fn steady_rate(track: &super::AnimTrack) -> Option<[f32; 2]> {
    let transform = match track {
        super::AnimTrack::Psp(transform) => transform,
        super::AnimTrack::Scroll(rate) => return Some(*rate),
        _ => return None,
    };
    let offset = &transform.offset;
    let unit = if transform.seconds_per_key > 0.0 {
        transform.seconds_per_key
    } else {
        1.0 / 60.0
    };
    let scaled = transform.scale.values.iter().any(|&v| v != (256, 256));
    if transform.step
        || scaled
        || offset.times.len() < 2
        || offset.times.len() != offset.values.len()
    {
        return None;
    }
    let rates: Vec<[f32; 2]> = offset
        .times
        .windows(2)
        .zip(offset.values.windows(2))
        .filter(|(t, _)| t[1] > t[0])
        .map(|(t, v)| {
            let seconds = f32::from(t[1] - t[0]) * unit;
            [
                f32::from(v[1].0 - v[0].0) / 256.0 / seconds,
                f32::from(v[1].1 - v[0].1) / 256.0 / seconds,
            ]
        })
        .collect();
    let first = *rates.first()?;
    let same = |r: &[f32; 2]| (r[0] - first[0]).abs() < 1.0e-4 && (r[1] - first[1]).abs() < 1.0e-4;
    (rates.iter().all(same) && first != [0.0, 0.0]).then_some(first)
}

/// The world velocity (units a second, `x` and `z`) the pattern of the original's texture has
/// across the batches drawn over `ranges`: where `uv + offset(t)` is sampled, a texel's place is
/// where `uv = c - offset(t)`, so the pattern moves by `-J * d(offset)/dt`, `J` being the
/// triangle's world-per-texture-unit matrix. Averaged over the triangles of every batch with a
/// steady track by their area seen from above, so one texture's surfaces share one velocity and
/// the wave field has no seam where two batches meet. The second value is the largest angle any
/// triangle's own velocity makes against the mean (a mirrored triangle turns it half way round).
/// `[0, 0]` where no batch has a steady track.
#[must_use]
pub fn flow_of(model: &Model, ranges: &[std::ops::Range<u32>]) -> ([f32; 2], f32) {
    let mut sum = [0.0f32; 2];
    let mut total = 0.0f32;
    let mut each = Vec::new();
    for range in ranges {
        let indices = &model.indices[range.start as usize..range.end as usize];
        let Some(&first) = indices.first() else {
            continue;
        };
        let anim = model.vertices[first as usize].anim;
        let Some(rate) = (anim as usize)
            .checked_sub(1)
            .and_then(|at| model.anim_tracks.get(at))
            .and_then(steady_rate)
        else {
            continue;
        };
        for tri in indices.as_chunks::<3>().0 {
            let v = tri.map(|i| &model.vertices[i as usize]);
            let w = |k: usize| {
                [
                    v[k].position[0] - v[0].position[0],
                    v[k].position[2] - v[0].position[2],
                ]
            };
            let t = |k: usize| {
                [
                    v[k].texcoord[0] - v[0].texcoord[0],
                    v[k].texcoord[1] - v[0].texcoord[1],
                ]
            };
            let (w1, w2, t1, t2) = (w(1), w(2), t(1), t(2));
            let det = t1[0] * t2[1] - t1[1] * t2[0];
            let area = (w1[0] * w2[1] - w1[1] * w2[0]).abs();
            if det.abs() < 1.0e-9 || area < 1.0e-6 {
                continue;
            }
            // J = W * T^-1, with T = [t1 t2] and W = [w1 w2] as columns.
            let inverse = [[t2[1] / det, -t2[0] / det], [-t1[1] / det, t1[0] / det]];
            let j = |row: usize| {
                [
                    w1[row] * inverse[0][0] + w2[row] * inverse[1][0],
                    w1[row] * inverse[0][1] + w2[row] * inverse[1][1],
                ]
            };
            let (jx, jz) = (j(0), j(1));
            let velocity = [
                -(jx[0] * rate[0] + jx[1] * rate[1]),
                -(jz[0] * rate[0] + jz[1] * rate[1]),
            ];
            sum[0] += velocity[0] * area;
            sum[1] += velocity[1] * area;
            total += area;
            each.push(velocity);
        }
    }
    if total <= 0.0 {
        return ([0.0; 2], 0.0);
    }
    let mean = [sum[0] / total, sum[1] / total];
    let heading = mean[1].atan2(mean[0]);
    let spread = each
        .iter()
        .map(|v| {
            let turn = (v[1].atan2(v[0]) - heading).abs();
            turn.min(std::f32::consts::TAU - turn)
        })
        .fold(0.0f32, f32::max);
    (mean, spread)
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn normalised(v: [f32; 3]) -> Option<[f32; 3]> {
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    (length > 1.0e-6).then(|| [v[0] / length, v[1] / length, v[2] / length])
}

/// The packed `Unorm8x4` tangent of a vertex with normal `n`: world `+x` made perpendicular to
/// it (`+z` where the normal runs along `x`), `w` at 255 so the shader's bitangent is
/// `cross(n, t)` unflipped.
fn packed_tangent(n: [f32; 3]) -> u32 {
    let along = |axis: [f32; 3]| {
        let d = n[0] * axis[0] + n[1] * axis[1] + n[2] * axis[2];
        normalised([axis[0] - n[0] * d, axis[1] - n[1] * d, axis[2] - n[2] * d])
    };
    let t = along([1.0, 0.0, 0.0])
        .or_else(|| along([0.0, 0.0, 1.0]))
        .unwrap_or([1.0, 0.0, 0.0]);
    let byte = |v: f32| ((v * 0.5 + 0.5) * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
    u32::from_le_bytes([byte(t[0]), byte(t[1]), byte(t[2]), 255])
}

/// Whether `model` carries an enhanced water entry, so the circuit's sky is wanted as the
/// reflection map (`sky_paraboloid::from_mesh`).
#[must_use]
pub fn is_tagged(model: &Model) -> bool {
    model
        .materials
        .iter()
        .any(|entry| entry.is_water_of_kind(ENHANCED_KIND))
}

/// Draws every batch of `model` that binds one of `names` as enhanced water.
///
/// See [`lay_on`] for what a tagged slot gets.
pub fn enhanced(model: &mut Model, names: &[&str]) -> Report {
    let missing = names
        .iter()
        .filter(|name| {
            !model
                .textures
                .iter()
                .flatten()
                .any(|texture| names_match(&texture.label, name))
        })
        .map(|name| (*name).to_string())
        .collect();
    let wanted = model
        .textures
        .iter()
        .map(|texture| {
            texture
                .as_ref()
                .is_some_and(|t| names.iter().any(|name| names_match(&t.label, name)))
                .then_some(WAVE_SIZE)
        })
        .collect::<Vec<_>>();
    Report {
        missing,
        ..lay_on(model, &wanted, &SHEETS)
    }
}

/// Draws every batch of `model` whose texture slot `wanted` marks as enhanced water, for a
/// track that says itself which of its surfaces are water, and how many units a wave tile spans.
pub fn enhanced_slots(model: &mut Model, wanted: &[Option<f32>]) -> Report {
    lay_on(model, wanted, &SHEETS)
}

/// Draws the open sea of `model` (`super::vex_sea`) as enhanced water in place of the
/// original's passes. Picked by its own slot, not by a name: a circuit's `sea` texture is
/// another thing.
pub fn enhanced_sea(model: &mut Model) -> Report {
    let sea = super::vex_sea::slot_of(model);
    let wanted = (0..model.textures.len())
        .map(|slot| (Some(slot) == sea).then_some(WAVE_SIZE))
        .collect::<Vec<_>>();
    let report = lay_on(model, &wanted, &OPEN_SEA);
    // The sea authors no vertex colour, so the loader's stand-in for a lit batch without one
    // is not light to multiply by.
    let ranges: Vec<_> = model
        .draws
        .iter()
        .filter(|draw| draw.texture == sea)
        .map(|draw| draw.range.clone())
        .collect();
    for range in ranges {
        for &i in &model.indices[range.start as usize..range.end as usize] {
            model.vertices[i as usize].colour = [1.0; 4];
        }
    }
    report
}

/// Whether vertex `v` of `model` names an enhanced water entry.
fn is_water_vertex(model: &Model, v: &crate::mesh::GpuVertex) -> bool {
    let entry = v.slots >> slots::MATERIAL_SHIFT;
    entry != 0
        && model
            .materials
            .get(entry as usize - 1)
            .is_some_and(|e| e.is_water_of_kind(ENHANCED_KIND))
}

/// The height of the tagged water, the plane a planar reflection mirrors about: the median of
/// the water triangles' heights weighted by their area seen from above, so a small sheet at
/// another height does not move it. `None` where nothing is tagged.
#[must_use]
pub fn height(model: &Model) -> Option<f32> {
    let mut triangles = Vec::new();
    for draw in model.draws.iter() {
        let indices = &model.indices[draw.range.start as usize..draw.range.end as usize];
        for tri in indices.as_chunks::<3>().0 {
            let v = tri.map(|i| &model.vertices[i as usize]);
            if !is_water_vertex(model, v[0]) {
                continue;
            }
            let [a, b, c] = v.map(|v| v.position);
            let area = ((b[0] - a[0]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[0] - a[0])).abs();
            triangles.push(((a[1] + b[1] + c[1]) / 3.0, area));
        }
    }
    triangles.sort_by(|a, b| a.0.total_cmp(&b.0));
    let half = triangles.iter().map(|(_, area)| area).sum::<f32>() * 0.5;
    let mut seen = 0.0;
    triangles.iter().find_map(|&(y, area)| {
        seen += area;
        (seen >= half).then_some(y)
    })
}

/// The highest water surface lying under any of `points` (x, z), if one does.
pub(crate) fn level_under(model: &Model, points: &[[f32; 2]]) -> Option<f32> {
    let mut level: Option<f32> = None;
    for draw in model.draws.iter() {
        let indices = &model.indices[draw.range.start as usize..draw.range.end as usize];
        for tri in indices.as_chunks::<3>().0 {
            let v = tri.map(|i| &model.vertices[i as usize]);
            if !is_water_vertex(model, v[0]) {
                continue;
            }
            let [a, b, c] = v.map(|v| v.position);
            let covers = points.iter().any(|&[x, z]| {
                let side = |p: [f32; 3], q: [f32; 3]| {
                    (q[0] - p[0]) * (z - p[2]) - (q[2] - p[2]) * (x - p[0])
                };
                let sides = [side(a, b), side(b, c), side(c, a)];
                sides.iter().all(|&s| s >= 0.0) || sides.iter().all(|&s| s <= 0.0)
            });
            if covers {
                let y = (a[1] + b[1] + c[1]) / 3.0;
                level = Some(level.map_or(y, |old| old.max(y)));
            }
        }
    }
    level
}

/// What a planar reflection of water at `height` draws: `model` without its water and without
/// the draws that lie wholly below the plane. A `.vex` circuit authors no reflect set, so this
/// is the whole circuit above the water, or what of it stands within `reach` units of the
/// water's own rectangle on the ground.
#[must_use]
pub fn reflected(model: &Model, height: f32, reach: Option<f32>) -> Model {
    let mut out = model.clone();
    let mut water = Footprint::default();
    for draw in model.draws.iter() {
        for &i in &model.indices[draw.range.start as usize..draw.range.end as usize] {
            let v = &model.vertices[i as usize];
            if is_water_vertex(model, v) {
                water.add(v.position);
            }
        }
    }
    let near = |vertices: &mut dyn Iterator<Item = [f32; 3]>| {
        reach.is_none_or(|reach| {
            let mut own = Footprint::default();
            vertices.for_each(|p| own.add(p));
            own.gap(&water) <= reach
        })
    };
    let keep = |draw: &crate::mesh::DrawCall| {
        let indices = &model.indices[draw.range.start as usize..draw.range.end as usize];
        let vertices = || indices.iter().map(|&i| &model.vertices[i as usize]);
        !vertices().any(|v| is_water_vertex(model, v))
            && (draw.moving
                || (vertices().any(|v| v.position[1] > height)
                    && near(&mut vertices().map(|v| v.position))))
    };
    out.draws.retain(keep);
    out.alpha_tested_draws.retain(keep);
    out.transparent_draws.retain(keep);
    out.shine_draws.clear();
    out.caustic = Default::default();
    out
}

/// A rectangle on the ground, by its least and greatest `x` and `z`.
struct Footprint {
    low: [f32; 2],
    high: [f32; 2],
}

impl Default for Footprint {
    fn default() -> Self {
        Self {
            low: [f32::INFINITY; 2],
            high: [f32::NEG_INFINITY; 2],
        }
    }
}

impl Footprint {
    fn add(&mut self, p: [f32; 3]) {
        for (k, v) in [p[0], p[2]].into_iter().enumerate() {
            self.low[k] = self.low[k].min(v);
            self.high[k] = self.high[k].max(v);
        }
    }

    /// The distance between two rectangles, 0 where they overlap.
    fn gap(&self, other: &Self) -> f32 {
        let [x, z] = [0, 1].map(|k| {
            (other.low[k] - self.high[k])
                .max(self.low[k] - other.high[k])
                .max(0.0)
        });
        x.hypot(z)
    }
}

/// What tells the open sea's entry from a sheet's.
struct Surface {
    /// Multiplies the texture's mean: the colour the surface is drawn in.
    colour: [f32; 3],
    /// The header's `rate`: above a half, the surface takes Pure's sea fog and not the
    /// circuit's (`pure_sea.wesl`).
    sea_fog: f32,
    /// Scales the sun glint's colour.
    glint: f32,
}

const SHEETS: Surface = Surface {
    colour: [1.0; 3],
    sea_fog: 0.0,
    glint: 1.0,
};

/// How much of the glint Pure's open sea keeps. At full strength the glint's lobe covers whole
/// swells near the track in broad pale patches (`docs/rendering/water.md`, "Pure's open sea").
const OPEN_SEA_GLINT: f32 = 0.25;

/// The original multiplies the sea's texture by a material colour in its passes, and fogs it by
/// its own ramp: without them the picture is grey and ends in a hard edge at the horizon
/// (`docs/rendering/water.md`, "Enhanced").
const OPEN_SEA: Surface = Surface {
    colour: super::vex_sea::SURFACE_COLOUR,
    sea_fog: 1.0,
    glint: OPEN_SEA_GLINT,
};

/// Makes the blended and cutout draws of a slot `is_water` accepts opaque ones. The PS2 pressing
/// authors an alpha in a river's texture where the PSP's is solid, and enhanced water covers what
/// is under it on both (`docs/rendering/water.md`, "Enhanced").
fn make_opaque(model: &mut Model, is_water: impl Fn(usize) -> bool) {
    let mut taken = Vec::new();
    for list in [&mut model.alpha_tested_draws, &mut model.transparent_draws] {
        taken.extend(list.extract_if(.., |draw| draw.texture.is_some_and(&is_water)));
    }
    if taken.is_empty() {
        return;
    }
    model.draws.extend(taken.into_iter().map(|draw| DrawCall {
        blend: None,
        blend_state: None,
        alpha_test_ref: None,
        depth_point: None,
        layer: oag_vex::vex::LAYER_DEFAULT,
        ..draw
    }));
    model.sort_by_layer();
}

/// Tags the texture slots `wanted` marks.
///
/// Per tagged texture slot: a three-entry glow-table block (the colour is the texture's own
/// mean), the generated normal map bound third. Per tagged vertex: the glow entry in its
/// `slots`, a tangent, and, where the batch authored no normals (the loader faces such a
/// vertex at `+z`), a normal from its triangles, turned to face up.
fn lay_on(model: &mut Model, wanted: &[Option<f32>], surface: &Surface) -> Report {
    let mut report = Report::default();
    let textures = model.textures.clone();
    make_opaque(model, |slot| {
        wanted.get(slot).copied().flatten().is_some()
            && textures[slot].as_deref().and_then(mean_colour).is_some()
    });
    let map = Arc::new(water_normal::texture(SEED));
    let mut entry_of: Vec<Option<u32>> = vec![None; model.textures.len()];
    for (slot, texture) in model.textures.iter().enumerate() {
        let (Some(texture), Some(size)) = (texture.as_ref(), wanted[slot]) else {
            continue;
        };
        let Some(mean) = mean_colour(texture) else {
            report.unread += 1;
            continue;
        };
        let ranges: Vec<_> = model
            .draws
            .iter()
            .filter(|draw| draw.texture == Some(slot))
            .map(|draw| draw.range.clone())
            .collect();
        let (flow, _) = flow_of(model, &ranges);
        let [first, second] = taps(flow, size);
        let mut block = sea_block(
            ENHANCED_KIND,
            std::array::from_fn(|k| mean[k] * surface.colour[k]),
            REFLECTIVITY,
            SPECULAR_POWER,
            SPECULAR_COLOUR.map(|channel| channel * surface.glint),
            [&first, &second],
        );
        block[0].speed = surface.sea_fog;
        let Some(at) = lay(&mut model.materials, &block) else {
            report.unread += 1;
            continue;
        };
        entry_of[slot] = Some(u32::try_from(at + 1).unwrap_or(0));
        report.slots += 1;
    }
    if report.slots == 0 {
        return report;
    }
    model.pad_masks.resize(model.textures.len(), None);
    for (slot, entry) in entry_of.iter().enumerate() {
        if entry.is_some() {
            model.pad_masks[slot] = Some(map.clone());
        }
    }
    let draw_entries: Vec<(std::ops::Range<u32>, u32)> = model
        .draws
        .iter()
        .filter_map(|draw| {
            let entry = entry_of.get(draw.texture?).copied().flatten()?;
            Some((draw.range.clone(), entry))
        })
        .collect();
    for (range, entry) in draw_entries {
        let triangles = &model.indices[range.start as usize..range.end as usize];
        let (Some(&first), Some(&last)) = (triangles.iter().min(), triangles.iter().max()) else {
            continue;
        };
        let mut accumulated = vec![[0.0f32; 3]; (last - first + 1) as usize];
        for tri in triangles.as_chunks::<3>().0 {
            let p = |i: u32| model.vertices[i as usize].position;
            let (a, b, c) = (p(tri[0]), p(tri[1]), p(tri[2]));
            let mut n = cross(
                [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
                [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
            );
            if n[1] < 0.0 {
                n = [-n[0], -n[1], -n[2]];
            }
            for &i in tri {
                let slot = &mut accumulated[(i - first) as usize];
                for k in 0..3 {
                    slot[k] += n[k];
                }
            }
        }
        for (offset, geometric) in accumulated.iter().enumerate() {
            let vertex = &mut model.vertices[first as usize + offset];
            if vertex.normal == [0.0, 0.0, 1.0]
                && let Some(n) = normalised(*geometric)
            {
                vertex.normal = n;
            }
            vertex.tangent = packed_tangent(vertex.normal);
            vertex.slots = (vertex.slots & slots::ROLE_MASK) | (entry << slots::MATERIAL_SHIFT);
            report.vertices += 1;
        }
        report.draws += 1;
    }
    report
}

#[cfg(test)]
mod tests;
