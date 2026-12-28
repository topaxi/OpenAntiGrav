//! A closure on another thread, on every target this project builds for.
//!
//! Natively that is `std::thread`. In the browser `std::thread::spawn` is
//! unsupported even when the module has atomics, so a thread is a Web Worker
//! that shares the module's memory ([`web`]). The two differ in one more way
//! that shapes everything here: **the page's thread may not block**. A
//! contended `std::sync::Mutex` ends in `memory.atomic.wait32`, which Chromium
//! traps on there and Firefox blocks on, freezing the page, so [`lock`] spins
//! there instead, and [`Task`]
//! is polled through an atomic and taken only once it is done. See
//! docs/tools/web.md, "Threads" and "The page's thread may not wait".
//!
//! Below every crate that moves work off the frame loop (the race load, the
//! music fetch, the audio render-ahead loop) and above nothing of this
//! project's, so each of them reaches the same worker mechanism. [`par_map`] is
//! the short-lived case: a few independent items at once, waited for, and
//! [`prepared::Prepared`] the prepare-ahead one: start, poll, take or fall back.

use std::sync::atomic::{AtomicUsize, Ordering};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::{Arc, Condvar};
use std::sync::{LockResult, Mutex, MutexGuard};

pub use program::load_program_ahead;
pub use worker::{Worker, background};

pub mod counter;
pub mod frame;
pub mod gpu_workers;
#[cfg(not(target_arch = "wasm32"))]
pub mod poller;
pub mod prepared;
mod program;
#[cfg(target_arch = "wasm32")]
pub mod web;
pub mod worker;

/// Locks `mutex`, without ever waiting on the page's thread in the browser.
///
/// Natively and on a worker this is `Mutex::lock`. On the page's thread it
/// spins on `try_lock`, which is only fit for a lock the other side holds for
/// moments (a mixer pass, a counter): the alternative there is a trap.
///
/// # Errors
///
/// The lock is poisoned, as `Mutex::lock`.
pub fn lock<T>(mutex: &Mutex<T>) -> LockResult<MutexGuard<'_, T>> {
    #[cfg(target_arch = "wasm32")]
    if !web::on_worker() {
        return web::try_lock_spinning(mutex);
    }
    mutex.lock()
}

/// How many threads this crate has started in the process.
static THREADS_STARTED: AtomicUsize = AtomicUsize::new(0);

/// Records one thread started here.
fn note_thread_start() {
    THREADS_STARTED.fetch_add(1, Ordering::Relaxed);
}

/// How many threads [`Task`], [`par_map`], [`on_big_stack`] and [`Worker`] have started so far.
/// A claim that a stretch of play starts no thread is the same count before and after it.
#[must_use]
pub fn threads_started() -> usize {
    THREADS_STARTED.load(Ordering::Relaxed)
}

/// The stack of a thread that runs stack-hungry work: 16 MiB, twice the page's and the desktop
/// main thread's.
///
/// What needs it is a deep recursion nobody here wrote: `naga`'s WGSL parser compiling a big
/// shader, under a call chain that is already hundreds of kilobytes of frames
/// (`docs/tools/android.md`, "The stack"). The reservation is address space; pages are only
/// committed as the stack grows into them.
pub const BIG_STACK: usize = 16 << 20;

/// Gives the calling thread less of a busy processor than every other thread of the game, for work
/// nobody waits for. Linux and Android only: elsewhere the thread keeps its priority. It cannot be
/// raised again, so call it on a thread made for such work.
pub fn lower_priority() {
    // On Linux the call with no process named is about the calling thread alone.
    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        use rustix::process::{getpriority_process, setpriority_process};
        // From where the thread stands: a fixed value would raise one in a game started low.
        let lowered =
            getpriority_process(None).and_then(|now| setpriority_process(None, (now + 10).min(19)));
        if let Err(error) = lowered {
            log::debug!("a background thread keeps its priority: {error}");
        }
    }
}

