//! Where the start gantry stands: the mount the circuit's own geometry authors.
//!
//! `docs/rendering/start-gantry.md` recovers what
//! `Data\Environments\321_Go\321Go_StartFinish.vex` *does* - four glyphs walked
//! across a palette staircase by one authored `TEXOFFSET` track. It does not
//! place it, and for seven passes nothing did: `TrackStartup.xml`'s slot 8
//! names the model and carries no transform, and neither does the billboard
//! system that loads it, on Pulse or on HD.
//!
//! The placement is in the **track**. Every circuit models a small mounting
//! surface into `track.vex` and textures it `billboard8.tga` - an 8x8 stub
//! where every sibling texture is 64x64 - alongside `321backplate.tga`, the
//! countdown board's backing panel. Both textures sit on one `Mesh` node
//! (node 74 on `16_Track`, node 19 on `05_Track`), and on both circuits that
//! node stands ~165 units from the file's own `Start Position` and 10-15 units
//! above the road. See `docs/rendering/start-gantry.md`'s placement section.
//!
//! # What this module adds to that
//!
//! A centroid is a position, not a basis. This reads the mount's **plane**
//! out of the node's own vertices - principal axes of their covariance, so the
//! smallest-variance axis is the surface normal and the other two span the
//! panel - and its **extent** along each in-plane axis, which is what gives a
//! scale rather than a guess at one.
//!
//! Two things this deliberately does not decide:
//!
//! - **The normal's sign.** A principal axis is a line, not a direction; the
//!   eigenvector could as easily come back pointing into the scenery. The
//!   caller resolves it against something that knows which way the race runs -
//!   the track tangent at the start line - and [`Mount::matrix`] takes that
//!   direction rather than inventing one. See [`Mount::normal`].
//! - **Which of the two co-located surfaces to measure.** They are one unit
//!   apart, so for the *centre* the choice is noise; for the *basis* it is
//!   only noise if the two planes agree, which
//!   `gantry_mount_ground_truth` measures rather than assumes.
//!
//! Nothing here hardcodes a coordinate. The mount is re-derived per circuit
//! from that circuit's own geometry, so a circuit that authors no such node
//! yields `None` and its caller draws nothing.

use oag_core::math::{Mat3, Mat4, Quat, Vec3};
use oag_vex::vex;

use crate::mesh::Model;

pub mod panel;

/// The countdown board's backing panel, as a texture stem: `321backplate.tga`
/// on Pulse, and no other spelling anywhere has been found.
///
/// Present on every Pulse circuit checked, and **not** one of
/// `321Go_StartFinish.vex`'s own six textures - so it is track geometry
/// authored for the gantry rather than part of the gantry. **Pulse-only**:
/// HD's own `billboarddiffuse.rcsmaterial` binds only `billboard7` and
/// `billboard8` - no second, backing surface has been found on that
/// title, so [`mount`] finds no surface by this stem there.
pub const BACKPLATE_STEM: &str = "321backplate";

/// Slot 8's placeholder stub, as a texture stem: `billboard8.tga` on Pulse,
/// `.gtf` on HD (`billboarddiffuse.rcsmaterial` on all 17 environments,
/// `docs/ghidra/functions/ps3-hdfury-eu/billboards.md`, confidence 90 for the
/// disc-wide binding), `textures/billboard8.gxt` on 2048 (112 bytes, all ten
/// native circuits) and `.../texturesps4/billboard8.gnf` on Omega
/// (`docs/rendering/start-gantry.md`, "2048 and Omega").
///
/// 8x8 where every sibling is 64x64. The fallback surface for a circuit that
/// authors the stub without the backplate, and **the only mount surface HD
/// authors for this slot** - a circuit whose only candidate is this one is not
/// a weaker measurement for it.
pub const SLOT8_STEM: &str = "billboard8";

/// The whole billboard-slot placeholder family: `billboard1` through
/// `billboard8`, matched by stem so every platform's container extension
/// (`.tga`, `.gtf`, `.gxt`, `.gnf`) answers to one comparison.
///
/// **A slot, not artwork.** HD's `Billboard_LoadModelAndBind` (`0x003a4da0`,
/// confidence 84, `docs/ghidra/functions/ps3-hdfury-eu/billboards.md`) reaches
/// the world in exactly one way: it builds the string `"billboard" + num` and
/// rebinds *that* material's texture. `16_Track`'s own art mesh embeds five of
/// these eight (`billboard1/2/6/7/8.tga`), each an 8x8 icon of its own digit -
/// the same "here is what a slot looks like before something is bound into
/// it" shape [`SLOT8_STEM`] alone used to describe. No rebind mechanism has
/// been found for Pulse - `docs/rendering/start-gantry.md`'s "Pulse's own
/// binding path" is still open, and `BOOT.BIN` ships no lowercase `billboard`
/// base string for a `billboard%d`-shaped build, so the mechanism plainly
/// differs from HD's even though the placeholder convention is identical -
/// but "unfound" is not "absent": a draw bound to one of these names is never
/// the original's own art on any title, so drawing it raw is drawing what a
/// slot looks like with nothing bound in, not what a player sees. HD's own
/// eight are counted on the disc too - `billboard7.gtf` and `billboard8.gtf`
/// on all 17 environments, the rest on a subset - in the same source cited
/// above.
#[must_use]
pub fn is_slot_placeholder(label: &str) -> bool {
    slot_number(label).is_some()
}

