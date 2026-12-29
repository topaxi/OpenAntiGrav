//! The weapon-absorb hull overlay: `absorb_surface.mip` projected over a
//! craft's own hull for the second after it absorbs a pickup.
//!
//! Recovered from Pulse's PSP executable - `HullOverlay_DrawAbsorb`
//! (`0x0890d744`) and the shared `HullOverlay_Submit` (`0x0890e304`), gated by
//! `HullOverlay_AbsorbFade` (`0x0883e950`) on a timestamp the absorb handler
//! writes. Addresses and evidence are in
//! `docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md`, "the hull
//! overlay pair"; this module implements that reading and cites it.
//!
//! # What the original draws
//!
//! The craft's own hull batches a second time, textured with
//! `Data\Tex\Weapons\absorb_surface.mip` through a **texture-matrix
//! projection of the vertices' own model-space positions** (`GU_TEXTURE_MATRIX`
//! with the projection source `GU_POSITION`, the only one the executable ever
//! sets), additively blended, tinted a flat `(a, a, a, a)`:
//!
//! - `u = 10 x`, `v = -10 z - 1.5 p`, where `x`/`z` are the vertex's GE input
//!   coordinates (the `s16 / 32768` a `.vex` stores, before its batch scale)
//!   and `p` is [`pulse`]. The `10` is `DAT_08abf4a4`; the `-1.5` an
//!   immediate. So the pattern is a top-down planar projection that slides
//!   along the craft's length as the pulse runs - not a rotation: the matrix's
//!   rotation half is built from `vsin`/`vcos` of `vcst 2/PI * pi/2`, a
//!   constant quarter turn.
//! - `a` is [`alpha`]: the pulse folded into a triangle, `0 -> 1 -> 0` over
//!   the second.
//!
//! # The glow mask
//!
//! `Gfx_BuildBatchStateList(0x282)` opens the alpha channel and sets the
//! stencil to `ALWAYS`, ref `0xff`, `REPLACE` (GE commands `0xDC`/`0xDD`,
//! read at instruction level). So every overlay fragment that survives the
//! alpha test (`GREATER 0`) and the colour test (not black) writes a **full**
//! glow into the bloom's mask, whatever the fade.
//!
//! **But almost all of it is wiped before the bloom reads it.** A GE dump of a
//! real absorb (2026-10-01, `docs/rendering/glow-mask.md`, "The hull overlay's
//! mask is wiped") shows the craft's ordinary batches and their overlay drawn
//! *before* the shadow pass, whose last draw is a full-screen quad with the
//! stencil at `REPLACE`, reference 4, on every outcome: every pixel's mask goes
//! back to the neutral 4. Only what is drawn after that survives, and that is
//! the batches with the glow bits and their overlay. A completed frame of the
//! original holds the hull at 4 through the whole window, bar the one glow
//! batch's few dozen pixels. The earlier reading of a white blob from a full
//! hull stamp (2026-09-23) came from halting the emulator mid-frame, with the
//! buffer being drawn caught between the overlay and the reset.
//! [`stamps_mask`] is that rule: the overlay writes the mask over a batch that
//! has a glow of its own and leaves it alone elsewhere.
//!
//! A blend state cannot write a constant alpha, so the `SRC_ALPHA` factor moves
//! into the texture instead: [`glow_texels`] premultiplies each texel and sets
//! its alpha to 1, or clears a texel the two tests would discard. [`tint`]
//! carries the fade, and the vertex colour's alpha says whether the fragment
//! writes the mask at all. [`BLEND`] then adds the colour and replaces the mask
//! where that alpha is 1. The sum is the original's own,
//! `tex.rgb * tex.a * a^2 + dst`.
//!
//! # What is ours
//!
//! - **The depth test**: the original draws a hull batch that is not in the
//!   second batch list with `EQUAL` and depth writes on - exactly over the
//!   surface the hull already drew. This draws every batch through the
//!   renderer's blended pipeline, which tests `LessEqual` and never writes
//!   depth. Chosen, not measured: a frame cannot tell the two apart on an
//!   unmoving coplanar redraw.
//! - **The colour test runs on the texel, not the fragment.** The GE compares
//!   the modulated colour, so in the first and last frames a dark texel times
//!   a tiny `a` rounds to black and writes no glow. Here only a black texel
//!   is dropped. Chosen, not measured.
//! - **`self_illuminatedShape` and `glowingShape` take the tint.** Their
//!   batches carry vertex colour, and with lighting off the GE uses that in
//!   place of `Gu_Color`, so the original's overlay on them does not fade.
//!   Chosen, not measured. So is overlaying both of `glowingShape`'s list-0
//!   batches, where the original was seen to submit one of the two.
//! - **No fog.** `HullOverlay_Submit` calls `Fog_Disable` unless the mesh's
//!   material has flag `& 8` (the `0x0891eac0` branch, not followed). The
//!   race never writes the overlay's scene uniform, so it keeps `Fog::off`.
//!   That matters because [`BLEND`] adds the fragment at full weight, so a
//!   fog lerp would add fog colour on every overlaid pixel.
//! - **The airbrakes project from model space.** The GE projects each
//!   batch's own input coordinates, and the airbrake meshes sit under
//!   locator transforms, so their pattern in the original is offset from
//!   this one's by those transforms. Not measured.
//!
//! # Which meshes
//!
//! Every hull mesh with a list-0 batch, except those under a `LodGroup`'s
//! later children - see [`overlaid_meshes`]. That was measured on a live
//! absorb: the race draws the overlay through `Mesh_DrawBatchSet`, which
//! submits every entry of the hull's batch set. On Assegai that was
//! `shipShape`, both airbrakes, `self_illuminatedShape` and `glowingShape`,
//! but not `canopyShape` (list 1) or `lodShape`. The per-mesh name gate
//! (`mesh+0x79`, set for `...ship...`) belongs to the other, per-entity path,
//! which the race was not seen to take. Meshes left out stay in the model,
//! coloured transparent black, which adds nothing and writes no glow.

