//! How a vertex of a 2048 Zone circuit names its surface: the tags `build` and the race loader
//! write into `Vertex::colour` and `shade.wesl` reads.

/// The vertex colour of a `fc01_dummy` submesh before the loader knows the
/// fog: negative components no authored colour has. `oag_raceplay` replaces it
/// with the circuit's `fogColour`; one left in place is drawn black.
pub const FOG_FLAT: [f32; 4] = [-1.0, -1.0, -1.0, 1.0];

/// A `Zone_Colour<k>` vertex carries `colour.a = ZONE_COLOUR_ALPHA + k`
/// (`k` in `1..=8`, so `2.0..=9.0`): the shader reads the showing stage's
/// colour for slot `k` from `Zone::stage_colours` and keeps the vertex's own
/// rgb, the material's authored colour, where the stage table gives none.
pub const ZONE_COLOUR_ALPHA: f32 = 1.0;

/// The `colour.a` of a `fc01_dummy` vertex a native Zone race paints: the shader draws 2048's
/// growing surface there (`mesh_render::Zone::growing_palette`). `oag_raceplay` writes it over
/// [`FOG_FLAT`] where the stage table authors the paint.
pub const ZONE_GROWING_ALPHA: f32 = 10.0;

/// The `colour.a` of a `zonefc09_EQ_Gradient` vertex: the shader paints 2048's equaliser there
/// (`mesh_render::Zone::eq`). The vertex's `texcoord` is the material's first coordinate pair
/// (`Uv1_Uv2`'s first half), which picks the bar (the texel column, 0 to 15, 17 for the
/// background strip) and the height in it.
pub const ZONE_EQ_ALPHA: f32 = 11.0;

/// A `zonefc09_Pixelated[Racification]` vertex carries `colour.a = ZONE_PIXEL_ALPHA + k`
/// (`k` the `Zone_Colour<k>` it reads, so `13.0..=20.0`): the shader draws the material's own
/// `Zone_PixelatedTexture` over `Zone::background` and `Zone::stage_colours[k - 1]`
/// (`docs/formats/2048-material-params.md`, "The pixelated surfaces").
pub const ZONE_PIXEL_ALPHA: f32 = 12.0;

/// The `colour.a` of a `zonefc07_cube_animation_1` vertex of a Zone model: the shader draws the
/// cube field's program there (`mesh_render::Zone::cube`). The vertex's `colour.r` is
/// `VertexColour1.r`, its coordinate into the stage's ramp.
pub const ZONE_CUBE_ALPHA: f32 = 22.0;

/// Added to a fin vertex's `texcoord2.y` (the dataset's height ramp, `0..=1`): the shader treats
/// a vertex at or above it as a fin and lifts it by the growing front (`mesh::Model`'s
/// additive fin draws, `docs/rendering/2048-zone-growing.md`, "The fins"). No other 2048 lane
/// writes a `texcoord2.y` this high on a Zone circuit.
pub const ZONE_FIN_LANE: f32 = 16.0;
