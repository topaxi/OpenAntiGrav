//! A [`Draw`] list as the quads a renderer draws: the data half of the UI renderer.
//!
//! Positions are in the grid the source's XML places widgets in and texture coordinates in
//! texels, so nothing here knows a target or a graphics API. `oag-game` uploads [`Quad`]s as
//! instances; a renderer without instancing takes [`triangles::expand`].

pub mod fade;
mod list;
mod stretch;
mod text;
pub mod triangles;

pub use list::unwrapped;
pub use stretch::HudStretch;
pub use text::{Faces, GlyphSlot, Line, magnify_quads, stretch_quads};

/// One quad.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Quad {
    pub rect: [f32; 4],
    pub uv: [f32; 4],
    pub color: [f32; 4],
    /// The colour the glyph's baked outline takes, RGBA.
    ///
    /// Only the atlas path reads it, and only for a font that bakes an outline -
    /// the two HUD ones. Everywhere else the atlas's mask is a constant 255, so
    /// the mix collapses to `color` and this is never visible. See
    /// `crate::font::Atlas::luma`.
    pub border: [f32; 4],
    /// Which texture `uv` indexes: [`MODE_ATLAS`] or [`MODE_SPRITE`].
    ///
    /// Per-quad rather than per-pipeline, so images, text and fills stay in one
    /// instance stream and the draw list's own back-to-front order is honoured
    /// without splitting the pass. The movie still needs a split because it is a
    /// genuinely different pipeline; a sprite is not.
    pub mode: f32,
    /// Clockwise turn about the quad's own centre, in radians.
    ///
    /// `0.0` for everything but [`Draw::RotatedSprite`]. The **geometry** spins
    /// and the `uv` does not, which is what makes this a rotated model rather
    /// than a rotated texture lookup: the four corner brackets of the lock-on
    /// reticle are one model drawn four times.
    ///
    /// A trailing attribute, so adding it changed no existing site's meaning -
    /// see [`Draw::RotatedSprite`] on why the variant is separate too.
    pub rotation: f32,
    /// How far the quad's top-left corner is pulled right and its top-right
    /// corner pulled left, in screen units.
    ///
    /// `[0.0, 0.0]` for everything but [`Draw::ChamferedFill`], HD's menu
    /// blocks' top band. Moving the two corners rather than adding vertices
    /// keeps this a trailing field on the six-vertex quad: the triangles are
    /// `TL, TR, BL` and `BL, TR, BR`, so a pulled `TR` turns the second's
    /// shared edge into a diagonal and a pulled `TL` does the same to the
    /// first's `TL`-`BL` edge. See [`Draw::ChamferedFill`].
    pub chamfer: [f32; 2],
    /// How many times `uv` repeats across and down the quad - `[0, 0]` for
    /// every quad but a [`Draw::TiledSprite`], whose `uv` is one tile of the
    /// sheet rather than the whole patch. Read by the fragment stage, which
    /// wraps its own texture coordinate rather than relying on a sampler
    /// address mode: the tile is a patch *inside* the sheet, so the sampler's
    /// repeat would wrap the sheet, not the patch.
    pub tile: [f32; 2],
    /// How far the `Dynamic HUD` warp moves each corner down, in grid units: top-left,
    /// top-right, bottom-left, bottom-right. Zero but on a bent HUD's quads; see
    /// `oag-game`'s warp.
    pub warp: [f32; 4],
}