/// Runs `job` on a new thread called `name` with a [`BIG_STACK`] stack, waits for it and returns
/// its result. A panic in `job` is raised again here.
///
/// For a caller that cannot choose its own stack: Android's `NativeActivity` runs `android_main`
/// on a 2 MiB thread `android-activity` spawns, and winit has to poll on that thread, so work that
/// needs more goes to a thread of ours instead. The thread holds a [`gpu_workers::Guard`] for its
/// whole life, because `job` touches the GPU. In the browser there is no second thread: `job`
/// runs in place.
///
/// # Errors
///
/// The thread could not be started; `job` has not run.
pub fn on_big_stack<R: Send>(
    name: &'static str,
    job: impl FnOnce() -> R + Send,
) -> std::io::Result<R> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = name;
        Ok(job())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let guard = gpu_workers::Guard::enter(name);
        let mark = frame::Mark::current();
        note_thread_start();
        std::thread::scope(|scope| {
            let worker = std::thread::Builder::new()
                .name(name.to_string())
                .stack_size(BIG_STACK)
                .spawn_scoped(scope, move || {
                    guard.hold_to_thread_end();
                    mark.apply();
                    job()
                })?;
            match worker.join() {
                Ok(result) => Ok(result),
                Err(panic) => std::panic::resume_unwind(panic),
            }
        })
    }
}

/// The closure behind a [`Task`], or behind one item of a [`par_map`],
/// panicked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Panicked;

/// `f` over every item, each on a thread of its own natively, waited for, with
/// the results in item order whatever order the threads finish in.
///
/// A panic in `f` is that item's [`Panicked`] and leaves the others' results
/// alone. In the browser a scoped thread is not available, and both callers'
/// work is already off the page's thread there, so the items run one after
/// another; a panic there traps, so every item that returns is `Ok`.
pub fn par_map<T: Sync, R: Send>(
    items: &[T],
    f: impl Fn(&T) -> R + Sync,
) -> Vec<Result<R, Panicked>> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let f = &f;
        let mark = frame::Mark::current();
        for _ in items {
            note_thread_start();
        }
        std::thread::scope(|scope| {
            let jobs: Vec<_> = items
                .iter()
                .map(|item| {
                    scope.spawn(move || {
                        mark.apply();
                        f(item)
                    })
                })
                .collect();
            jobs.into_iter()
                .map(|job| job.join().map_err(|_| Panicked))
                .collect()
        })
    }
    #[cfg(target_arch = "wasm32")]
    items.iter().map(|item| Ok(f(item))).collect()
}

/// One closure running on its own thread, polled for its result.
///
/// The shape `oag_raceplay`'s race load and `oag_sound`'s music fetch share:
/// start it, ask [`Task::is_finished`] once a frame, [`Task::join`] once it
/// is. A task whose thread would not start reads as finished, so a poller
/// never waits on it, and [`Task::join`] then returns `None` (the start
/// failure is logged where it happened).
#[derive(Debug)]
pub struct Task<T> {
    #[cfg(not(target_arch = "wasm32"))]
    backing: Backing<T>,
    #[cfg(target_arch = "wasm32")]
    slot: Option<std::sync::Arc<web::Slot<T>>>,
}

/// What a native [`Task`] waits on.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug)]
enum Backing<T> {
    /// A thread of its own that ends with the job.
    Thread(std::thread::JoinHandle<T>),
    /// A job on a [`Worker`], whose result lands in the parcel.
    Queued(Arc<Parcel<T>>),
    /// No thread was started, or the result was taken.
    Nothing,
}

/// The result of a job on a [`Worker`], and whether it is in.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug)]
struct Parcel<T> {
    result: Mutex<Option<Result<T, Panicked>>>,
    landed: Condvar,
    done: std::sync::atomic::AtomicBool,
}

