//! How a title draws its circuits' `cloudGroup` nodes.
//!
//! The nodes and their attributes are the same scene-tree classes on every title
//! that authors them, and the field a group builds from them is one law
//! (`oag_fx::cloud::field`). What a title changes is the texture, how many rows
//! of cells it holds, which cells a cube of each `kind` draws from, and how the
//! draw shades them. `docs/ghidra/functions/psp-pulse-usa/clouds.md`.

/// One title's cloud draw.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CloudLook {
    /// The atlas entry every sprite draws with.
    pub texture: &'static str,
    /// The atlas is four cells wide and this many tall.
    pub atlas_rows: u8,
    /// The cells a cube of `kind` 0 to 3 draws from, as `(first, count)`.
    pub cells: [(u8, u8); 4],
    /// Fades a sprite out as it nears the eye, or `None` where the draw does
    /// not.
    pub depth_fade: Option<DepthFade>,
    /// Whether the vertex colour is multiplied by the decoded texel as a
    /// linear value, rather than as a gamma-authored one.
    pub linear_vertex_colour: bool,
    /// Whether the draw also scales the destination alpha, the bloom's glow
    /// mask, by one minus its own, so a cloud hides the glow of what it covers.
    pub erases_glow_mask: bool,
    /// Whether the clouds also draw in the Zone modes
    /// (`Mode::on_zone_mask`).
    pub draws_in_zone: bool,
    /// How many times the original draws the clouds per 60 Hz tick of ours. The draw adds each
    /// sprite's rotation rate to its phase, so a 30 per second original is `0.5`.
    pub draws_per_tick: f32,
}

/// Alpha is scaled by `clamp((depth - near) / span, 0, 1)`, `depth` being the
/// sprite centre's distance in front of the eye.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DepthFade {
    /// Depth at which a sprite is wholly transparent.
    pub near: f32,
    /// Depth past `near` over which it becomes wholly opaque.
    pub span: f32,
}
