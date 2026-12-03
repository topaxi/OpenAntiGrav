//! The circuit's sky reflection map, built on a thread of its own while the rest of the load
//! reads, so `race-build` finds it ready.

use oag_mesh::mesh::Model;

/// Builds the map `race::Scene` binds for `sky` and leaves it on the model
/// ([`Model::sky_reflection`]), where the scene reads it first.
///
/// A cube sky's map is a resample of its faces. A mesh sky (Pulse's and Pure's) has one cast out
/// of its dome only where `water` says the circuit draws enhanced water. A sky with a map
/// already, or none to build, starts no thread. On the web the scene builds it, as it would here.
pub(super) struct SkyMapJob {
    #[cfg(not(target_arch = "wasm32"))]
    task: Option<oag_thread::Task<Option<Vec<u8>>>>,
}

impl SkyMapJob {
    /// Starts building the map of `sky`.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn start(sky: Option<&Model>, water: bool) -> Self {
        let task = sky
            .filter(|sky| sky.sky_reflection.is_none() && (water || has_faces(sky)))
            .map(|sky| {
                let sky = sky.clone();
                oag_thread::Task::spawn("race-sky-map", move || {
                    let _trace = oag_assets::load_trace::join();
                    oag_assets::load_trace::phase("sky reflection map");
                    oag_mesh::mesh::sky_paraboloid::from_sky(&sky).or_else(|| {
                        water
                            .then(|| oag_mesh::mesh::sky_paraboloid::from_mesh(&sky))
                            .flatten()
                    })
                })
            });
        Self { task }
    }

    #[cfg(target_arch = "wasm32")]
    pub(super) fn start(_sky: Option<&Model>, _water: bool) -> Self {
        Self {}
    }

    /// Waits for the map and leaves it on `sky`. A thread that would not start or panicked
    /// leaves the model as it was, and the scene builds the map itself.
    pub(super) fn finish(
        #[cfg_attr(target_arch = "wasm32", allow(unused_mut))] mut self,
        sky: &mut Option<Model>,
    ) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(Ok(Some(map))) = self.task.take().and_then(|mut task| task.join())
            && let Some(sky) = sky
        {
            sky.sky_reflection = Some(std::sync::Arc::new(map));
        }
        #[cfg(target_arch = "wasm32")]
        let _ = sky;
    }
}

/// Whether `sky` is six faces, the shape [`oag_mesh::mesh::sky_paraboloid::from_sky`] resamples.
#[cfg(not(target_arch = "wasm32"))]
fn has_faces(sky: &Model) -> bool {
    sky.textures.len() == 6
}