#[cfg(not(target_arch = "wasm32"))]
impl<T> Parcel<T> {
    /// Puts the result in and wakes whoever waits for it.
    fn fill(&self, result: Result<T, Panicked>) {
        *self
            .result
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(result);
        self.done.store(true, Ordering::Release);
        self.landed.notify_all();
    }

    fn take(&self) -> Option<Result<T, Panicked>> {
        let mut held = self
            .result
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        while held.is_none() {
            held = self
                .landed
                .wait(held)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
        held.take()
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl<T> Task<T> {
    /// A task whose job a [`Worker`] runs, and the parcel the job fills.
    fn queued() -> (Self, Arc<Parcel<T>>) {
        let parcel = Arc::new(Parcel {
            result: Mutex::new(None),
            landed: Condvar::new(),
            done: std::sync::atomic::AtomicBool::new(false),
        });
        let task = Self {
            backing: Backing::Queued(Arc::clone(&parcel)),
        };
        (task, parcel)
    }

    /// The task of a job nothing could start: finished, with no result.
    fn never_started() -> Self {
        Self {
            backing: Backing::Nothing,
        }
    }
}

impl<T: Send + 'static> Task<T> {
    /// Starts `job` on a new thread named `name` (natively; a worker has no
    /// name).
    #[must_use]
    pub fn spawn(name: &str, job: impl FnOnce() -> T + Send + 'static) -> Self {
        Self::spawn_stacked(name, None, job)
    }

    /// [`Task::spawn`] with a [`BIG_STACK`] stack, for work whose frames do not fit Rust's
    /// default 2 MiB (a race load: `docs/architecture/workspace-layout.md`, "The race load's
    /// thread stack"). In the browser the worker's stack is what `web/worker.js` sets.
    #[must_use]
    pub fn spawn_big(name: &str, job: impl FnOnce() -> T + Send + 'static) -> Self {
        Self::spawn_stacked(name, Some(BIG_STACK), job)
    }

    fn spawn_stacked(
        name: &str,
        stack: Option<usize>,
        job: impl FnOnce() -> T + Send + 'static,
    ) -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut builder = std::thread::Builder::new().name(name.to_string());
            if let Some(stack) = stack {
                builder = builder.stack_size(stack);
            }
            let backing = match builder.spawn(job) {
                Ok(handle) => {
                    note_thread_start();
                    Backing::Thread(handle)
                }
                Err(why) => {
                    log::error!("{name}: could not start a thread: {why}");
                    Backing::Nothing
                }
            };
            Self { backing }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = stack;
            note_thread_start();
            let slot = std::sync::Arc::new(web::Slot::default());
            let spawned = web::spawn({
                let slot = std::sync::Arc::clone(&slot);
                move || slot.fill(job())
            });
            if let Err(why) = &spawned {
                log::error!("{name}: {why}");
            }
            Self {
                slot: spawned.ok().map(|()| slot),
            }
        }
    }
}

impl<T> Task<T> {
    /// Whether the closure has returned, or never started.
    #[must_use]
    pub fn is_finished(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        return match &self.backing {
            Backing::Thread(handle) => handle.is_finished(),
            Backing::Queued(parcel) => parcel.done.load(Ordering::Acquire),
            Backing::Nothing => true,
        };
        #[cfg(target_arch = "wasm32")]
        self.slot.as_ref().is_none_or(|slot| slot.is_done())
    }