/// Drops every draw in `model` bound to a [`is_slot_placeholder`] texture, and
/// says how many.
///
/// # Why this is "draw nothing", not an invented replacement
///
/// (A Zone race on HD is the exception: slots 1 to 7 keep their draws and show the stage's
/// own target, `oag_raceplay::zone_equaliser`.)
///
/// The maintainer's own report on the gantry landing: `3 2 1 GO` now plays,
/// but the low-resolution `billboard8.tga` stub still shows through or beside
/// it, and the fix should either paint it black or give whatever is drawn
/// over it a black background. **Both of those invent content the disc does
/// not author.** What the disc authors is a slot - a placeholder texture no
/// version of the original ever shows raw, per [`is_slot_placeholder`]'s
/// own doc comment - so painting it black or backing an overlay with black is
/// exactly the "plausible-looking stand-in" `CLAUDE.md` warns against, not a
/// fix. Suppressing the draw is not that: an unbound slot is honestly absent,
/// the same as any other unrecovered trigger this project leaves unwired
/// rather than fired on a guess.
///
/// **Not gated on whether a slot's own replacement was found.** Slot 8 gets
/// one - `oag_raceplay::gantry` stands `321Go_StartFinish.vex` on the mount
/// this module measures - and on Pulse a slot with a model is drawn into the
/// placeholder's own quad (`oag_raceplay::adverts`, which calls
/// [`strip_unserved_slot_placeholders`] instead). This one drops every slot's
/// placeholder draws, for the titles that draw no advert. HD's own mechanism
/// has no "leave the stub showing" case either: a
/// slot with nothing to bind "simply binds nothing", per
/// `docs/rendering/start-gantry.md`'s reading of `amphiseum`'s own five-of-eight
/// placeholder count - the count mismatch refutes "every slot binds", not
/// "the raw stub is never shown".
pub fn strip_slot_placeholders(model: &mut Model) -> usize {
    strip_texture(model, is_slot_placeholder)
}

/// Negates the V coordinate of every vertex a draw bound to one of `served`'s
/// placeholders uses, once per vertex, and says how many vertices moved.
///
/// **Pulse's original samples an advert's target with `TEXSCALE` V = -1.** The
/// target holds the picture top row first (its viewport's y scale is negative,
/// like the main pass) and a track's UVs run V up, so the engine flips V on
/// exactly the draws that sample a target: a live PPSSPP dump of Talon's
/// Junction shows `TEXSCALE (1, -1)` and `TEXOFFSET (0, 0)` on the prims that
/// read the 128 x 128 buffer and a positive scale on every other textured prim.
/// `oag_title::adverts::Adverts::flip_v` says which titles do it.
pub fn flip_served_placeholder_v(model: &mut Model, served: &[u32]) -> usize {
    let slots: Vec<usize> = model
        .textures
        .iter()
        .enumerate()
        .filter(|(_, t)| {
            t.as_ref()
                .and_then(|t| slot_number(&t.label))
                .is_some_and(|n| served.contains(&n))
        })
        .map(|(slot, _)| slot)
        .collect();
    if slots.is_empty() {
        return 0;
    }
    let mut seen = vec![false; model.vertices.len()];
    let mut moved = 0;
    for draws in [
        &model.draws,
        &model.alpha_tested_draws,
        &model.transparent_draws,
    ] {
        for draw in draws
            .iter()
            .filter(|d| d.texture.is_some_and(|t| slots.contains(&t)))
        {
            for i in draw.range.clone() {
                let vertex = model.indices[i as usize] as usize;
                if !seen[vertex] {
                    seen[vertex] = true;
                    model.vertices[vertex].texcoord[1] = -model.vertices[vertex].texcoord[1];
                    moved += 1;
                }
            }
        }
    }
    moved
}

