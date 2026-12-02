//! The foliage pipelines of a race the player switched to `ScenerySort::Depth`, compiled on a
//! worker while the pause menu keeps drawing (`docs/architecture/load-time.md`, "Eighth round").

use log::{debug, warn};

use super::Session;
use crate::app::stage::Stage;

impl Session {
    /// Starts compiling the foliage pairs every race on the stack left as recipes because it
    /// started under another sort: the one paused under the menus, one held under a replay
    /// watch and, from a script's `config`, the race on screen. Called where the switch to
    /// `Depth` is made; returns at once.
    ///
    /// **A scene keeps drawing in its previous sort until its last pair lands**
    /// (`oag_raceplay::Scene::foliage_ready`), so resuming the race mid-build shows the
    /// original's order for a few frames and then depth, with no frame waiting for the
    /// compiler and none drawing foliage without its pipelines. A build already running is
    /// harmless to ask for again: a recipe builds once, and the second worker waits for it.
    pub(super) fn build_race_foliage(&mut self) {
        let top = match self.stack.top() {
            Stage::Race(stage) => Some(&**stage),
            _ => None,
        };
        let recipes: Vec<_> = self
            .stack
            .races_under_top()
            .chain(top)
            .filter_map(|stage| stage.scene.as_deref())
            .flat_map(oag_raceplay::Scene::pending_foliage)
            .collect();
        if recipes.is_empty() {
            return;
        }
        let device = self.gpu.device.clone();
        #[cfg(target_arch = "wasm32")]
        {
            for recipe in &recipes {
                recipe.build(&device);
            }
            debug!("foliage pipelines: {} built in place", recipes.len());
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            // The worker creates pipelines on this device, so it is a GPU worker until it ends
            // (`oag_thread::gpu_workers`). Its name is what the dev overlay's thread column shows,
            // so it is short (`oag_present::perf::load`).
            let guard = oag_thread::gpu_workers::Guard::enter("foliage");
            let pipelines = self.gpu.race_pipelines.clone();
            self.foliage_builds
                .push(oag_thread::Task::spawn("foliage", move || {
                    guard.hold_to_thread_end();
                    let _watch = oag_assets::load_trace::watch();
                    oag_assets::load_trace::phase("foliage pipelines");
                    let started = std::time::Instant::now();
                    crate::app::race_cache::build_more_with(&pipelines, || {
                        for recipe in &recipes {
                            recipe.build(&device);
                        }
                    });
                    debug!(
                        "foliage pipelines: {} built in {} ms on a worker",
                        recipes.len(),
                        started.elapsed().as_millis()
                    );
                }));
        }
    }

    /// Called once a frame: collects the foliage workers that have finished.
    pub(crate) fn poll_foliage_builds(&mut self) {
        let mut running = Vec::new();
        for mut task in std::mem::take(&mut self.foliage_builds) {
            if !task.is_finished() {
                running.push(task);
            } else if let Some(Err(_)) = task.join() {
                warn!("foliage pipelines: the worker panicked; the race keeps its previous sort");
            }
        }
        self.foliage_builds = running;
    }
}
