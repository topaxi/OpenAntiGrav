//! The track meshes 2048 draws only into its refraction target, never in the main view.
//!
//! `Environment_Load` (`0x8102f6d0`) matches each mesh object's name against
//! `wohdmeshrefract`. The match is a case-insensitive substring, and a hit sets
//! instance flag `0x20`. `TrackPass_FilterSubmesh` (`0x813b9670`) then rejects
//! that flag in the main view's pass kind 0, and draws only flags `0x30` into
//! the half-size target the glass samples as `screenSpaceRefractionTex`.
//! Confidence 82, evidence in
//! `docs/ghidra/functions/vita-2048-eu-v104/refraction-pass.md`. HD's
//! counterpart is chunk render flag `0x10` (`rcsmodel::RENDER_BEHIND_GLASS`).
//! Omega's loader (`0x015fb4c0`) sets the same flag into record `+0xa0` and its
//! filter `0x01605760` makes the same two tests (confidence 80,
//! `docs/ghidra/functions/ps4-omega-eu/refraction-pass.md`).
//!
//! **Outside Zone mode only.** The Zone passes (kinds 2 to 4 on the Vita at
//! `0x813b96e6`, 3 to 5 on Omega) never reach the `0x20` test, so a Zone race
//! keeps these meshes in its main view; the caller skips this in Zone.
//!
//! The rule is the environment track model's alone: the original applies it
//! in `Environment_Load` only, so a caller applies it to the circuit, never to
//! a craft or prop.
//!
//! **The target is drawn** ([`split_refraction_target`]): the left-out meshes and the
//! `wohdmeshreflect` ones (flags `0x30`) go to the model the refraction target draws, which the
//! tunnel glass samples (`psp2::refraction`). Its size is half the main surface
//! ([`target_size`]), its camera the main one with the clip `x` and `y` rows times 0.75
//! (`FUN_81019fc6`), HD's narrowing. Its single-sided drawing is **inherited from HD**: the
//! Vita's cull state there is unread.

use oag_rcs::rcsmodel::psp2;

use super::super::scene::{keep_drawn_textures, single_sided};
use crate::mesh::rcs::BehindGlass;
use crate::mesh::{Model, slots};

/// The Maya export tag that sends a mesh to the refraction target alone.
pub const TAG: &str = "wohdmeshrefract";

/// Whether a mesh object of this name is left out of the main view.
#[must_use]
pub fn leaves_main_view(name: &str) -> bool {
    name.to_ascii_lowercase().contains(TAG)
}

/// The Maya export tag that sends a mesh into the refraction target while it stays in the main view.
pub const REFLECT_TAG: &str = "wohdmeshreflect";

/// Whether a mesh object of this name is drawn into the refraction target: flags `0x30`, the
/// refract and reflect tags (`TrackPass_FilterSubmesh`, pass kind 1).
#[must_use]
pub fn is_in_target(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.contains(TAG) || name.contains(REFLECT_TAG)
}

/// The Maya export tag of a mesh fogged with the circuit's alternate pair,
/// `Lighting.Fog Alternate Color`: instance flag `0x1000` binds that pair as `fogColour`
/// (`TrackPass_DrawRefractionTarget`, `0x813b3990`).
///
/// Wipeout 2048's alone: Omega's loader sets the same flag, but its executable names no
/// alternate pair (`docs/ghidra/functions/ps4-omega-eu/refraction-pass.md`), so its meshes all
/// keep the primary one.
pub const ALTERNATE_FOG_TAG: &str = "wohdsecondaryfog";

/// Whether a mesh object of this name takes the alternate fog pair.
#[must_use]
pub fn takes_alternate_fog(name: &str) -> bool {
    name.to_ascii_lowercase().contains(ALTERNATE_FOG_TAG)
}

/// The refraction target's size in pixels: half the main surface (`FUN_81035b10` creates it
/// at `(width >> 1, height >> 1)`), kept at that size whatever the window's, as HD's is.
///
/// The Vita's main surface is 960x544 (Vita3K capture, `docs/ghidra/functions/vita-2048-eu-v104/exposure.md`),
/// so 480x272, measured. **Omega's target is not traced**: it takes the same halving of its
/// 1920x1080 surface, 960x540, inherited.
#[must_use]
pub const fn target_size(ps4: bool) -> (u32, u32) {
    if ps4 { (960, 540) } else { (480, 272) }
}