/// Switches the Zone grade off for the vertices of every placeholder draw whose
/// slot is in `served`, so a race on that grade (Zone, Zone Battle, Detonator)
/// shows the card on the quad instead of the stage's own surface: how many vertices were switched off, and how many
/// were left alone.
///
/// Rides a glow-table entry of [`ZoneRole::Exempt`](crate::mesh::material::ZoneRole::Exempt), named
/// by the vertex's material index (`slots::MATERIAL_SHIFT`). **A vertex that
/// already names an entry is left alone** and counted, and so is every vertex
/// once the table is full: the caller reports them, since a quad still graded
/// reads as a card that did not draw.
///
/// Which quads need it: see `oag_mesh_render::mesh_render::encode::ZONE_EXEMPT_RATE`.
pub fn exempt_served_placeholders_from_zone(model: &mut Model, served: &[u32]) -> (usize, usize) {
    use crate::mesh::material::{Material, Surface, ZoneRole};
    use crate::mesh::{rcs::EMISSIVE_LIMIT, slots};
    let slots_of_served: Vec<usize> = model
        .textures
        .iter()
        .enumerate()
        .filter(|(_, t)| {
            t.as_ref()
                .and_then(|t| slot_number(&t.label))
                .is_some_and(|n| served.contains(&n))
        })
        .map(|(slot, _)| slot)
        .collect();
    if slots_of_served.is_empty() {
        return (0, 0);
    }
    let entry = Material {
        zone: ZoneRole::Exempt,
        ..Material::of(Surface::Lit)
    };
    let index = match model.materials.iter().position(|seen| *seen == entry) {
        Some(index) => Some(index),
        None if model.materials.len() + 1 < EMISSIVE_LIMIT => {
            model.materials.push(entry);
            Some(model.materials.len() - 1)
        }
        None => None,
    };
    let mut seen = vec![false; model.vertices.len()];
    let (mut exempted, mut skipped) = (0, 0);
    for draws in [
        &model.draws,
        &model.alpha_tested_draws,
        &model.transparent_draws,
    ] {
        for draw in draws
            .iter()
            .filter(|d| d.texture.is_some_and(|t| slots_of_served.contains(&t)))
        {
            for i in draw.range.clone() {
                let vertex = model.indices[i as usize] as usize;
                if std::mem::replace(&mut seen[vertex], true) {
                    continue;
                }
                let word = &mut model.vertices[vertex].slots;
                match index {
                    Some(index) if slots::material_index(*word) == 0 => {
                        *word |= u32::try_from(index + 1).unwrap_or(0) << slots::MATERIAL_SHIFT;
                        exempted += 1;
                    }
                    _ => skipped += 1,
                }
            }
        }
    }
    (exempted, skipped)
}

/// The slot number a billboard placeholder texture names: `billboard7.tga` is
/// 7, on any platform's spelling. `None` for any other label, `billboard9` and
/// `billboard10` included.
///
/// `videobillboard8` is 8 too: the 2048 executable's walk matches `billboard8`
/// inside the name and binds the gantry's surface to it, which is Park's board
/// (`docs/rendering/start-gantry.md`, "2048's Park board is its screen quad").
#[must_use]
pub fn slot_number(label: &str) -> Option<u32> {
    let stem = oag_assets::texture_name::stem(label);
    if screen_number(stem) == Some(8) {
        return Some(8);
    }
    let digits = stem
        .get(..9)
        .filter(|head| head.eq_ignore_ascii_case("billboard"))?;
    let rest = &stem[digits.len()..];
    let [digit] = rest.as_bytes() else {
        return None;
    };
    (b'1'..=b'8')
        .contains(digit)
        .then(|| u32::from(digit - b'0'))
}

/// Every texture slot of `model` that is a billboard placeholder, with the
/// billboard slot number its label names, in texture-slot order.
#[must_use]
pub fn placeholder_texture_slots(model: &Model) -> Vec<(usize, u32)> {
    model
        .textures
        .iter()
        .enumerate()
        .filter_map(|(slot, t)| {
            let number = slot_number(&t.as_ref()?.label)?;
            Some((slot, number))
        })
        .collect()
}

/// The `N` of a `videobillboardN` stub's label, on any platform's spelling.
fn screen_number(label: &str) -> Option<u32> {
    let stem = oag_assets::texture_name::stem(label);
    stem.get(..14)
        .filter(|head| head.eq_ignore_ascii_case("videobillboard"))?;
    stem[14..].parse().ok()
}

/// The `N` of a screen stub a movie plays on: [`screen_number`] but for the gantry's 8.
fn movie_screen_number(label: &str) -> Option<u32> {
    screen_number(label).filter(|&number| number != 8)
}

/// The `N` of a `billboardN` stub that a title with a screen movie plays as cell `N`
/// (`docs/formats/2048-status.md`, "Video screens"): every `N` but the gantry's 8.
fn billboard_screen_number(label: &str) -> Option<u32> {
    let stem = oag_assets::texture_name::stem(label);
    let digits = stem
        .get(..9)
        .filter(|head| head.eq_ignore_ascii_case("billboard"))
        .map(|_| &stem[9..])?;
    let number: u32 = digits.parse().ok()?;
    (number != 8).then_some(number)
}