    /// Takes the result, waiting for it natively if it is not in yet. A
    /// caller on the page's thread only calls this once [`Self::is_finished`]:
    /// in the browser an unfinished task returns `None` rather than wait, and
    /// keeps its result for a later call.
    ///
    /// `None` on a second call and for a task that never started.
    pub fn join(&mut self) -> Option<Result<T, Panicked>> {
        #[cfg(not(target_arch = "wasm32"))]
        return match std::mem::replace(&mut self.backing, Backing::Nothing) {
            Backing::Thread(handle) => Some(handle.join().map_err(|_| Panicked)),
            Backing::Queued(parcel) => parcel.take(),
            Backing::Nothing => None,
        };
        #[cfg(target_arch = "wasm32")]
        {
            if !self.is_finished() {
                return None;
            }
            self.slot.take().and_then(|slot| slot.take()).map(Ok)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_task_hands_back_its_value_once() {
        let mut task = Task::spawn("test-task", || 6 * 7);
        assert_eq!(task.join(), Some(Ok(42)));
        assert!(
            task.is_finished(),
            "a joined task has nothing left to wait for"
        );
        assert_eq!(task.join(), None);
    }

    #[test]
    fn a_panicking_task_is_reported_rather_than_resumed() {
        let mut task = Task::spawn("test-panic", || -> u32 { panic!("on purpose") });
        assert_eq!(task.join(), Some(Err(Panicked)));
    }

    #[test]
    fn a_map_keeps_item_order_and_runs_off_the_calling_thread() {
        let caller = std::thread::current().id();
        // The first item finishes last, so completion order is not item order.
        let results = par_map(&[30u64, 15, 0], |&millis| {
            std::thread::sleep(std::time::Duration::from_millis(millis));
            (millis, std::thread::current().id())
        });
        let (values, threads): (Vec<_>, Vec<_>) = results.into_iter().map(Result::unwrap).unzip();
        assert_eq!(values, vec![30, 15, 0]);
        assert!(threads.iter().all(|&id| id != caller));
    }

    #[test]
    fn a_panicking_item_is_reported_and_the_others_still_come_back() {
        let results = par_map(&[1u32, 2, 3], |&n| {
            assert!(n != 2, "on purpose");
            n * 10
        });
        assert_eq!(results, vec![Ok(10), Err(Panicked), Ok(30)]);
    }

    /// A call chain of `depth` frames of 64 KiB each.
    fn deep(depth: usize) -> usize {
        let mut frame = [0u8; 64 * 1024];
        frame[depth % frame.len()] = 1;
        std::hint::black_box(&mut frame);
        if depth == 0 {
            0
        } else {
            deep(depth - 1) + usize::from(frame[depth % frame.len()])
        }
    }

    #[test]
    fn the_big_stack_holds_what_a_two_mebibyte_thread_cannot() {
        // 100 frames of 64 KiB is 6.4 MiB: three times the stack `android-activity` gives
        // `android_main`. Run there directly it would overflow and abort the test binary.
        let small = std::thread::Builder::new()
            .stack_size(2 << 20)
            .spawn(|| on_big_stack("test-big-stack", || deep(100)).unwrap())
            .unwrap();
        assert_eq!(small.join().unwrap(), 100);
    }

    #[test]
    fn the_big_stack_is_at_least_sixteen_mebibytes() {
        const { assert!(BIG_STACK >= 16 << 20) };
    }

    #[test]
    fn the_job_runs_on_a_named_thread_and_a_panic_comes_back() {
        let name = on_big_stack("test-named", || {
            std::thread::current().name().map(str::to_owned)
        })
        .unwrap();
        assert_eq!(name.as_deref(), Some("test-named"));
        let panicked = std::panic::catch_unwind(|| {
            let _ = on_big_stack("test-big-panic", || -> u32 { panic!("on purpose") });
        });
        assert!(panicked.is_err());
    }

    #[test]
    fn lock_is_the_plain_lock_off_the_browser() {
        let mutex = Mutex::new(1);
        *lock(&mutex).unwrap() += 1;
        assert_eq!(*mutex.lock().unwrap(), 2);
    }

    /// The calling thread alone: the game's others keep theirs.
    #[test]
    #[cfg(target_os = "linux")]
    fn a_lowered_thread_is_the_only_one_lowered() {
        let nice = || rustix::process::getpriority_process(None).unwrap();
        let before = nice();
        let lowered = std::thread::spawn(move || {
            lower_priority();
            nice()
        })
        .join()
        .unwrap();
        assert_eq!(lowered, (before + 10).min(19));
        assert_eq!(nice(), before);
    }
}
