//! A circuit's clouds: every `cloudGroup`'s field of sprites, built the way
//! the original builds it, and drawn.
//!
//! Recovered at instruction level from `CloudGroup_Init` (`0x08933048`), its
//! build `FUN_08933c1c`, `CloudGroup_Draw` (`0x0893280c`) and their siblings.
//! The evidence, the addresses and a confidence score per claim are in
//! `docs/ghidra/functions/psp-pulse-usa/clouds.md`; this module implements what
//! that page describes and cites it rather than restating it.
//! `oag_vex::cloud::cloud_groups` is the loader the groups come from.
//!
//! # The field
//!
//! A `cloudCube` is not a sprite. It is a box: its world matrix's row lengths
//! are its size, its volume times `0.1` is how many sprite records it authors,
//! and each record lands at a random point of the box, `+/- 5` units along
//! each of the cube's own axes before its scale, with half-size
//! `(SpriteRadius +/- SpriteRadius * SpriteRadiusVar) * 10 * scale`. Each
//! `cloudGroup` builds a field from every cube in its subtree (a nested
//! group's cubes too), culls it with `Overlap`, colours each survivor from a
//! ramp over the field's height and draws it from one cell of the cloud
//! atlas. [`field`] is that build, step for step. On `05_Track` it gives three
//! fields: 46 records culled to 14, twice over one cube, and 277 culled to 74
//! over four cubes, half-sizes 32 to 48.
//!
//! # The seed: chosen, not measured
//!
//! The build draws everything from the particle generator, reseeded from the
//! group's `Seed` ([`crate::ranrot`]). Every shipped group leaves `Seed`
//! unset, and the original then rolls one from the clock-seeded libc `rand()`
//! at load, so each boot of the original draws a different field. With the
//! seed it kept, the port lands on the original's field exactly: checked
//! against all 369 records of one boot's three groups in a RAM dump
//! (`clouds.md`). Where a group's `Seed` is unset this module uses
//! [`CHOSEN_SEEDS`], **chosen, not measured**: they are that boot's three
//! draws, kept so a capture of ours is one field the original really drew.
//! An authored non-zero `Seed` is used as authored.
//!
//! # The roll term
//!
//! `CloudGroup_Draw` builds each quad in **view space**: it transforms the
//! sprite's centre by the view matrix, adds corner offsets rotated by
//! `g_camera_roll - phase`, and draws with identity view and model matrices.
//! `g_camera_roll` is the angle a world-level line makes on screen, so the
//! quad's spin is measured from the world's horizon, not the screen's: as the
//! camera banks, the clouds keep their orientation in the world.
//! [`Layer::extend_vertices`] reads the roll with [`crate::mist::camera_roll`],
//! the same law the mist uses.
//!
//! # Which groups draw
//!
//! The original skips a group's draw, and so its phase advance, when its
//! parent section is outside the view section's PVS row (live: the phases froze
//! at the start line); [`Layer`] takes that row as a mask. See `clouds.md`,
//! "What gates a group".
//!
//! # Two halves, deliberately
//!
//! [`Sprite`] and [`Layer`] are the state and the maths, with no `wgpu` in
//! them, so the recovered constants are testable on a machine with no
//! graphics driver - the same split `exhaust` and `psys` already use.
//! `oag_fx_render::cloud::Pipeline` is the GPU side, in `psys::Pipeline`'s shape (one texture, one
//! blend class) rather than `exhaust::Pipeline`'s (no ribbon, no HD variant).

pub mod field;

use oag_core::math::Vec3;
use oag_mesh::mesh::{Blend, BlendFactor, BlendTerm};
use oag_title::clouds::CloudLook;

use crate::psys::field::Frame;
use oag_mesh::mesh::GpuVertex;