/// What the split of one track model came to.
#[derive(Debug, Default)]
pub struct Split {
    /// Mesh objects left out of the main view.
    pub out: usize,
    /// Mesh objects drawn into the refraction target (flags `0x30`).
    pub in_target: usize,
    /// The refraction target's draws, in two fog groups, each `None` when empty.
    pub target: BehindGlass,
    /// Vertices left in the main view that take the alternate fog pair
    /// ([`slots::SECOND_FOG`]).
    pub main_view_alternate: usize,
}

/// Removes from `model` every draw whose mesh object carries [`TAG`] and returns them, with
/// the `0x30` meshes that stay in the main view, as the model the refraction target draws.
/// `model` must be what [`super::build`] made of `model_blob`.
///
/// Two fog groups: 2048's meshes named [`ALTERNATE_FOG_TAG`] take the circuit's alternate pair,
/// the rest and all of Omega's the primary one. `main_view_fog` also tags the ones that stay in
/// the main view, which drops the road's Zone flag: pass `false` where the race grades by stage.
#[must_use]
pub fn split_refraction_target(model: &mut Model, model_blob: &[u8], main_view_fog: bool) -> Split {
    let Ok(container) = psp2::container::read(model_blob) else {
        return Split::default();
    };
    let Some(cpu) = container.section(model_blob, 0) else {
        return Split::default();
    };
    let ps4 = psp2::is_ps4(model_blob);
    let layout = psp2::nodes::Layout::for_ps4(ps4);
    let Some(scene) = psp2::nodes::read(cpu, layout) else {
        return Split::default();
    };
    let names: Vec<String> = scene
        .meshes
        .iter()
        .map(|m| m.name.to_ascii_lowercase())
        .collect();
    let out: Vec<bool> = names.iter().map(|n| n.contains(TAG)).collect();
    let target: Vec<bool> = names.iter().map(|n| is_in_target(n)).collect();
    let alternate: Vec<bool> = names
        .iter()
        .map(|n| !ps4 && takes_alternate_fog(n))
        .collect();
    let flag = |list: &[bool], d: &crate::mesh::DrawCall| {
        d.chunk
            .and_then(|c| list.get(c as usize))
            .copied()
            .unwrap_or(false)
    };
    let group = |alternate_fog: bool| {
        let mut part = model.clone();
        keep_draws(&mut part, |d| {
            flag(&target, d) && flag(&alternate, d) == alternate_fog
        });
        let drawn = !part.draws.is_empty()
            || !part.alpha_tested_draws.is_empty()
            || !part.transparent_draws.is_empty();
        drawn.then(|| {
            compact(&mut part);
            keep_drawn_textures(&mut part);
            single_sided(&mut part);
            part
        })
    };
    let groups = BehindGlass {
        alternate_fog: group(true),
        primary_fog: group(false),
    };
    let gone = |d: &mut crate::mesh::DrawCall| flag(&out, d);
    // The meshes' vertices stay in the buffer, so their looks do too (`Model::stray_looks`).
    for list in [
        &mut model.draws,
        &mut model.alpha_tested_draws,
        &mut model.transparent_draws,
    ] {
        let looks: Vec<_> = list.extract_if(.., gone).map(|d| d.look).collect();
        model
            .stray_looks
            .extend(looks.into_iter().filter(|look| look.index != 0));
    }
    model.shine_draws.retain(|d| !flag(&out, d));
    // The main view's draw (`0x813b7fc4`) makes the target's `0x1000` choice: a tagged mesh that
    // stays takes the alternate pair too.
    let main_view_alternate = tag_second_fog(model, |d| main_view_fog && flag(&alternate, d));
    Split {
        out: out.iter().filter(|o| **o).count(),
        in_target: target.iter().filter(|o| **o).count(),
        target: groups,
        main_view_alternate,
    }
}