use oag_core::math::{Mat4, Vec3, Vec4};
use oag_mesh::mesh::{Blend, BlendFactor, BlendTerm, Model};

use oag_vex::vex;

/// The absorb hull overlay's texture, a literal in the executable: string at
/// `0x08a88378`, loaded by `Texture_LoadEffectSurfaces` (`0x0890cc1c`) into
/// `DAT_08af2800`, which `HullOverlay_DrawAbsorb` binds.
pub const OVERLAY_TEXTURE: &str = r"Data\Tex\Weapons\absorb_surface.mip";

/// The LeachBeam hull overlay's texture, the other half of the same pair:
/// string at `0x08a8839c`, loaded by `Texture_LoadEffectSurfaces` into
/// `DAT_08af2804`, which `HullOverlay_SubmitLeachBeamBatched` (`0x0890e140`)
/// binds - measured reading it about ten times a frame for the whole life of
/// a beam. See `docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md`.
pub const LEACH_OVERLAY_TEXTURE: &str = r"Data\Tex\Weapons\leachbeam_surface.mip";

/// Whether a race draws the overlay at all: **on**, because the original
/// draws it in play.
///
/// Measured on PPSSPP with a real absorb on Talon's Junction, Assegai
/// (2026-09-23, second probe). Logged, non-halting watchpoints caught the
/// absorb handler's stamp store (`PC 0x088455b4`). They then caught
/// `HullOverlay_AbsorbFade` reading the player's stamp (`0x0883e954`) and
/// `HullOverlay_Submit` reading the `10` (`0x0890e670`, 11 times a frame).
/// Both ran for exactly the one-second window and stopped. The matrix handed
/// to `Gu_SetMatrix(3)` was read at `0x0890e754` and gives the projection
/// below: `u = 10x`, `v = -10z - 1.5p`. The earlier probe that switched this
/// off had two execution breakpoints armed at once, and PPSSPP v1.20.4 only
/// fires the last one added. See
/// `docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md`,
/// "2026-09-23 (later)".
pub const DRAWN: bool = true;

/// `DAT_08abf4a4`: texture repeats per GE input unit, on both axes.
pub const REPEAT: f32 = 10.0;

/// The `v` offset per unit of [`pulse`], an immediate in `HullOverlay_Submit`.
pub const SCROLL: f32 = -1.5;

/// Where the projection puts a vertex of GE input coordinates `input`, before the scroll:
/// `u = 10 x`, `v = -10 z`.
#[must_use]
pub fn texcoord(input: Vec3) -> [f32; 2] {
    [REPEAT * input.x, -REPEAT * input.z]
}