/// Every texture slot of `model` that is a `billboardN` stub [`billboard_screen_number`] names,
/// with `N`, in texture-slot order.
#[must_use]
pub fn billboard_screen_slots(model: &Model) -> Vec<(usize, u32)> {
    slots_named(model, billboard_screen_number)
}

fn slots_named(model: &Model, number: fn(&str) -> Option<u32>) -> Vec<(usize, u32)> {
    model
        .textures
        .iter()
        .enumerate()
        .filter_map(|(slot, t)| Some((slot, number(&t.as_ref()?.label)?)))
        .collect()
}

/// Every texture slot of `model` that is a video screen's stub, with the screen number its
/// label names, in texture-slot order.
#[must_use]
pub fn video_screen_slots(model: &Model) -> Vec<(usize, u32)> {
    slots_named(model, movie_screen_number)
}

/// The draws of `model` bound to any of `screen`'s texture slots: a screen the original plays a
/// video on (`docs/formats/2048-status.md`, "Video screens").
#[must_use]
pub fn screen_draws(model: &Model, screen: &[(usize, u32)]) -> usize {
    model
        .draws
        .iter()
        .chain(&model.alpha_tested_draws)
        .chain(&model.transparent_draws)
        .filter(|d| {
            d.texture
                .is_some_and(|t| screen.iter().any(|&(slot, _)| slot == t))
        })
        .count()
}

/// Drops every video screen's draw, and says how many.
pub fn strip_video_screens(model: &mut Model) -> usize {
    strip_texture(model, |label| screen_number(label).is_some())
}

/// Drops every draw bound to slot `number`'s placeholder, and says how many:
/// what stands where it was, the start gantry for slot 8.
pub fn strip_slot_placeholder(model: &mut Model, number: u32) -> usize {
    strip_texture(model, |label| slot_number(label) == Some(number))
}

/// [`strip_slot_placeholders`] for every slot number not in `served`: a slot
/// whose advert the caller draws into the placeholder keeps its draws, and the
/// rest are dropped as before. Says how many were dropped.
pub fn strip_unserved_slot_placeholders(model: &mut Model, served: &[u32]) -> usize {
    strip_texture(model, |label| {
        is_slot_placeholder(label) && !slot_number(label).is_some_and(|n| served.contains(&n))
    })
}

/// Slot 7's own placeholder art, `fx350_nomip` - HD's
/// `Data\Billboards\HD_Adverts\fx350.vex`, per
/// `docs/ghidra/functions/ps3-hdfury-eu/billboards.md`'s "checkered-flag
/// banner reading 'FX-350 Official A-G Racing League'" - **embedded inside
/// slot 8's own shared `321Go_StartFinish.vex`**, not loaded through slot 7's
/// separate substitution site.
///
/// **Why this is here at all, and what it explains.** Seven of HD's own
/// nineteen mesh nodes (`polySurface151` through `polySurface157`) bind this
/// texture rather than slot 8's own `321_go_64.gtf` staircase. Three of them
/// (`polySurface155/156/157`) sit at local `z` ~33 - off the digit board's own
/// display plane (`z` = 0, [`node_plane`]'s own finding on this node) by a
/// full panel-width, not beside it in `x` the way `Final_Lap`/chequered are,
/// so [`clip_to_panel`]'s width-only test does not catch them. Once
/// [`Mount::matrix`] faces the model at the grid, that trio lands roughly 33
/// units towards the camera, over the open road - three concentric
/// ring/ellipse shapes that render as a stray logo, matching a player's own
/// report of "a Wipeout symbol drawn in the middle of the track" pixel for
/// pixel: `data/reference/hd-capture/talons-ships/00.png` shows no such thing
/// anywhere in frame, at the gate or over the road.
///
/// Matched as `fx350_nomip` in any container's spelling: HD's `.gtf`, 2048's `.gxt`,
/// Omega's `.gnf`.
pub(crate) fn is_fx350_texture(label: &str) -> bool {
    oag_assets::texture_name::has_stem(label, "fx350_nomip")
}

/// Drops every draw in `model` bound to [`is_fx350_texture`], and says how many.
///
/// **By texture, not by node name or position.** The disc itself is the
/// discriminator - every draw carrying slot 7's own art is one this model's
/// own slot-8 display never needs, whatever local coordinate it happens to
/// sit at. `docs/rendering/start-gantry.md`'s "Implemented on HD" section has
/// the full accounting of what survives (the two background panels and the
/// digit board) against what a reference frame shows.
pub fn strip_fx350_art(model: &mut Model) -> usize {
    strip_texture(model, is_fx350_texture)
}