/// Sets [`slots::SECOND_FOG`] on the vertices of the draws `tagged` accepts, and counts them.
///
/// The bit is also the road's Zone flag ([`slots::ZONE_TRACK`]), which only a stage grade reads,
/// so a model with a tagged draw first loses it everywhere: the road must not take the alternate
/// pair. A graded race passes no draw (`split_refraction_target`).
fn tag_second_fog(model: &mut Model, tagged: impl Fn(&crate::mesh::DrawCall) -> bool) -> usize {
    let lists = [
        &model.draws,
        &model.alpha_tested_draws,
        &model.transparent_draws,
    ];
    let spans: Vec<_> = lists
        .into_iter()
        .flatten()
        .filter(|d| tagged(d))
        .map(|d| d.range.clone())
        .collect();
    if !spans.is_empty() {
        for vertex in &mut model.vertices {
            vertex.slots &= !slots::SECOND_FOG;
        }
    }
    let mut count = 0;
    for span in spans {
        for &index in &model.indices[span.start as usize..span.end as usize] {
            let slots = &mut model.vertices[index as usize].slots;
            count += usize::from(*slots & slots::SECOND_FOG == 0);
            *slots |= slots::SECOND_FOG;
        }
    }
    count
}

/// Keeps the draws `keep` accepts, in every list.
fn keep_draws(model: &mut Model, keep: impl Fn(&crate::mesh::DrawCall) -> bool) {
    model.draws.retain(&keep);
    model.alpha_tested_draws.retain(&keep);
    model.transparent_draws.retain(&keep);
    model.shine_draws.retain(&keep);
}

/// Rewrites `model`'s vertices and indices to what its draws name, so a target group does not
/// carry the whole circuit's vertex buffer.
fn compact(model: &mut Model) {
    let mut remap: Vec<u32> = vec![u32::MAX; model.vertices.len()];
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let lists = [
        &mut model.draws,
        &mut model.alpha_tested_draws,
        &mut model.transparent_draws,
        &mut model.shine_draws,
    ];
    for draw in lists.into_iter().flatten() {
        let first = u32::try_from(indices.len()).unwrap_or(u32::MAX);
        for &index in &model.indices[draw.range.start as usize..draw.range.end as usize] {
            let slot = &mut remap[index as usize];
            if *slot == u32::MAX {
                *slot = u32::try_from(vertices.len()).unwrap_or(u32::MAX);
                vertices.push(model.vertices[index as usize]);
            }
            indices.push(*slot);
        }
        draw.range = first..u32::try_from(indices.len()).unwrap_or(u32::MAX);
        // A draw's look names the vertices it emitted; a submesh shares none with another, so
        // the kept ones are one block of the new buffer.
        let span = draw.look.vertices.start as usize..draw.look.vertices.end as usize;
        let kept = remap
            .get(span)
            .unwrap_or_default()
            .iter()
            .filter(|&&at| at != u32::MAX);
        let (low, high) = kept.fold((u32::MAX, 0), |(low, high), &at| {
            (low.min(at), high.max(at + 1))
        });
        draw.look.vertices = if low < high { low..high } else { 0..0 };
    }
    model.vertices = vertices;
    model.indices = indices;
    model.node_vertex_ranges.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tag_matches_anywhere_in_the_name_in_any_case() {
        assert!(leaves_main_view(
            "track_part_animation:jay_pumping_piston3_4_4_3__wohdmeshrefractShape"
        ));
        assert!(leaves_main_view("WOHDMeshRefract_Tower"));
        assert!(!leaves_main_view("wohdmeshreflect_Tower"));
        assert!(!leaves_main_view("tunnel_understruts5Shape"));
    }

    #[test]
    fn the_target_takes_refract_and_reflect_meshes() {
        assert!(is_in_target("WOHDMeshRefract_Tower"));
        assert!(is_in_target("lamp_wohdmeshreflectShape"));
        assert!(!is_in_target("wohdtrack_road"));
    }

    #[test]
    fn the_secondary_fog_tag_matches_anywhere_in_the_name_in_any_case() {
        assert!(takes_alternate_fog(
            "Cliff_WOHDSecondaryFog_wohdmeshrefractShape"
        ));
        assert!(!takes_alternate_fog("cliff_wohdmeshrefractShape"));
    }

    #[test]
    fn the_target_is_half_the_main_surface() {
        assert_eq!(target_size(false), (960 / 2, 544 / 2));
        assert_eq!(target_size(true), (1920 / 2, 1080 / 2));
    }
}
