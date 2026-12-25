//! [`LoadWorker`]: reading a circuit off the disc on a thread of its own, so
//! the window keeps drawing while it happens.
//!
//! # Why this exists at all
//!
//! Loading on the frame thread (`self.stalled = true; race::load(options)?`) is
//! too slow. Measured across every circuit on all four discs in hand,
//! that call is **1.5 to 5 seconds** - the PS3's circuits are the slow end - and
//! for all of it the event loop is not pumping. A window that stops answering
//! the compositor for four seconds is not a window that looks busy; on some it
//! is greyed out and offered for killing.
//!
//! So the load moves to a thread and the loading screen goes up over it, which
//! is the same shape `crate::boot::worker::MediaWorker` already has for the boot's own
//! movies - deliberately, because the two waits are the same problem and a
//! second mechanism for it would be a second thing to keep in step with the
//! frame loop.
//!
//! # What it does not do
//!
//! **No progress counting** (stages are reported, see [`super::stages`]). `crate::loading::Phase::Race`'s own
//! documentation carries the reasoning: the other two waits this screen covers
//! are the boot's movies and a prefetch, neither of which any release counts,
//! and the figures are what make them bearable. A race load is the wait the original
//! *also* has, and what the original puts up for it is a still and a word or a
//! wave and a tip - so a bar here would be this build decorating a screen the
//! disc authors. The circuit's name goes up, and nothing else this build made
//! up.
//!
//! **No cancellation.** `crate::prefetch`'s worker carries a stop flag because
//! it runs for ten minutes and a player may quit inside one; this runs for
//! seconds and its result is the thing being waited for. Dropping the handle
//! detaches the thread, which finishes its read and drops a `Loaded` nobody
//! wanted.

use std::sync::{Arc, Mutex};

use super::stages::LoadStages;
use super::{Loaded, Options, TextureSink};

/// A circuit being read, on a thread.
///
/// Without a [`TextureSink`] it holds no GPU and hands back none:
/// [`super::load`] produces plain data - vertex and index buffers, handling
/// blocks, a spline - and the device only enters at `Stage::race`, which runs
/// on the frame thread with the result. That is what makes the split cheap
/// rather than a rewrite; see [`super::SimSetup`]'s own "no graphics driver".
///
/// With one, the thread is inside the driver for every texture and its result
/// holds their views, so it is a GPU worker (`oag_thread::gpu_workers`).
#[derive(Debug)]
pub struct LoadWorker {
    /// The load, on a thread natively and on a Web Worker in the browser,
    /// where the page's thread polls it and never waits (`oag_thread::Task`;
    /// `docs/tools/web.md`, "Threads").
    task: oag_thread::Task<anyhow::Result<Box<Loaded>>>,
    /// What the screen puts on the line where the other phases put an entry
    /// name. Shared rather than owned because the thread refines it: the
    /// circuit a caller *asked* for may be `None`, and only the load knows
    /// which one the title then defaulted to.
    current: Arc<Mutex<Option<String>>>,
    /// How far the load has got, reported from its thread. See
    /// [`super::stages`].
    stages: LoadStages,
}

/// Whether the load thread starts learning a forked circuit's speed plans, before the launch
/// has seated the race and chosen its driver. A race left out learns them at the hand-over,
/// behind the loading screen, if it reads any.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlansAhead {
    /// The launch will change who flies which craft: a network host's race, split seating.
    No,
    /// The launch asks for this project's driver, which reads them.
    OurDriver,
    /// The launch asks for the original's driver, which reads none: only where the load finds
    /// that it cannot fly and this project's does.
    OriginalDriver,
}

impl PlansAhead {
    #[cfg(not(target_arch = "wasm32"))]
    fn wanted(self, loaded: &Loaded) -> bool {
        match self {
            Self::No => false,
            Self::OurDriver => true,
            // The driver's tables did not read, or a 2048 event that authors no AI.
            Self::OriginalDriver => {
                loaded.setup.original_tables.is_none()
                    || loaded
                        .campaign_2048_event
                        .as_ref()
                        .is_some_and(|event| event.ai.is_none())
            }
        }
    }
}