/// The same projection as a matrix, for a GE that generates coordinates from positions: of a
/// vertex `p`, the input is `to_input * p`, and the answer is `(u, v, 1, 1)`, `v` slid by
/// `scroll`.
#[must_use]
pub fn projection(to_input: Mat4, scroll: f32) -> Mat4 {
    let (x, z) = (to_input.row(0), to_input.row(2));
    let u = x * REPEAT;
    let v = z * -REPEAT + Vec4::new(0.0, 0.0, 0.0, scroll);
    Mat4::from_cols(u, v, Vec4::W, Vec4::W).transpose()
}

/// How long the overlay runs, in seconds: `HullOverlay_AbsorbWindowActive`'s
/// upper bound, `_DAT_08a7b6ac`.
pub const WINDOW: f32 = 1.0;

/// One craft's absorb window: the seconds since it absorbed a pickup, while inside [`WINDOW`]. The
/// hull overlay draws by it and the energy bar blinks by it. Display state, never hashed.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct AbsorbWindow(Option<f32>);

impl AbsorbWindow {
    /// A pickup was absorbed: the handler stamps the craft's clock.
    pub fn start(&mut self) {
        self.0 = Some(0.0);
    }

    /// One tick of the craft's clock; the window closes past [`WINDOW`].
    pub fn advance(&mut self, dt: f32) {
        self.0 = self
            .0
            .map(|seconds| seconds + dt)
            .filter(|seconds| *seconds <= WINDOW);
    }

    /// Seconds since the absorb, `None` outside the window.
    #[must_use]
    pub fn elapsed(self) -> Option<f32> {
        self.0
    }

    /// `HullOverlay_AbsorbWindowActive`.
    #[must_use]
    pub fn is_open(self) -> bool {
        self.0.is_some()
    }
}

/// `HullOverlay_AbsorbFade`: `elapsed * 2` inside the one-second window, or
/// `None` outside it or at its very start, where the draw gate
/// (`fade > 0.0`) draws nothing.
#[must_use]
pub fn pulse(elapsed: f32) -> Option<f32> {
    if !(0.0..=WINDOW).contains(&elapsed) {
        return None;
    }
    Some(elapsed * 2.0).filter(|p| *p > 0.0)
}

/// `HullOverlay_Submit`'s colour: the pulse folded at `1.0`, so the overlay
/// fades up for half a second and back down for the other half. Every channel
/// of `Gu_Color` takes this same value.
#[must_use]
pub fn alpha(pulse: f32) -> f32 {
    if pulse >= 1.0 { 2.0 - pulse } else { pulse }
}

/// The `v` offset the texture matrix adds at `pulse`.
#[must_use]
pub fn scroll(pulse: f32) -> f32 {
    SCROLL * pulse
}

/// The one batch scale every mesh batch of a hull shares, which is what turns
/// a built model's positions back into the GE's own input coordinates.
///
/// `None` when the batches disagree, or when any is a PS2 VIF batch: the PS2
/// port's overlay is unread, and a VIF batch's positions are not the `s16`
/// GE input the projection is defined on.
#[must_use]
pub fn projection_scale(blob: &[u8]) -> Option<f32> {
    let mesh = vex::classes_of(blob).ok()?.mesh?;
    let nodes = vex::nodes(blob).ok()?;
    let mut scale = None;
    for node in nodes.iter().filter(|node| node.class_id == mesh) {
        let start = node.offset + node.header_size;
        let payload = blob.get(start..start + node.data_size)?;
        for list in [0u8, 1u8] {
            for batch in vex::mesh_batches(payload, list).ok()? {
                if vex::is_vif_batch(batch.vertex_type) || batch.scale <= 0.0 {
                    return None;
                }
                match scale {
                    None => scale = Some(batch.scale),
                    Some(seen) if seen == batch.scale => {}
                    Some(_) => return None,
                }
            }
        }
    }
    scale
}