/// Shared retain-by-texture loop [`strip_slot_placeholders`] and
/// [`strip_fx350_art`] both need: drop every draw across all three draw lists
/// whose bound texture's label matches `matches`, and say how many.
fn strip_texture(model: &mut Model, matches: impl Fn(&str) -> bool) -> usize {
    let slots: Vec<usize> = model
        .textures
        .iter()
        .enumerate()
        .filter(|(_, t)| t.as_ref().is_some_and(|t| matches(&t.label)))
        .map(|(slot, _)| slot)
        .collect();
    if slots.is_empty() {
        return 0;
    }
    let is_match =
        |draw: &crate::mesh::DrawCall| draw.texture.is_some_and(|slot| slots.contains(&slot));
    let mut removed = 0;
    for draws in [
        &mut model.draws,
        &mut model.alpha_tested_draws,
        &mut model.transparent_draws,
    ] {
        let before = draws.len();
        draws.retain(|d| !is_match(d));
        removed += before - draws.len();
    }
    removed
}

/// The mounting surface a circuit authors for its start gantry.
///
/// All of it is measured off the track's own vertices, in track space, after
/// the mesh build has composed the scene transforms - the same space
/// [`crate::mesh::DrawCall::bounds`] is in.
#[derive(Debug, Clone, Copy)]
pub struct Mount {
    /// The scene node the surface belongs to, for reporting.
    pub node: Option<u32>,
    /// Centroid of the surface's vertices.
    pub centre: Vec3,
    /// Unit normal of the surface's plane, **sign unresolved**.
    ///
    /// The smallest-variance principal axis. Its sign is arbitrary: the same
    /// plane admits both, and nothing in a covariance says which side the
    /// track is on. [`Mount::matrix`] takes the facing direction from the
    /// caller for exactly this reason.
    pub normal: Vec3,
    /// Unit in-plane axis closest to world up, pointing upward.
    pub up: Vec3,
    /// Unit in-plane axis across the surface, completing a right-handed basis
    /// with [`Self::up`] and [`Self::normal`].
    pub right: Vec3,
    /// Full extent along [`Self::right`], in track units.
    pub width: f32,
    /// Full extent along [`Self::up`], in track units.
    pub height: f32,
    /// Full extent along [`Self::normal`] - how far from flat the surface is.
    ///
    /// Small against [`Self::width`] is what makes the plane meaningful; a
    /// caller that finds this comparable to the other two has not found a
    /// panel and should not treat the normal as one.
    pub thickness: f32,
    /// How many vertices the measurement is over.
    pub vertices: usize,
    /// Mean of the surface's own authored vertex normals, normalised.
    ///
    /// A second, independent opinion on which side of the plane faces out,
    /// and unlike [`Self::normal`] it carries a sign - the artist authored
    /// one. Zero-length when the normals cancel, which is what a two-sided
    /// panel modelled back to back would give, so a caller must not rely on
    /// it alone. `gantry_mount_ground_truth` reports the angle between this
    /// and the track's own start-line forward rather than assuming they
    /// agree.
    pub outward: Vec3,
}

impl Mount {
    /// The model matrix that stands a gantry on this mount, facing `forward`.
    ///
    /// `forward` is the direction the *race* runs at the start line - the
    /// track tangent - and it resolves [`Self::normal`]'s sign and nothing
    /// else: the basis is the surface's own. `model_forward` is the axis the
    /// gantry model's own board faces in its own space, and `scale` is applied
    /// uniformly.
    ///
    /// The translation is [`Self::centre`] exactly. No nudge, no lift: if the
    /// gantry sits wrong, the mount is wrong and that is the thing to fix.
    #[must_use]
    pub fn matrix(&self, forward: Vec3, model_forward: Vec3, scale: f32) -> Mat4 {
        let normal = self.facing(forward);
        // The mount's own basis, re-orthogonalised around the resolved normal
        // so that `up` stays the surface's up rather than being recomputed
        // from a world axis the circuit may not agree with.
        let right = self.up.cross(normal).normalize_or_zero();
        let right = if right == Vec3::ZERO {
            self.right
        } else {
            right
        };
        let up = normal.cross(right).normalize_or_zero();
        let basis = Mat3::from_cols(right, up, normal);
        // The rotation that takes the model's own facing axis onto the mount's
        // normal, expressed in the mount's basis: a model that faces -Z needs
        // a half turn about its up axis before the basis applies.
        let align = Quat::from_rotation_arc(model_forward.normalize_or_zero(), Vec3::Z);
        Mat4::from_scale_rotation_translation(
            Vec3::splat(scale),
            Quat::from_mat3(&basis) * align,
            self.centre,
        )
    }

    /// [`Self::normal`] with its sign resolved to point along `forward`.
    #[must_use]
    pub fn facing(&self, forward: Vec3) -> Vec3 {
        if self.normal.dot(forward) < 0.0 {
            -self.normal
        } else {
            self.normal
        }
    }
}