/// Bound of the per-sprite rotation rate, `Psys_RandFloatRange(-0.002, 0.002)`
/// read directly off `CloudGroup_BuildDisplayList` (`0xbb03126f`/`0x3b03126f`).
///
/// Added to the sprite's phase **once per draw call, with no `dt` scaling** -
/// `CloudGroup_Draw` does exactly `phase += rate`, and [`Sprite::advance`] runs once per
/// simulation tick, with [`CloudLook::draws_per_tick`] scaling the rate at load.
pub const ROTATION_RATE_MAX: f32 = 0.002;

/// The seeds a group with no authored `Seed` builds from, by group order on
/// the track, wrapping. **Chosen, not measured** - see the module doc: one
/// boot's runtime draws (2079, 6378, 9169), read out of the original's RAM.
pub const CHOSEN_SEEDS: [u32; 3] = [2079, 6378, 9169];

/// One baked cloud billboard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sprite {
    /// World position.
    pub position: Vec3,
    /// Half-extent of the billboard quad, in world units.
    pub half_size: f32,
    /// The baked colour, each channel a byte over 255, as the GE reads the
    /// packed vertex colour.
    pub colour: [f32; 4],
    /// The atlas cell it draws, see [`field::cell_uv`].
    pub cell: u8,
    phase: f32,
    rate: f32,
}

impl Sprite {
    /// The sprite [`field::build`] baked.
    #[must_use]
    pub fn from_baked(baked: &field::Baked) -> Self {
        let byte = |shift: u32| f32::from(((baked.colour >> shift) & 0xff) as u8) / 255.0;
        Self {
            position: Vec3::from(baked.position),
            half_size: baked.half_size,
            colour: [byte(0), byte(8), byte(16), byte(24)],
            cell: baked.cell,
            phase: baked.phase,
            rate: baked.rate,
        }
    }

    /// Advances one simulation tick. See [`ROTATION_RATE_MAX`] for why this
    /// takes no `dt`.
    pub fn advance(&mut self) {
        self.phase += self.rate;
    }

    /// This sprite's six vertices - two triangles - camera-facing and
    /// rotated by `roll - phase` from the camera's right towards its up.
    ///
    /// `right`/`up` are the camera's own basis vectors, the same convention
    /// `exhaust::Exhaust::vertices` uses: a view-space billboard whose
    /// extents are world-sized. `roll` is `g_camera_roll`, see the module
    /// doc's "roll term".
    #[must_use]
    pub fn vertices(&self, right: Vec3, up: Vec3, roll: f32, rows: u8) -> [GpuVertex; 6] {
        let (sin, cos) = (roll - self.phase).sin_cos();
        let r = right * cos + up * sin;
        let u = up * cos - right * sin;
        quad(
            self.position,
            r * self.half_size,
            u * self.half_size,
            self.colour,
            field::cell_uv(self.cell, rows),
        )
    }
}

/// Six vertices for one camera-facing quad, coloured flat, textured with one
/// atlas cell.
///
/// The live vertex buffer pairs the cell's bottom-left texel `(u0, v1)` with
/// the `(-h, -h)` corner, its top-left `(u0, v0)` with `(-h, h)`, and so on
/// round (`clouds.md`).
fn quad(
    centre: Vec3,
    right: Vec3,
    up: Vec3,
    colour: [f32; 4],
    (u0, v0, u1, v1): (f32, f32, f32, f32),
) -> [GpuVertex; 6] {
    let corner = |sx: f32, sy: f32, u: f32, v: f32| GpuVertex {
        position: (centre + right * sx + up * sy).to_array(),
        normal: [0.0, 0.0, 1.0],
        colour,
        texcoord: [u, v],
        // Emissive-shaped like the flare: lighting is measured off
        // (`Gu_Disable(GU_LIGHTING)` in `CloudGroup_ApplyDrawState`), so this
        // keeps the mesh light rig off the sprite too.
        lit: 0.0,
        ..bytemuck::Zeroable::zeroed()
    };
    let bl = corner(-1.0, -1.0, u0, v1);
    let br = corner(1.0, -1.0, u1, v1);
    let tl = corner(-1.0, 1.0, u0, v0);
    let tr = corner(1.0, 1.0, u1, v0);
    [bl, br, tl, br, tr, tl]
}

