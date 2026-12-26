//! Compiling a race's recorded pipelines while the player is still in the menus.
//!
//! A [`Pass`] plans a list of [`Description`]s into the [`Kept`] store a race scene's scope opens
//! on, then creates them one by one on a few low-priority threads. A race started in the middle
//! finds every planned pipeline in the store: one that is done it uses, one being compiled it
//! waits for, and one not begun it takes on itself (`Pipeline::claim`), so none is ever compiled
//! twice. `docs/architecture/load-time.md`, "A race's shaders compile while the player is in the
//! menus".

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use super::recorded::{Description, Settings};
use super::{Kept, Key, Pipeline, compile};

type Job = (compile::Owned, Pipeline);

#[derive(Debug, Default)]
struct Shared {
    stop: AtomicBool,
    done: AtomicBool,
    compiled: AtomicU32,
    planned: AtomicU32,
}

/// One list of pipelines being compiled. Dropping it stops it, as [`Self::stop`] does.
#[derive(Debug)]
pub struct Pass {
    shared: Arc<Shared>,
}

impl Drop for Pass {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Pass {
    /// Starts compiling what `descriptions` ask for under `settings` into `kept`, in order, on
    /// `threads` threads. Returns at once: the store is locked and the shader parsed on a thread
    /// of the pass. `finished` runs on that thread once every pipeline has landed, and not where
    /// the pass was stopped first.
    #[must_use]
    pub fn start(
        device: &wgpu::Device,
        kept: Arc<Mutex<Kept>>,
        descriptions: impl FnOnce() -> Vec<Description> + Send + 'static,
        settings: Settings,
        threads: usize,
        finished: impl FnOnce() + Send + 'static,
    ) -> Self {
        let shared = Arc::new(Shared::default());
        let (device, pass) = (device.clone(), Arc::clone(&shared));
        spawn("pipelines-ahead", move || {
            let begun = std::time::Instant::now();
            let jobs = plan(&device, &kept, &descriptions(), &settings, &pass);
            pass.planned.store(jobs.len() as u32, Ordering::Relaxed);
            let jobs = Arc::new(Mutex::new(jobs));
            let helpers: Vec<_> = (1..threads)
                .filter_map(|_| {
                    let (jobs, pass) = (Arc::clone(&jobs), Arc::clone(&pass));
                    spawn("pipelines-ahead", move || work(&jobs, &pass))
                })
                .collect();
            work(&jobs, &pass);
            for helper in helpers {
                let _ = helper.join();
            }
            let stopped = pass.stopped();
            log::debug!(
                "pipelines ahead: {} of {} compiled on {threads} thread(s) in {:?}{}",
                pass.compiled.load(Ordering::Relaxed),
                pass.planned.load(Ordering::Relaxed),
                begun.elapsed(),
                if stopped { ", then stopped" } else { "" }
            );
            if !stopped {
                finished();
            }
            pass.done.store(true, Ordering::Release);
        });
        Self { shared }
    }

    /// Begins no further pipeline. Never waits: one already compiling lands on its own.
    pub fn stop(&self) {
        self.shared.stop.store(true, Ordering::Release);
    }

    /// Whether the pass's threads have ended.
    #[must_use]
    pub fn is_done(&self) -> bool {
        self.shared.done.load(Ordering::Acquire)
    }

    /// How many threads a pass gets: a quarter of the hardware's, one to three, so the menus and
    /// the read-ahead keep the rest.
    #[must_use]
    pub fn default_threads() -> usize {
        std::thread::available_parallelism()
            .map_or(1, std::num::NonZero::get)
            .div_euclid(4)
            .clamp(1, 3)
    }
}

impl Shared {
    /// Whether to begin nothing more.
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Acquire) || oag_thread::gpu_workers::stopping()
    }
}

/// A low-priority thread the process waits for at exit.
fn spawn(
    name: &'static str,
    job: impl FnOnce() + Send + 'static,
) -> Option<std::thread::JoinHandle<()>> {
    let guard = oag_thread::gpu_workers::Guard::enter(name);
    std::thread::Builder::new()
        .name(name.into())
        .stack_size(oag_thread::BIG_STACK)
        .spawn(move || {
            guard.hold_to_thread_end();
            oag_thread::lower_priority();
            job();
        })
        .inspect_err(|error| log::debug!("{name}: no thread ({error})"))
        .ok()
}

/// Puts every pipeline of `descriptions` the store lacks into it, unclaimed, and returns them
/// with what each is created from. One planned by an earlier pass and not begun is handed on;
/// one planned earlier and no longer asked for is dropped from the store.
fn plan(
    device: &wgpu::Device,
    kept: &Mutex<Kept>,
    descriptions: &[Description],
    settings: &Settings,
    pass: &Shared,
) -> VecDeque<Job> {
    let lock = || kept.lock().unwrap_or_else(PoisonError::into_inner);
    let arrays = crate::mesh_render::bindless::wanted(device);
    let mut shaders = lock().shader.clone();
    let mut layouts = [None, None];
    let mut wanted = Vec::new();
    for description in descriptions {
        if pass.stopped() {
            return VecDeque::new();
        }
        let bindless = arrays && description.is_bindless();
        let at = usize::from(bindless);
        // Parsed with the store unlocked, so nothing waits on it.
        let shader =
            shaders[at].get_or_insert_with(|| super::create_shader_module(device, bindless));
        let layout =
            layouts[at].get_or_insert_with(|| crate::mesh_render::layouts::whole(device, bindless));
        let request = settings.apply(description, device, shader, layout);
        wanted.push((request.as_request(Key::of), request));
    }
    let mut kept = lock();
    if pass.stopped() {
        return VecDeque::new();
    }
    if kept
        .shader
        .iter()
        .zip(&shaders)
        .any(|(held, ours)| held.is_some() && held != ours)
    {
        // Something else parsed the shader meanwhile, so these keys name another module.
        log::debug!("pipelines ahead: the store changed hands, nothing planned");
        return VecDeque::new();
    }
    kept.shader = shaders;
    kept.pipelines.retain(|key, (pipeline, _)| {
        pipeline.is_claimed() || wanted.iter().any(|(asked, _)| asked == key)
    });
    let generation = kept.generation;
    let mut jobs = VecDeque::new();
    for (key, request) in wanted {
        let pipeline = kept
            .pipelines
            .entry(key)
            .or_insert_with(|| (Pipeline::planned(), generation))
            .0
            .clone();
        if !pipeline.is_claimed() {
            jobs.push_back((request, pipeline));
        }
    }
    jobs
}

/// Creates jobs until none is left or the pass is stopped.
fn work(jobs: &Mutex<VecDeque<Job>>, pass: &Shared) {
    while !pass.stopped() {
        let Some((request, pipeline)) = jobs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop_front()
        else {
            return;
        };
        if !pipeline.claim(compile::Claim::Ahead) {
            continue;
        }
        // A request nothing validated yet: an error is a line in the log, not the end of the
        // game. The scopes are this thread's own.
        let scope = request
            .device
            .push_error_scope(wgpu::ErrorFilter::Validation);
        let created =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| request.create())).ok();
        let error = pollster::block_on(scope.pop());
        if let Some(error) = &error {
            log::warn!("pipelines ahead: a recorded pipeline is not valid: {error}");
        }
        pipeline.land(created.filter(|_| error.is_none()));
        pass.compiled.fetch_add(1, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests;