/// Whether the overlay covers the mesh node `index`, of payload `payload`: it has a batch in
/// list 0 and is not under a `LodGroup`'s later child.
#[must_use]
pub fn node_overlaid(
    nodes: &[vex::Node],
    classes: vex::classes::Classes,
    mut index: usize,
    payload: &[u8],
) -> bool {
    if vex::mesh_batches(payload, 0).map_or(true, |batches| batches.is_empty()) {
        return false;
    }
    while let Some(parent) = nodes[index].parent {
        if Some(nodes[parent].class_id) == classes.lod_group {
            return nodes.iter().position(|node| node.parent == Some(parent)) == Some(index);
        }
        index = parent;
    }
    true
}

/// The vertex ranges of `hull` the overlay covers: every mesh node with a
/// batch in list 0, outside the subtree of any `LodGroup` child but the
/// first. `None` when `hull`'s per-node ranges cannot be matched back to the
/// file's mesh nodes.
///
/// Measured on Assegai (see the module docs): the race path submits every
/// entry of the hull's batch set, and that set held the list-0 meshes of the
/// first level of detail and nothing else.
///
/// The ranges skip nodes the build left out (a `LodGroup`'s other child), so
/// they are matched to the file's mesh nodes in order by vertex count.
#[must_use]
pub fn overlaid_meshes(hull: &Model, blob: &[u8]) -> Option<Vec<std::ops::Range<u32>>> {
    let classes = vex::classes_of(blob).ok()?;
    let mesh = classes.mesh?;
    let nodes = vex::nodes(blob).ok()?;
    let mut meshes = nodes
        .iter()
        .enumerate()
        .filter(|(_, node)| node.class_id == mesh)
        .map(|(index, node)| {
            let start = node.offset + node.header_size;
            let payload = blob.get(start..start + node.data_size)?;
            let lists = [0u8, 1u8].map(|list| {
                vex::mesh_batches(payload, list)
                    .ok()
                    .unwrap_or_default()
                    .iter()
                    .map(|batch| batch.vertices.len())
                    .collect::<Vec<_>>()
            });
            let count: usize = lists.iter().flatten().sum();
            let overlaid = node_overlaid(&nodes, classes, index, payload);
            Some((overlaid, count))
        })
        .collect::<Option<Vec<_>>>()?
        .into_iter();
    let mut overlaid = Vec::new();
    for range in &hull.node_vertex_ranges {
        let len = (range.end - range.start) as usize;
        let (lit, _) = meshes.find(|(_, count)| *count == len)?;
        if lit {
            overlaid.push(range.clone());
        }
    }
    Some(overlaid)
}

/// `Gfx_BuildBatchStateList(0x282)`'s blend with the glow mask written the
/// way its stencil writes it: colour `src + dst` (the `SRC_ALPHA` factor is
/// already in the texel, see [`glow_texels`]), and alpha `REPLACE` where the
/// fragment's alpha is 1, `KEEP` where it is 0.
pub const BLEND: Blend = Blend {
    colour: BlendTerm {
        src: BlendFactor::One,
        dst: BlendFactor::One,
    },
    alpha: BlendTerm {
        src: BlendFactor::One,
        dst: BlendFactor::OneMinusSrcAlpha,
    },
};

/// Rewrites `absorb_surface.mip`'s RGBA8 texels for [`BLEND`]: a texel the
/// GE's alpha test (`GREATER 0`) or colour test (not black) would discard
/// becomes transparent black, and every other one is premultiplied by its
/// own alpha and made opaque, so the fragment's alpha is free to carry the
/// stencil's `0xff`.
pub fn glow_texels(rgba: &mut [u8]) {
    for texel in rgba.as_chunks_mut::<4>().0 {
        let alpha = u16::from(texel[3]);
        if alpha == 0 || texel[..3] == [0, 0, 0] {
            *texel = [0; 4];
            continue;
        }
        for channel in &mut texel[..3] {
            *channel = ((u16::from(*channel) * alpha + 127) / 255) as u8;
        }
        texel[3] = 255;
    }
}

/// The vertex colour the overlay draws with at `alpha` ([`alpha`]): the
/// original's `Gu_Color(a, a, a, a)` modulates both the texel and its alpha,
/// and the blend multiplies by that alpha again, so the colour weight is
/// `a^2`. The alpha stays 1 so a vertex that writes the mask ([`stamps_mask`])
/// writes it whole.
#[must_use]
pub fn tint(alpha: f32) -> [f32; 4] {
    let weight = alpha * alpha;
    [weight, weight, weight, 1.0]
}

