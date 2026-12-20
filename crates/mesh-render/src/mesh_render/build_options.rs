//! The pipeline decisions a caller of [`super::build`] makes.

use super::{
    Anisotropy, Depth, GlowMask, ShadowMaps, ShadowReceiver, TRANSPARENT_BLEND, Texcoords,
    Velocity, zone,
};

/// What [`super::build`] builds the model against.
///
/// Each field is an independent decision; [`Self::new`] answers every one but
/// the target format with the common case, so a caller names only what differs:
/// `BuildOptions { depth: Depth::Sky, ..BuildOptions::new(format) }`.
#[derive(Debug, Clone)]
pub struct BuildOptions<'a> {
    /// The colour target's format; it is also the statement about colour space,
    /// see [`super::is_linear_target`].
    pub format: wgpu::TextureFormat,
    /// What a scene-format target stores - see `oag_display::scene_store::SceneStore`.
    pub store: oag_display::scene_store::SceneStore,
    pub anisotropy: Anisotropy,
    /// Must match the render pass's colour and depth attachments - 1 outside a
    /// race, or the MSAA row's count inside one. See
    /// `race::Scene::new`.
    pub sample_count: u32,
    pub depth: Depth,
    /// The state [`super::Built::blend_pipeline`] draws
    /// [`oag_mesh::mesh::Model::transparent_draws`] with. Almost every caller wants
    /// [`TRANSPARENT_BLEND`]; the one exception is the boost plume, which reuses
    /// this same opaque/cutout/blend machinery but needs `crate::exhaust::BLEND`
    /// instead, because its `_ADD` texture is additive rather than a lerp - see
    /// `race::Scene`'s `boost` field.
    pub blend: wgpu::BlendState,
    pub glow: GlowMask,
    pub velocity: Velocity,
    /// The Zone stage's two textures, or [`zone::StageArt::NONE`] outside an
    /// HD Zone race - see that type for why there are two.
    pub zone: &'a zone::StageArt,
    /// The frame's shadow maps, or [`ShadowMaps::NONE`] for the placeholders -
    /// see `shadow_map::resources`. A `Built` binds whichever it was given for
    /// its whole life, so a caller that gains a map mid-race rebuilds rather
    /// than rebinding, the same way a Zone stage texture does.
    pub shadow_maps: ShadowMaps<'a>,
    /// Which maps this model's surfaces may read - see `ShadowReceiver`, which
    /// carries why there are three states. A pipeline constant rather than a
    /// uniform field keeps it a property of the model, like `flame_*` and
    /// `colour_is_light` beside it.
    pub receives_shadow: ShadowReceiver,
    /// Where the coordinates come from - see [`Texcoords`].
    pub texcoords: Texcoords,
    /// Whether to build [`super::Built::prepass`] - see [`super::Prepass`].
    pub prepass: bool,
    /// Whether the opaque and cutout pipelines cull back faces, which no model
    /// asks for but Wipeout HD's behind-the-glass target (`oag_raceplay`'s
    /// `scene::behind_glass`), whose every chunk draw the original culls.
    pub cull_back: bool,
    /// Whether this caller hands the geometry to [`super::deferred::defer_geometry`]
    /// and takes parked texture writes, while a deferral scope is open. Every
    /// caller but `race::Drawable` keeps immediate writes.
    pub defer_uploads: bool,
    /// Whether to bind group 1 as arrays, one group for the whole model, where
    /// the device has the features - see [`super::bindless`].
    /// [`super::Built::bindless`] says whether it did; every caller draws
    /// [`super::Built::texture_binds`] otherwise.
    pub bindless: bool,
}

impl BuildOptions<'static> {
    /// `format`, and for everything else the plain scene model: colour only
    /// glow, no velocity, no shadow maps, immediate uploads.
    #[must_use]
    pub const fn new(format: wgpu::TextureFormat) -> Self {
        Self {
            format,
            store: oag_display::scene_store::SceneStore::Computed,
            anisotropy: Anisotropy::X16,
            sample_count: 1,
            depth: Depth::Scene,
            blend: TRANSPARENT_BLEND,
            glow: GlowMask::Protected,
            velocity: Velocity::None,
            zone: &zone::StageArt::NONE,
            shadow_maps: ShadowMaps::NONE,
            receives_shadow: ShadowReceiver::Mapped,
            texcoords: Texcoords::Interleaved,
            prepass: false,
            cull_back: false,
            defer_uploads: false,
            bindless: false,
        }
    }
}
