//! A thread started once, for the jobs that come in the middle of a race at a moment nobody chose:
//! the free of a song that ended, the decode of the one after it.
//!
//! Starting a thread is code that runs once in minutes, and a page of it the kernel no longer holds
//! is read from the drive while the frame waits. A job sent to [`background`] costs the sender a
//! channel send. The worker runs its jobs one at a time in the order they were sent, so what goes
//! here is work that may wait behind another job, never a job that waits for another one on the
//! same worker.
//!
//! In the browser a worker costs more than a job, so [`Worker::run`] starts one per job as
//! [`Task::spawn`] does and [`Worker::detach`] runs the job where it is called.

use crate::Task;
#[cfg(not(target_arch = "wasm32"))]
use crate::{Panicked, note_thread_start};
use std::sync::OnceLock;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::mpsc::{self, Sender};

#[cfg(not(target_arch = "wasm32"))]
type Job = Box<dyn FnOnce() + Send + 'static>;

/// One thread that runs the jobs sent to it, one after another.
#[derive(Debug)]
pub struct Worker {
    #[cfg(not(target_arch = "wasm32"))]
    jobs: Option<Sender<Job>>,
}

impl Worker {
    /// Starts the thread, called `name`. A thread that would not start leaves a worker that takes
    /// no job: [`Self::run`] answers a task that never started and [`Self::detach`] runs its job in
    /// place.
    #[must_use]
    pub fn start(name: &str) -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let (jobs, queue) = mpsc::channel::<Job>();
            let started = std::thread::Builder::new()
                .name(name.to_string())
                .spawn(move || serve(&queue));
            match started {
                Ok(_) => {
                    note_thread_start();
                    Self { jobs: Some(jobs) }
                }
                Err(why) => {
                    log::error!("{name}: could not start a thread: {why}");
                    Self { jobs: None }
                }
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = name;
            Self {}
        }
    }

    /// Runs `job` on the worker, polled for its result as a [`Task`] is. A panic in `job` is the
    /// task's [`Panicked`].
    #[must_use]
    pub fn run<T: Send + 'static>(&self, job: impl FnOnce() -> T + Send + 'static) -> Task<T> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let (task, parcel) = Task::queued();
            let queued = self.send(Box::new(move || {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
                parcel.fill(result.map_err(|_| Panicked));
            }));
            match queued {
                Ok(()) => task,
                Err(_) => Task::never_started(),
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            Task::spawn("oag-background", job)
        }
    }

    /// Runs `job` on the worker and does not wait for it. A worker that cannot take it runs it
    /// here, so the job always runs.
    pub fn detach(&self, job: impl FnOnce() + Send + 'static) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Err(job) = self.send(Box::new(job)) {
            job();
        }
        #[cfg(target_arch = "wasm32")]
        job();
    }

    /// The job back, when the thread is gone.
    #[cfg(not(target_arch = "wasm32"))]
    fn send(&self, job: Job) -> Result<(), Job> {
        match &self.jobs {
            Some(jobs) => jobs.send(job).map_err(|mpsc::SendError(job)| job),
            None => Err(job),
        }
    }
}

/// The worker's thread: jobs in the order sent.
#[cfg(not(target_arch = "wasm32"))]
fn serve(queue: &mpsc::Receiver<Job>) {
    for job in queue {
        // A job reports its own panic (`Worker::run`) or has none to report; either way the
        // thread goes on to the next.
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
    }
}

/// The process's worker for the jobs a race meets in the middle of it. Started by the first call,
/// which is the race's load (`oag_sound::Audio::start_race_music`).
#[must_use]
pub fn background() -> &'static Worker {
    static BACKGROUND: OnceLock<Worker> = OnceLock::new();
    BACKGROUND.get_or_init(|| Worker::start("oag-background"))
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::{Panicked, threads_started};
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn jobs_run_one_after_another_on_one_thread_that_is_not_the_caller() {
        let worker = Worker::start("test-worker");
        let started = threads_started();
        let caller = std::thread::current().id();
        let mut tasks: Vec<_> = (0..20u32)
            .map(|n| worker.run(move || (n, std::thread::current().id())))
            .collect();
        let ran: Vec<_> = tasks
            .iter_mut()
            .map(|task| task.join().expect("a job ran").expect("without a panic"))
            .collect();
        let order: Vec<u32> = ran.iter().map(|&(n, _)| n).collect();
        assert_eq!(order, (0..20).collect::<Vec<_>>(), "in the order sent");
        assert!(ran.iter().all(|&(_, on)| on == ran[0].1 && on != caller));
        assert_eq!(
            threads_started(),
            started,
            "twenty jobs started no thread of their own"
        );
    }

    #[test]
    fn a_job_that_panics_is_reported_and_the_worker_goes_on() {
        let worker = Worker::start("test-worker");
        let mut failed = worker.run(|| -> u32 { panic!("on purpose") });
        assert_eq!(failed.join(), Some(Err(Panicked)));
        let mut after = worker.run(|| 7);
        assert_eq!(after.join(), Some(Ok(7)));
    }

    #[test]
    fn a_task_on_the_worker_is_unfinished_until_its_job_returns() {
        let worker = Worker::start("test-worker");
        let (release, wait) = mpsc::channel::<()>();
        let mut task = worker.run(move || wait.recv().is_ok());
        assert!(!task.is_finished());
        release.send(()).unwrap();
        assert_eq!(task.join(), Some(Ok(true)));
        assert!(task.is_finished());
        assert_eq!(task.join(), None, "the result comes once");
    }

    #[test]
    fn a_detached_job_runs_without_a_thread_of_its_own() {
        let worker = Worker::start("test-worker");
        let started = threads_started();
        let (done, landed) = mpsc::channel();
        let caller = std::thread::current().id();
        worker.detach(move || done.send(std::thread::current().id()).unwrap());
        let on = landed
            .recv_timeout(Duration::from_secs(10))
            .expect("it ran");
        assert_ne!(on, caller);
        assert_eq!(threads_started(), started);
    }

    #[test]
    fn a_worker_that_never_started_runs_a_detached_job_where_it_is_called() {
        let worker = Worker { jobs: None };
        let caller = std::thread::current().id();
        let (done, landed) = mpsc::channel();
        worker.detach(move || done.send(std::thread::current().id()).unwrap());
        assert_eq!(landed.try_recv().expect("already ran"), caller);
        let mut task = worker.run(|| 1);
        assert!(
            task.is_finished(),
            "nothing waits on a job that was refused"
        );
        assert_eq!(task.join(), None);
    }

    #[test]
    fn the_background_worker_is_one_thread_for_the_process() {
        let first = std::ptr::from_ref(background());
        let second = std::ptr::from_ref(background());
        assert_eq!(first, second);
    }
}