/// Whether the overlay over a batch whose own mask value is `glow`
/// ([`oag_mesh::mesh::GpuVertex::glow`]) reaches the bloom's mask: only a batch
/// that stamps a glow of its own does.
///
/// Measured 2026-10-01 on a real absorb (`docs/rendering/glow-mask.md`, "The
/// hull overlay's mask is wiped"): the original draws a craft's ordinary
/// batches, and the overlay over them, **before** its shadow pass, whose
/// full-screen stencil quad (`REPLACE`, reference 4, every pixel) rewrites the
/// mask to the neutral value. The batches with the glow bits are drawn after
/// it, with their own overlay, so only theirs survives. The rule is read off
/// one hull, Assegai, whose single such batch (`colours_flashing_GLOW`, 75
/// vertices) is the only overlay draw the dump holds after the shadow pass.
#[must_use]
pub fn stamps_mask(glow: f32) -> bool {
    glow > (f32::from(oag_mesh::mesh::glow::BASE) + 0.5) / 255.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pulse_runs_twice_as_fast_as_the_clock_and_only_inside_the_window() {
        assert_eq!(pulse(0.0), None, "the absorb frame itself draws nothing");
        assert_eq!(pulse(0.25), Some(0.5));
        assert_eq!(pulse(1.0), Some(2.0));
        assert_eq!(pulse(1.01), None);
        assert_eq!(pulse(-0.1), None);
    }

    #[test]
    fn the_tint_is_a_triangle_peaking_half_a_second_in() {
        assert_eq!(alpha(0.5), 0.5);
        assert_eq!(alpha(1.0), 1.0);
        assert_eq!(alpha(1.5), 0.5);
        assert_eq!(alpha(2.0), 0.0);
    }

    #[test]
    fn a_texel_the_ge_would_discard_writes_nothing_and_the_rest_are_premultiplied() {
        let mut texels = [
            0, 0, 0, 255, 200, 100, 50, 0, 200, 100, 50, 128, 10, 20, 30, 255,
        ];
        glow_texels(&mut texels);
        assert_eq!(texels[0..4], [0; 4], "black fails the colour test");
        assert_eq!(texels[4..8], [0; 4], "alpha 0 fails the alpha test");
        assert_eq!(texels[8..12], [100, 50, 25, 255]);
        assert_eq!(texels[12..16], [10, 20, 30, 255]);
    }

    #[test]
    fn the_tint_weighs_the_colour_by_the_square_and_keeps_the_mask_whole() {
        assert_eq!(tint(0.5), [0.25, 0.25, 0.25, 1.0]);
        assert_eq!(tint(1.0), [1.0; 4]);
    }

    #[test]
    fn only_a_batch_with_a_glow_of_its_own_keeps_the_overlays_mask() {
        let base = f32::from(oag_mesh::mesh::glow::BASE) / 255.0;
        assert!(!stamps_mask(base), "an ordinary batch's mask is wiped");
        assert!(!stamps_mask(0.0), "a transparent batch without the bits");
        assert!(
            stamps_mask(f32::from(0xf7u8) / 255.0),
            "colours_flashing_GLOW"
        );
        assert!(stamps_mask(1.0), "a glow batch with no texture byte");
    }

    /// A GE transforming positions by [`projection`] lands where the desktop's model, built
    /// from [`texcoord`] and slid by [`scroll`], does.
    #[test]
    fn the_projection_matrix_agrees_with_the_coordinates() {
        let local =
            Mat4::from_translation(Vec3::new(0.5, -1.0, 2.0)) * Mat4::from_scale(Vec3::splat(3.0));
        let scale = 2.0;
        let to_input = Mat4::from_scale(Vec3::splat(1.0 / scale)) * local;
        let ge = Vec3::new(0.25, 0.5, -0.125);
        let input = local.transform_point3(ge) / scale;
        let [u, v] = texcoord(input);
        let out = projection(to_input, -0.75) * ge.extend(1.0);
        assert!((out.x - u).abs() < 1e-5 && (out.y - (v - 0.75)).abs() < 1e-5);
        assert_eq!((out.z, out.w), (1.0, 1.0), "no perspective divide");
    }

    #[test]
    fn the_scroll_slides_three_repeats_over_the_window() {
        assert_eq!(scroll(2.0), -3.0);
    }
}