/// A quad whose `uv` is in glyph-atlas pixels, sampled for coverage.
pub const MODE_ATLAS: f32 = 0.0;
/// A quad whose `uv` is in sprite-sheet pixels, sampled as RGBA.
pub const MODE_SPRITE: f32 = 1.0;
/// [`MODE_SPRITE`], composited **additively** rather than over.
///
/// A third mode rather than a second pipeline, which keeps the draw list's own
/// back-to-front order intact: the pass never splits. The pipeline blends
/// *premultiplied* alpha, so an additive quad is one emitting an alpha of zero
/// (see `ui.wesl`'s `fs_main` and `Draw::BlendedSprite`). Both this and
/// [`MODE_SPRITE`] index the sheet, so `mode > 0.5` still means "a sheet quad".
pub const MODE_SPRITE_ADDITIVE: f32 = 2.0;
/// A solid quad whose colour runs from `color` at its left edge to `border`
/// at its right - [`Draw::GradientFill`]. The vertex stage interpolates the
/// two and then hands the fragment stage an ordinary [`MODE_ATLAS`] fill, so
/// the pipeline stays one pass with one back-to-front order.
pub const MODE_GRADIENT: f32 = 3.0;
/// A quad whose `uv` is in the **face atlas's** pixels - [`Draw::FacedText`],
/// sampled from a second glyph texture bound alongside the main one rather
/// than replacing it, the way [`MODE_SPRITE`] samples a second texture
/// beside [`MODE_ATLAS`]. Only emitted once the role it names has actually
/// loaded; see [`Faces::push_text`].
pub const MODE_FACE_ATLAS: f32 = 4.0;
/// A quad whose `uv` is in the **buttons atlas's** pixels -
/// [`Draw::FacedText`] with `role: "Buttons"`, sampled from a
/// *third* glyph texture (the third atlas) rather than either of
/// the other two - HD's own screen title (`Title`-role, [`MODE_FACE_ATLAS`])
/// and its footer's button glyphs (`Buttons`-role, this) are on screen in
/// the same frame, so one secondary slot cannot serve both. Only emitted
/// once [`Faces::buttons_atlas`] has actually loaded; see
/// [`GlyphSlot`] for why this mode has **no**
/// fallback to [`MODE_ATLAS`] the way [`MODE_FACE_ATLAS`] does.
pub const MODE_BUTTONS_ATLAS: f32 = 5.0;

/// [`MODE_GRADIENT`] over a sprite-sheet quad - [`Draw::GradientSprite`].
/// The vertex stage grades `color` into `border` across the quad and hands the
/// fragment stage an ordinary [`MODE_SPRITE`] quad.
pub const MODE_SPRITE_GRADIENT: f32 = 6.0;

/// One sheet-textured triangle - [`Draw::Triangles`]. The instance has no
/// room for a triangle under its own names, so [`Quad::triangle`] packs the
/// three corners into its fields and the vertex stage of `ui.wesl` unpacks them;
/// the quad's six vertices then draw it once and a degenerate copy.
pub const MODE_TRIANGLE: f32 = 7.0;

/// One solid-colour triangle - [`Draw::SolidTriangles`]. Packed by
/// [`Quad::solid_triangle`]; `ui.wesl` draws it as an atlas fill of its colour.
pub const MODE_TRIANGLE_SOLID: f32 = 8.0;

impl Quad {
    /// The triangle `corners` as one instance. Packing, which `ui.wesl`'s
    /// `triangle_vertex` mirrors: `rect` holds positions 0 and 1, `uv` position 2
    /// then sheet pixel 0, `color` sheet pixels 1 and 2, `border` the colour of
    /// corner 0 and the red of corner 1, `chamfer` its green and blue, `tile` the
    /// red and green of corner 2 and `rotation` its blue.
    pub fn triangle(corners: &[crate::frontend::Corner; 3]) -> Self {
        let [a, b, c] = corners;
        Self {
            rect: [a.at[0], a.at[1], b.at[0], b.at[1]],
            uv: [c.at[0], c.at[1], a.uv[0], a.uv[1]],
            color: [b.uv[0], b.uv[1], c.uv[0], c.uv[1]],
            border: [a.color[0], a.color[1], a.color[2], b.color[0]],
            mode: MODE_TRIANGLE,
            rotation: c.color[2],
            chamfer: [b.color[1], b.color[2]],
            tile: [c.color[0], c.color[1]],
            warp: [0.0; 4],
        }
    }
}

impl Quad {
    /// The solid triangle `corners` in `color`, sampling the atlas's solid texel `solid`
    /// (sheet-free: the same patch [`Faces::push_solid`] fills with). Packing, which
    /// `ui.wesl`'s `triangle_vertex` mirrors: `rect` holds positions 0 and 1, `uv` position 2
    /// then the texel, `color` the colour.
    pub fn solid_triangle(corners: &[[f32; 2]; 3], color: [f32; 4], solid: [f32; 2]) -> Self {
        let [a, b, c] = corners;
        Self {
            rect: [a[0], a[1], b[0], b[1]],
            uv: [c[0], c[1], solid[0], solid[1]],
            color,
            border: [color[0], color[1], color[2], 0.0],
            mode: MODE_TRIANGLE_SOLID,
            rotation: 0.0,
            chamfer: [0.0, 0.0],
            tile: [0.0, 0.0],
            warp: [0.0; 4],
        }
    }
}
