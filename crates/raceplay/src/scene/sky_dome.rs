//! HD's Zone sky dome's per-frame state - see [`super::Scene::sky_dome`].

#[derive(Debug)]
pub(super) struct SkyDome {
    pub(super) store: oag_display::scene_store::SceneStore,
    /// The `(horizon, zenith)` pair the dome's vertices hold.
    pub(super) written: std::cell::Cell<Option<([f32; 3], [f32; 3])>>,
}
