//! Start on a worker, poll, take or fall back: the one shape of "prepare before it is shown".
//!
//! A screen or a frame that needs something slow (a disc open, a decode, a GPU build) starts it
//! early with [`Prepared::spawn`], asks [`Prepared::is_ready`] without waiting on later frames,
//! and takes the result when it needs it, naming at that point what to do if the worker has
//! none to give ([`Prepared::take_or_else`]). A worker's panic is logged here, once, under the
//! job's name. Work that nobody takes (a detached write), a join that a load owns, and network
//! state machines are other shapes: use [`Task`] for those.
//!
//! Dropping a `Prepared` detaches its worker, as dropping a [`Task`] does; whoever must not
//! leave one running takes it first.

use std::time::Duration;

use crate::{Panicked, Task, gpu_workers};

/// A value being made on a worker, or already made.
#[derive(Debug)]
pub struct Prepared<T> {
    name: &'static str,
    state: State<T>,
}

#[derive(Debug)]
enum State<T> {
    Running(Task<T>),
    /// Made in place, or `None` once taken. Boxed: a `T` can be kilobytes, and a running
    /// worker should not carry room for it.
    Ready(Option<Box<T>>),
}

impl<T: Send + 'static> Prepared<T> {
    /// Starts `job` on a worker called `name`. `job` must not touch the GPU: see
    /// [`Self::spawn_gpu`].
    #[must_use]
    pub fn spawn(name: &'static str, job: impl FnOnce() -> T + Send + 'static) -> Self {
        Self {
            name,
            state: State::Running(Task::spawn(name, job)),
        }
    }

    /// [`Self::spawn`] for a job that holds GPU handles: the worker is registered with
    /// [`gpu_workers`] until its thread ends, result included, so the process waits for it on
    /// the way out.
    #[must_use]
    pub fn spawn_gpu(name: &'static str, job: impl FnOnce() -> T + Send + 'static) -> Self {
        let guard = gpu_workers::Guard::enter(name);
        Self::spawn(name, move || {
            guard.hold_to_thread_end();
            job()
        })
    }
}

impl<T> Prepared<T> {
    /// A value the caller made in place, for the targets and cases with no worker: it is ready at
    /// once. `T` need not be `Send`.
    #[must_use]
    pub fn ready(name: &'static str, value: T) -> Self {
        Self {
            name,
            state: State::Ready(Some(Box::new(value))),
        }
    }

    /// Whether [`Self::take`] would not wait. Never blocks. Also true of a worker that never
    /// started and of a value already taken.
    #[must_use]
    pub fn is_ready(&self) -> bool {
        match &self.state {
            State::Running(task) => task.is_finished(),
            State::Ready(_) => true,
        }
    }

    /// Waits at most `most` for the worker and says whether it is ready: for a frame that would
    /// rather wait a moment than show nothing. In the browser the page's thread may not wait, so
    /// this answers at once.
    #[must_use]
    pub fn wait_within(&self, most: Duration) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let started = std::time::Instant::now();
            while !self.is_ready() {
                if started.elapsed() >= most {
                    return false;
                }
                std::thread::sleep(Duration::from_micros(250));
            }
            true
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = most;
            self.is_ready()
        }
    }

    /// The value, waiting for it natively if it is not in yet. `None` when there is none to give:
    /// the worker panicked (logged here) or never started (logged by [`Task::spawn`]), or the value
    /// was taken before. In the browser an unfinished worker gives `None` and keeps its value,
    /// so ask [`Self::is_ready`] first there.
    pub fn take(&mut self) -> Option<T> {
        match &mut self.state {
            State::Running(task) => match task.join()? {
                Ok(value) => Some(value),
                Err(Panicked) => {
                    log::warn!("{}: the worker panicked", self.name);
                    None
                }
            },
            State::Ready(value) => value.take().map(|value| *value),
        }
    }

    /// [`Self::take`], with `fallback` making the value on this thread when the worker has none.
    pub fn take_or_else(mut self, fallback: impl FnOnce() -> T) -> T {
        self.take().unwrap_or_else(fallback)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_prepared_value_is_taken_once_and_the_fallback_stays_unused() {
        let mut prepared = Prepared::spawn("test-prepared", || 6 * 7);
        assert_eq!(prepared.take(), Some(42));
        assert!(prepared.is_ready());
        assert_eq!(prepared.take(), None);

        let prepared = Prepared::spawn("test-prepared", || 1);
        assert_eq!(prepared.take_or_else(|| panic!("no fallback wanted")), 1);
    }

    #[test]
    fn a_panicked_worker_falls_back_on_the_taking_thread() {
        let caller = std::thread::current().id();
        let prepared = Prepared::spawn("test-panic", || -> u32 { panic!("on purpose") });
        let value = prepared.take_or_else(|| {
            assert_eq!(std::thread::current().id(), caller);
            7
        });
        assert_eq!(value, 7);
    }

    #[test]
    fn a_bounded_wait_gives_up_on_a_slow_worker_and_sees_it_finish() {
        let (release, held) = std::sync::mpsc::channel::<()>();
        let mut prepared = Prepared::spawn("test-slow", move || held.recv().is_ok());
        assert!(!prepared.is_ready(), "nobody has released it");
        assert!(!prepared.wait_within(Duration::from_millis(5)));
        release.send(()).expect("the worker is waiting");
        assert!(prepared.wait_within(Duration::from_secs(30)));
        assert_eq!(prepared.take(), Some(true));
    }

    /// A value made in place need not be `Send`.
    #[test]
    fn a_value_made_in_place_is_ready_at_once() {
        let mut prepared = Prepared::ready("test-ready", std::rc::Rc::new(3));
        assert!(prepared.is_ready());
        assert_eq!(prepared.take().as_deref(), Some(&3));
        assert_eq!(prepared.take(), None);
    }

    #[test]
    fn a_gpu_job_is_registered_until_its_thread_has_ended() {
        let (running, started) = std::sync::mpsc::channel();
        let (release, held) = std::sync::mpsc::channel::<()>();
        let mut prepared = Prepared::spawn_gpu("test-gpu-prepare", move || {
            running.send(()).expect("the test is listening");
            held.recv().is_ok()
        });
        started.recv().expect("the job runs");
        assert!(gpu_workers::live().contains(&"test-gpu-prepare"));
        release.send(()).expect("the worker is waiting");
        assert_eq!(prepared.take(), Some(true));
        assert!(!gpu_workers::live().contains(&"test-gpu-prepare"));
    }
}