/// One `cloudGroup`'s run of sprites in [`Layer`], and the track section that
/// gates it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Span {
    /// The `section` id the group's parent node carries, `None` for a group
    /// above every section, which the walk always reaches.
    section: Option<u8>,
    start: usize,
    end: usize,
}

impl Span {
    /// Whether the original's node walk reaches this group under `visible`,
    /// the PVS row of the section the view is placed by (bit `n` set = section
    /// `n` may be drawn).
    ///
    /// The walk (`0x08944160`) submits a group only when its parent's submit
    /// returned nonzero, and a `Section` node's submit (`0x0892b638`) returns
    /// zero when `(1 << section) & row == 0`. A group that is not submitted is
    /// neither queued nor drawn, and `phase += rate` runs inside the draw, so
    /// one test gates both. See `clouds.md`, "What gates a group".
    fn reached(&self, visible: u64) -> bool {
        self.section
            .is_none_or(|id| id >= 64 || visible & (1u64 << id) != 0)
    }
}

/// Every cloud sprite on one track, built once at load and advanced per tick.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Layer {
    sprites: Vec<Sprite>,
    groups: Vec<Span>,
    look: CloudLook,
}

impl Layer {
    /// Builds every `cloudGroup`'s field on a track, in the order the original
    /// constructs and draws them.
    ///
    /// Group `k` with no authored `Seed` builds from `seeds[k % seeds.len()]`;
    /// pass [`CHOSEN_SEEDS`] unless matching a particular boot of the
    /// original.
    #[must_use]
    pub fn from_groups(
        data: &[u8],
        nodes: &[oag_vex::vex::Node],
        seeds: &[u32],
        look: &CloudLook,
    ) -> Self {
        let governing = oag_vex::pvs::governing_sections(data, nodes).unwrap_or_default();
        let mut sprites = Vec::new();
        let mut groups = Vec::new();
        for (k, group) in oag_vex::cloud::cloud_groups(data, nodes).iter().enumerate() {
            let seed = authored_seed(group.attributes.seed)
                .or_else(|| seeds.get(k % seeds.len().max(1)).copied())
                .unwrap_or(CHOSEN_SEEDS[k % CHOSEN_SEEDS.len()]);
            let start = sprites.len();
            sprites.extend(
                field::build(group, seed, &look.cells)
                    .iter()
                    .map(Sprite::from_baked)
                    .map(|sprite| Sprite {
                        rate: sprite.rate * look.draws_per_tick,
                        ..sprite
                    }),
            );
            groups.push(Span {
                section: governing.get(group.node).copied().flatten(),
                start,
                end: sprites.len(),
            });
        }
        Self {
            sprites,
            groups,
            look: *look,
        }
    }