/// The mount a track model authors: the backing panel when it has one, else
/// slot 8's stub.
///
/// **Matched by stem, so one list answers for every title.** [`BACKPLATE_STEM`]
/// is a Pulse-only texture and [`SLOT8_STEM`] is every title's, so the ordering
/// only matters on Pulse, where the backing panel (present on eleven of twelve
/// circuits alongside the stub) is the one `docs/rendering/start-gantry.md`'s
/// `14_Track` case settles on.
///
/// `None` when nothing binds either - a circuit this project cannot place a
/// gantry on, which is a thing to report rather than to paper over with a
/// coordinate from a circuit that does.
#[must_use]
pub fn mount(model: &Model) -> Option<Mount> {
    surface(model, BACKPLATE_STEM).or_else(|| surface(model, SLOT8_STEM))
}

/// The plane of every draw in `model` that binds a texture whose file stem is
/// `stem`.
///
/// Matched on the texture's own label, case-insensitively and on the file
/// stem alone, because a track's texture labels are bare file names on Pulse
/// and full archive paths on HD, and neither is consistent in case across
/// circuits.
#[must_use]
pub fn surface(model: &Model, stem: &str) -> Option<Mount> {
    let slots: Vec<usize> = model
        .textures
        .iter()
        .enumerate()
        .filter(|(_, t)| {
            t.as_ref().is_some_and(|t| {
                oag_assets::texture_name::has_stem(&t.label, stem)
                    || (stem == SLOT8_STEM && slot_number(&t.label) == Some(8))
            })
        })
        .map(|(slot, _)| slot)
        .collect();
    if slots.is_empty() {
        return None;
    }

    let bound: Vec<SurfaceDraw> = [
        &model.draws,
        &model.alpha_tested_draws,
        &model.transparent_draws,
    ]
    .into_iter()
    .flatten()
    .filter(|d| d.texture.is_some_and(|slot| slots.contains(&slot)))
    .map(|draw| {
        let (positions, normals) = draw
            .range
            .clone()
            .map(|i| {
                let v = model.vertices[model.indices[i as usize] as usize];
                (Vec3::from(v.position), Vec3::from(v.normal))
            })
            .unzip();
        SurfaceDraw {
            node: draw.node,
            centre: Vec3::from(draw.bounds.centre),
            radius: draw.bounds.radius,
            positions,
            normals,
        }
    })
    .collect();
    mount_of(&bound)
}

/// One draw bound to a gantry texture: what [`mount_of`] measures.
struct SurfaceDraw {
    node: Option<u32>,
    /// The draw's bounding sphere.
    centre: Vec3,
    radius: f32,
    /// A position and a normal for every index of the draw.
    positions: Vec<Vec3>,
    normals: Vec<Vec3>,
}

/// The mount of the draws that bind one stem.
fn mount_of(bound: &[SurfaceDraw]) -> Option<Mount> {
    // A texture can be bound on quads that stand far apart: circuit `11` binds
    // `billboard8` on the board (164 units ahead of the Start Position) and on a
    // 75-index quad 795 units away, and one plane fitted across both is a
    // 44.6 x 643.7 sliver hung over the grid. The board is the draw with the
    // most indices (chosen, not measured; on `11` and `14` it is also the one
    // ahead of the Start Position), and a draw joins it only when the two
    // bounding spheres touch, so a board built of adjacent draws stays whole.
    let anchor = bound.iter().max_by_key(|d| d.positions.len())?;
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut node = None;
    for draw in bound
        .iter()
        .filter(|d| (d.centre - anchor.centre).length() <= anchor.radius + d.radius)
    {
        node = node.or(draw.node);
        positions.extend_from_slice(&draw.positions);
        normals.extend_from_slice(&draw.normals);
    }
    let mut mount = plane(node, &positions)?;
    mount.outward = normals
        .iter()
        .fold(Vec3::ZERO, |a, n| a + *n)
        .normalize_or_zero();
    Some(mount)
}

/// [`mount`] read straight off a track's `.vex` file, for a build that has no
/// [`Model`] of the whole track. Its `node` is `None` and only what [`Mount`]
/// measures off positions is meant for use: the normals are not read.
#[must_use]
pub fn mount_from_vex(data: &[u8]) -> Option<Mount> {
    surface_from_vex(data, BACKPLATE_STEM).or_else(|| surface_from_vex(data, SLOT8_STEM))
}