impl LoadWorker {
    /// Starts the load in the background.
    ///
    /// `label` is what a player reads for this circuit - the RACE page's own
    /// row, so it is the disc's localised name rather than the `PI_Track` id.
    /// `None` where the caller has no name to give, which draws no line rather
    /// than a made-up one.
    #[must_use]
    ///
    /// `sink` is the device the scene will be built from, where the caller has
    /// one: every texture is then uploaded as it is decoded instead of being
    /// held for the scene - see [`super::TextureSink`].
    ///
    /// Where `plan_ahead` says that the race will read speed plans, it is started on
    /// this thread once the circuit is read and begins learning them there
    /// ([`crate::SimRace::begin_speed_plans_ahead`]). The scene build then takes the
    /// started race ([`Loaded::started`]).
    pub fn spawn(
        options: Options,
        label: Option<String>,
        sink: Option<TextureSink>,
        plan_ahead: PlansAhead,
    ) -> Self {
        Self::spawn_ahead(options, label, sink, plan_ahead, None)
    }

    /// [`Self::spawn`] for a launch whose circuit was read while the player chose a ship
    /// ([`crate::Prefetch`]): the load's reads of those names are answered from what it holds,
    /// when the race is the one it was read for, and the prefetch is dropped with the load.
    #[must_use]
    pub fn spawn_ahead(
        options: Options,
        label: Option<String>,
        sink: Option<TextureSink>,
        plan_ahead: PlansAhead,
        prefetch: Option<crate::Prefetch>,
    ) -> Self {
        // No sink on the web: the load runs on a worker there, and wgpu's web
        // types stay on the page's thread (docs/tools/web.md, "Threads").
        #[cfg(target_arch = "wasm32")]
        return {
            drop((sink, prefetch));
            Self::spawn_with(label, plan_ahead, move || crate::load::load_boxed(&options))
        };
        #[cfg(not(target_arch = "wasm32"))]
        Self::spawn_with(
            label,
            plan_ahead,
            sinking(sink, move || {
                let _attached = prefetch.as_ref().map(crate::Prefetch::attach);
                crate::load::load_boxed(&options)
            }),
        )
    }

    /// [`Self::spawn`] for a Wipeout 2048 campaign event, resolved on the
    /// thread through [`super::load_event`] - the same overlay `--event`
    /// applies, reached from the front end's own map.
    #[must_use]
    pub fn spawn_event(
        options: Options,
        event: String,
        label: Option<String>,
        sink: Option<TextureSink>,
        plan_ahead: PlansAhead,
    ) -> Self {
        #[cfg(target_arch = "wasm32")]
        return {
            drop(sink);
            Self::spawn_with(label, plan_ahead, move || {
                crate::load::load_event_boxed(&options, &event)
            })
        };
        #[cfg(not(target_arch = "wasm32"))]
        Self::spawn_with(
            label,
            plan_ahead,
            sinking(sink, move || {
                crate::load::load_event_boxed(&options, &event)
            }),
        )
    }

    fn spawn_with(
        label: Option<String>,
        plan_ahead: PlansAhead,
        load: impl FnOnce() -> anyhow::Result<Box<Loaded>> + Send + 'static,
    ) -> Self {
        let current = Arc::new(Mutex::new(label));
        let stages = LoadStages::default();
        // Named for the same reason `boot-media` is: it should be obvious in a
        // debugger and in `top` which thread the window is waiting on.
        let task = oag_thread::Task::spawn_big("race-load", {
            let stages = stages.clone();
            move || {
                let _trace = oag_assets::load_trace::join();
                let loaded = {
                    let _scope = stages.open();
                    load()
                };
                // On the web, CPU work the page's thread would otherwise do in
                // the scene build; see `Loaded::started`.
                #[cfg(target_arch = "wasm32")]
                let loaded = loaded.map(|mut loaded| {
                    loaded.started = Some(Box::new(crate::Race::start(
                        loaded.setup.clone(),
                        loaded.view.clone(),
                        loaded.modules.clone(),
                    )));
                    loaded
                });
                // Natively, so the speed plans learn beside the scene build
                // rather than after it; see `Self::spawn`.
                #[cfg(not(target_arch = "wasm32"))]
                let loaded = loaded.map(|mut loaded| {
                    // Only where there is a fork: elsewhere this would only
                    // add a copy of the setup to the load and change nothing.
                    let forked = loaded
                        .setup
                        .course
                        .as_ref()
                        .is_some_and(|course| !course.routes().is_empty());
                    if forked && plan_ahead.wanted(&loaded) {
                        let mut race = crate::Race::start(
                            loaded.setup.clone(),
                            loaded.view.clone(),
                            loaded.modules.clone(),
                        );
                        race.core.begin_speed_plans_ahead();
                        loaded.started = Some(Box::new(race));
                    }
                    loaded
                });
                #[cfg(target_arch = "wasm32")]
                let _ = plan_ahead;
                loaded
            }
        });
        Self {
            task,
            current,
            stages,
        }
    }