    /// Whether this layer has anything to draw - a track that authors no
    /// cloud node at all, which is every Pulse circuit but `05_Track`.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.sprites.is_empty()
    }

    /// How many sprites this layer holds, for the load report.
    #[must_use]
    pub fn len(&self) -> usize {
        self.sprites.len()
    }

    /// The title's draw these sprites were built for.
    #[must_use]
    pub fn look(&self) -> &CloudLook {
        &self.look
    }

    /// The sprites, in draw order.
    #[must_use]
    pub fn sprites(&self) -> &[Sprite] {
        &self.sprites
    }

    /// Advances the rotation of every sprite whose group the node walk reaches
    /// under `visible` by one tick, and leaves the others where they were: the
    /// original advances inside the draw, which a skipped group never runs.
    /// Pass [`oag_vex::pvs::ALL_VISIBLE`] where the view's section is unknown.
    pub fn advance(&mut self, visible: u64) {
        for span in &self.groups {
            if span.reached(visible) {
                for sprite in &mut self.sprites[span.start..span.end] {
                    sprite.advance();
                }
            }
        }
    }

    /// Appends this frame's vertices to `out`, facing `camera` and
    /// counter-rotated by its roll per [`Sprite::vertices`], for the groups the
    /// node walk reaches under `visible` (see [`Self::advance`]). The original
    /// reads the roll every frame, not every tick.
    ///
    /// `alpha` is how far the drawn instant lies between the previous tick and
    /// this one: `1.0` is this tick, `0.0` the previous one.
    pub fn extend_vertices(
        &self,
        out: &mut Vec<GpuVertex>,
        camera: &Frame,
        visible: u64,
        alpha: f32,
    ) {
        let roll = crate::mist::camera_roll(camera);
        let behind = 1.0 - alpha.clamp(0.0, 1.0);
        out.reserve(self.sprites.len() * 6);
        for span in self.groups.iter().filter(|span| span.reached(visible)) {
            for sprite in &self.sprites[span.start..span.end] {
                let Some(sprite) = self.faded(sprite, camera) else {
                    continue;
                };
                out.extend_from_slice(&sprite.vertices(
                    camera.right,
                    camera.up,
                    roll + sprite.rate * behind,
                    self.look.atlas_rows,
                ));
            }
        }
    }

    /// `sprite` with its alpha scaled by the depth fade for this eye, `None`
    /// where nothing of it would show. The scaled alpha is truncated to a byte,
    /// as the original writes it into the vertex.
    fn faded(&self, sprite: &Sprite, camera: &Frame) -> Option<Sprite> {
        let Some(fade) = self.look.depth_fade else {
            return Some(*sprite);
        };
        let depth = (camera.position - sprite.position).dot(camera.back);
        let scale = ((depth - fade.near) / fade.span).clamp(0.0, 1.0);
        let alpha = (sprite.colour[3] * 255.0 * scale).floor() / 255.0;
        (alpha > 0.0).then(|| {
            let mut faded = *sprite;
            faded.colour[3] = alpha;
            faded
        })
    }
}

/// `CloudGroup_Init` reads `Seed` as a float truncated to an integer, and
/// takes `0` as unset.
fn authored_seed(seed: f32) -> Option<u32> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let s = seed as i32 as u32;
    (s != 0).then_some(s)
}

/// How many sprites `oag_fx_render::cloud::Pipeline`'s buffer holds.
///
/// `05_Track` draws 102 (14 + 14 + 74 per `clouds.md`); the original's own
/// list holds at most 32 groups, so this is headroom rather than a fit.
pub const MAX_SPRITES: usize = 1024;

/// The maximum vertices `oag_fx_render::cloud::Pipeline`'s buffer holds, six per [`MAX_SPRITES`].
pub const MAX_VERTICES: usize = MAX_SPRITES * 6;

/// The blend `CloudGroup_ApplyDrawState` sets, as our [`Blend`] spells it.
///
/// `Gu_BlendFunc(GU_ADD, GU_SRC_ALPHA, GU_ONE_MINUS_SRC_ALPHA, 0, 0)` - a
/// standard alpha lerp, **not** `exhaust::BLEND`'s additive one. See
/// `docs/ghidra/functions/psp-pulse-usa/clouds.md`.
pub const BLEND: Blend = Blend::same(BlendFactor::SrcAlpha, BlendFactor::OneMinusSrcAlpha);

/// [`BLEND`] for colour, and the destination alpha scaled by one minus the
/// source's: HD's `PartRender` blend 3, `(ZERO, ONE_MINUS_SRC_ALPHA)`.
pub const GLOW_ERASING_BLEND: Blend = Blend {
    colour: BLEND.colour,
    alpha: BlendTerm {
        src: BlendFactor::Zero,
        dst: BlendFactor::OneMinusSrcAlpha,
    },
};

#[cfg(test)]
mod tests;