fn surface_from_vex(data: &[u8], stem: &str) -> Option<Mount> {
    let nodes = vex::nodes(data).ok()?;
    let classes = vex::classes_of(data).ok()?;
    let anchors = vex::anim_anchors(data, &nodes);
    let textures: Vec<bool> = nodes
        .iter()
        .filter(|n| Some(n.class_id) == classes.texture)
        .map(|n| {
            vex::texture_asset_path(&data[n.payload()]).is_some_and(|path| {
                let file = path.rsplit(['/', '\\']).next().unwrap_or(&path);
                oag_assets::texture_name::has_stem(file, stem)
            })
        })
        .collect();
    let mut bound = Vec::new();
    for (index, node) in nodes.iter().enumerate() {
        if Some(node.class_id) != classes.mesh {
            continue;
        }
        let payload = &data[node.payload()];
        let materials = vex::mesh_materials(payload);
        let to_world = &anchors.get(index)?.local;
        for list in [0, 1] {
            for batch in vex::mesh_batches(payload, list).ok()? {
                let texture = materials
                    .get(usize::from(batch.material_index))
                    .copied()
                    .flatten()
                    .map(|m| m.texture as usize);
                if texture.and_then(|t| textures.get(t)) != Some(&true) {
                    continue;
                }
                let placed: Vec<Vec3> = batch
                    .vertices
                    .iter()
                    .map(|v| Vec3::from(vex::transform_point(to_world, v.position)))
                    .collect();
                let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
                for p in &placed {
                    (lo, hi) = (lo.min(*p), hi.max(*p));
                }
                let centre = (lo + hi) * 0.5;
                let positions: Vec<Vec3> = batch
                    .triangles()
                    .into_iter()
                    .flatten()
                    .map(|i| placed[i as usize])
                    .collect();
                if !positions.is_empty() {
                    bound.push(SurfaceDraw {
                        node: None,
                        centre,
                        radius: (hi - centre).length(),
                        positions,
                        normals: Vec::new(),
                    });
                }
            }
        }
    }
    mount_of(&bound)
}

/// Drops every draw whose node stands **outside the mount's own panel** at
/// `seconds`, and says how many it dropped.
///
/// # Why a gantry needs this at all
///
/// `321Go_StartFinish.vex` is one object carrying every state the gantry ever
/// shows, as non-overlapping windows on a single timeline
/// (`docs/rendering/start-gantry.md`, "One asset, the whole race"). A state
/// that is not its turn is not hidden - it is **parked off to the side**:
/// `Final_Lap` and `Honey_Board` sit 33 units left of the aperture until they
/// slide in at 9.333 s, and the two chequered boards 43 units right until
/// 12.333 s. The countdown panel itself sits at the origin.
///
/// The original has somewhere to park them, because the aperture is a hole in
/// the track's own structure and the parked boards are behind it. This project
/// draws the model in open air, so without this the very first frame of a race
/// shows a full-size, perfectly legible `FINAL LAP` board hanging beside the
/// countdown - a state whose trigger is unrecovered, announced on lap one.
///
/// # The panel is the aperture, and the track authors its width
///
/// So the test is the mount's own width, measured off the circuit's geometry
/// by [`surface`]: a draw whose node centre is further than half of it from the
/// panel's centre is not on the board. That is a measurement, not a list of
/// node names - and it keeps the parts that *are* on the board at `seconds`
/// (the countdown panel and its backlight; the `Board`, `Text` and `Arrow`
/// dressing, which is parked 34 units **below** rather than aside and so
/// passes a horizontal test) without naming any of them.
///
/// `seconds` is when the parking is evaluated. A one-shot rather than a
/// per-frame cull because the retained states do not leave the panel and the
/// dropped ones do not enter it before
/// `oag_raceplay::gantry::CLOCK_LIMIT`.
pub fn clip_to_panel(model: &mut Model, half_width: f32, seconds: f32) -> usize {
    let total = model.draws.len() + model.alpha_tested_draws.len() + model.transparent_draws.len();
    let outside = panel::beside(&panel::midpoints(model, seconds), half_width, total);
    let keep = |d: &crate::mesh::DrawCall| !outside.contains(&panel::key(d));
    model.draws.retain(keep);
    model.alpha_tested_draws.retain(keep);
    model.transparent_draws.retain(keep);
    outside.len()
}

/// The plane of every draw in `model` that came from one scene node.
///
/// The node-keyed counterpart of [`surface`], for a model whose interesting
/// piece has a *name* rather than a distinctive texture -
/// `321Go_StartFinish.vex`'s own `start_light_321go` glyph board, which is
/// what a mount's basis has to be matched against.
#[must_use]
pub fn node_plane(model: &Model, node: u32) -> Option<Mount> {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    for draws in [
        &model.draws,
        &model.alpha_tested_draws,
        &model.transparent_draws,
    ] {
        for draw in draws.iter().filter(|d| d.node == Some(node)) {
            for i in draw.range.clone() {
                let v = model.vertices[model.indices[i as usize] as usize];
                positions.push(Vec3::from(v.position));
                normals.push(Vec3::from(v.normal));
            }
        }
    }
    let mut mount = plane(Some(node), &positions)?;
    mount.outward = normals
        .iter()
        .fold(Vec3::ZERO, |a, n| a + *n)
        .normalize_or_zero();
    Some(mount)
}