    /// Whether the load has returned.
    ///
    /// `true` for a worker whose thread failed to spawn at all, so a caller
    /// polling this cannot wait forever on a thread that never started - the
    /// error surfaces from [`Self::join`] instead, where it can be reported.
    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.task.is_finished()
    }

    /// Takes the result, waiting if it is not in yet.
    ///
    /// **Never actually waits in the frame loop**, which only calls this once
    /// [`Self::is_finished`] is true - the same contract
    /// `crate::boot::worker::MediaWorker::join` has. `None` on the second call, and
    /// on a worker whose thread would not spawn.
    pub fn join(&mut self) -> Option<anyhow::Result<Box<Loaded>>> {
        let joined = self.task.join()?;
        // wasm32 caps the shared memory at 4 GiB and it never shrinks, so its
        // high-water mark is the number a load has to stay under.
        #[cfg(target_arch = "wasm32")]
        log::debug!(
            "web: module memory {} MiB after the race load",
            core::arch::wasm32::memory_size::<0>() / 16
        );
        // A panic on the load thread is reported as a failed load rather than
        // resumed here, which would take the window down with it. The caller's
        // own error path puts the player back in the menus.
        Some(joined.unwrap_or_else(|oag_thread::Panicked| {
            Err(anyhow::anyhow!("the circuit load panicked"))
        }))
    }

    /// What the screen should name as loading, right now.
    #[must_use]
    pub fn current(&self) -> Option<String> {
        match self.current.lock() {
            Ok(current) => current.clone(),
            // A poisoned lock means the load thread panicked while holding it.
            // The name is a caption; losing it is not worth a second panic, and
            // `join` above is where that failure is actually reported.
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }

    /// What the loading screen shows for this wait.
    ///
    /// Deliberately uncounted: there is no total, so the screen draws no figures.
    /// The load's stage rides in [`LoadProgress::stage`] for a bar that is
    /// stage-driven, which is Wipeout HD's. See this module's own documentation
    /// for why nothing is counted.
    #[must_use]
    pub fn progress(&self) -> LoadProgress {
        LoadProgress {
            current: self.current(),
            finished: self.is_finished(),
            stage: self.stages.reached(),
        }
    }
}

/// `load` with `sink` open around it, and registered as a GPU worker for as
/// long as the thread lives (`oag_thread::gpu_workers`): the process must not
/// exit while the sink is inside the driver, or while a result holding its
/// views is still to drop here.
#[cfg(not(target_arch = "wasm32"))]
fn sinking(
    sink: Option<TextureSink>,
    load: impl FnOnce() -> anyhow::Result<Box<Loaded>> + Send + 'static,
) -> impl FnOnce() -> anyhow::Result<Box<Loaded>> + Send + 'static {
    let guard = sink
        .as_ref()
        .map(|_| oag_thread::gpu_workers::Guard::enter("race-load"));
    move || {
        if let Some(guard) = guard {
            guard.hold_to_thread_end();
        }
        // Debug builds only: the exit-during-a-load test holds the load up so the process is
        // leaving while it runs, however fast the machine (`drive_ground_truth`).
        #[cfg(debug_assertions)]
        if let Some(ms) = std::env::var("OAG_TEST_RACE_LOAD_DELAY_MS")
            .ok()
            .and_then(|ms| ms.parse().ok())
        {
            std::thread::sleep(std::time::Duration::from_millis(ms));
        }
        let _scope = TextureSink::open_if(sink.as_ref());
        load()
    }
}

/// A race load's progress as the host's loading screen reads it.
///
/// Plain data, so the host (`oag_game`, whose `prefetch::Progress` the screen
/// polls) builds its own snapshot from it and this crate knows no loading screen.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LoadProgress {
    /// What the load is doing right now, when it has said.
    pub current: Option<String>,
    /// Nothing left to do, for any reason.
    pub finished: bool,
    /// The stage reached, `0` before the first.
    pub stage: u8,
}