/// The principal-axis frame of a set of points, or `None` for fewer than three.
fn plane(node: Option<u32>, positions: &[Vec3]) -> Option<Mount> {
    if positions.len() < 3 {
        return None;
    }
    let centre = positions.iter().fold(Vec3::ZERO, |a, p| a + *p) / positions.len() as f32;

    let mut covariance = [[0.0f32; 3]; 3];
    for p in positions {
        let d = *p - centre;
        for (r, row) in covariance.iter_mut().enumerate() {
            for (c, cell) in row.iter_mut().enumerate() {
                *cell += d[r] * d[c];
            }
        }
    }
    let n = positions.len() as f32;
    for row in &mut covariance {
        for cell in row {
            *cell /= n;
        }
    }

    let (values, vectors) = jacobi(covariance);
    // Ascending by eigenvalue: the smallest-variance axis is the normal, the
    // largest is the surface's long axis.
    let mut order = [0usize, 1, 2];
    order.sort_by(|a, b| values[*a].total_cmp(&values[*b]));
    let normal = vectors[order[0]];
    let mid = vectors[order[1]];
    let long = vectors[order[2]];

    // Of the two in-plane axes, the one with the larger vertical component is
    // this surface's up. A start-line board is wider than it is tall, so the
    // long axis is normally the horizontal one - but that is an expectation,
    // not a rule, and picking by verticality does not depend on it.
    let (mut up, mut right) = if mid.y.abs() > long.y.abs() {
        (mid, long)
    } else {
        (long, mid)
    };
    if up.y < 0.0 {
        up = -up;
    }
    // Right-handed with the raw normal; `Mount::matrix` re-derives it once the
    // sign is resolved, so this is the reported basis rather than the drawn one.
    if right.cross(up).dot(normal) < 0.0 {
        right = -right;
    }

    let extent = |axis: Vec3| {
        let mut lo = f32::MAX;
        let mut hi = f32::MIN;
        for p in positions {
            let d = (*p - centre).dot(axis);
            lo = lo.min(d);
            hi = hi.max(d);
        }
        hi - lo
    };

    Some(Mount {
        node,
        centre,
        normal,
        up,
        right,
        width: extent(right),
        height: extent(up),
        thickness: extent(normal),
        vertices: positions.len(),
        outward: Vec3::ZERO,
    })
}

/// Eigenvalues and unit eigenvectors of a symmetric 3x3, by Jacobi rotation.
///
/// Written out rather than pulled in: `glam` has no symmetric eigensolver, and
/// three sweeps of a 3x3 Jacobi is a dozen lines. The renderer is exempt from
/// the simulation's determinism rules (`docs/architecture/determinism.md`), but
/// this is plain `f32` arithmetic anyway - it feeds a model matrix, not a state
/// hash.
fn jacobi(mut a: [[f32; 3]; 3]) -> ([f32; 3], [Vec3; 3]) {
    let mut v = [[1.0f32, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for _ in 0..32 {
        // The largest off-diagonal magnitude decides whether another sweep is
        // worth anything, and which pair to annihilate.
        let mut p = 0;
        let mut q = 1;
        let mut best = a[0][1].abs();
        for (i, j) in [(0usize, 2usize), (1, 2)] {
            if a[i][j].abs() > best {
                best = a[i][j].abs();
                p = i;
                q = j;
            }
        }
        if best <= 1e-9 {
            break;
        }
        let theta = 0.5 * (a[q][q] - a[p][p]) / a[p][q];
        let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
        let c = 1.0 / (t * t + 1.0).sqrt();
        let s = t * c;
        let mut rotated = a;
        for k in 0..3 {
            rotated[k][p] = c * a[k][p] - s * a[k][q];
            rotated[k][q] = s * a[k][p] + c * a[k][q];
        }
        let mut next = rotated;
        for k in 0..3 {
            next[p][k] = c * rotated[p][k] - s * rotated[q][k];
            next[q][k] = s * rotated[p][k] + c * rotated[q][k];
        }
        a = next;
        let mut vn = v;
        for k in 0..3 {
            vn[k][p] = c * v[k][p] - s * v[k][q];
            vn[k][q] = s * v[k][p] + c * v[k][q];
        }
        v = vn;
    }
    (
        [a[0][0], a[1][1], a[2][2]],
        [
            Vec3::new(v[0][0], v[1][0], v[2][0]).normalize_or_zero(),
            Vec3::new(v[0][1], v[1][1], v[2][1]).normalize_or_zero(),
            Vec3::new(v[0][2], v[1][2], v[2][2]).normalize_or_zero(),
        ],
    )
}

#[cfg(test)]
mod tests;
