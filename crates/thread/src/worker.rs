//! A thread started once, for the jobs that come in the middle of a race at a moment nobody chose:
//! the free of a song that ended, the decode of the one after it.
//!
//! Starting a thread is code that runs once in minutes, and a page of it the kernel no longer holds
//! is read from a drive that may be asleep (`docs/architecture/disk-wake.md`). A job sent
//! to [`background`] costs the sender a channel send. The worker runs its jobs one at a time in
//! the order they were sent, so what goes here is work that may wait behind another job, never a
//! job that waits for another one on the same worker.
//!
//! The worker also keeps one beat: a closure it calls every so often between jobs, set from any
//! thread ([`Worker::set_beat`]). A job that runs longer than the beat's period delays the next
//! beat until it returns.
//!
//! In the browser a worker costs more than a job, so [`Worker::run`] starts one per job as
//! [`Task::spawn`] does, [`Worker::detach`] runs the job where it is called and a beat never runs.

use crate::Task;
#[cfg(not(target_arch = "wasm32"))]
use crate::{Panicked, note_thread_start};
use std::sync::OnceLock;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::Duration;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;

#[cfg(not(target_arch = "wasm32"))]
type Job = Box<dyn FnOnce() + Send + 'static>;
#[cfg(not(target_arch = "wasm32"))]
type BeatWork = Box<dyn FnMut() + Send + 'static>;

/// What the worker's thread is sent.
#[cfg(not(target_arch = "wasm32"))]
enum Message {
    Job(Job),
    /// The new beat, or none.
    Beat(Option<(Duration, BeatWork)>),
}

/// The beat the worker is keeping.
#[cfg(not(target_arch = "wasm32"))]
struct Beat {
    every: Duration,
    work: BeatWork,
    due: Instant,
}

/// One thread that runs the jobs sent to it, one after another.
#[derive(Debug)]
pub struct Worker {
    #[cfg(not(target_arch = "wasm32"))]
    jobs: Option<Sender<Message>>,
}

impl Worker {
    /// Starts the thread, called `name`. A thread that would not start leaves a worker that takes
    /// no job: [`Self::run`] answers a task that never started and [`Self::detach`] runs its job in
    /// place.
    #[must_use]
    pub fn start(name: &str) -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let (jobs, queue) = mpsc::channel::<Message>();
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
            let queued = self.send(Message::Job(Box::new(move || {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
                parcel.fill(result.map_err(|_| Panicked));
            })));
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
        if let Err(Message::Job(job)) = self.send(Message::Job(Box::new(job))) {
            job();
        }
        #[cfg(target_arch = "wasm32")]
        job();
    }

    /// Has `work` called every `every` from now on, the first time at once, in place of any beat
    /// the worker kept before; `None` ends the beat. A worker that cannot take it keeps no beat.
    pub fn set_beat(&self, beat: Option<(Duration, impl FnMut() + Send + 'static)>) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let beat = beat.map(|(every, work)| (every, Box::new(work) as BeatWork));
            let _ = self.send(Message::Beat(beat));
        }
        #[cfg(target_arch = "wasm32")]
        let _ = beat;
    }

    /// The message back, when the thread is gone.
    #[cfg(not(target_arch = "wasm32"))]
    fn send(&self, message: Message) -> Result<(), Message> {
        match &self.jobs {
            Some(jobs) => jobs
                .send(message)
                .map_err(|mpsc::SendError(message)| message),
            None => Err(message),
        }
    }
}

/// The worker's thread: jobs in the order sent, and the beat whenever it is due and no job is
/// running.
#[cfg(not(target_arch = "wasm32"))]
fn serve(queue: &mpsc::Receiver<Message>) {
    let mut beat: Option<Beat> = None;
    loop {
        let received = match &beat {
            Some(beat) => queue.recv_timeout(beat.due.saturating_duration_since(Instant::now())),
            None => queue.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match received {
            Ok(Message::Job(job)) => {
                // A job reports its own panic (`Worker::run`) or has none to report; either way the
                // thread goes on to the next.
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
            }
            Ok(Message::Beat(new)) => {
                beat = new.map(|(every, work)| Beat {
                    every,
                    work,
                    due: Instant::now(),
                });
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        if let Some(beat) = &mut beat
            && Instant::now() >= beat.due
        {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(&mut beat.work));
            beat.due = Instant::now() + beat.every;
        }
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
    fn a_beat_is_called_at_once_and_then_every_period_until_it_is_ended() {
        let worker = Worker::start("test-worker");
        let (beats, landed) = mpsc::channel();
        let every = Duration::from_millis(20);
        worker.set_beat(Some((every, move || beats.send(Instant::now()).unwrap())));
        let first = landed
            .recv_timeout(Duration::from_secs(10))
            .expect("the first beat");
        let second = landed
            .recv_timeout(Duration::from_secs(10))
            .expect("the second beat");
        assert!(second.duration_since(first) >= every, "a period apart");
        worker.set_beat(None::<(Duration, fn())>);
        // The worker answers a job after the message that ended the beat, so no beat is pending.
        let mut task = worker.run(|| 1);
        assert_eq!(task.join(), Some(Ok(1)));
        while landed.try_recv().is_ok() {}
        std::thread::sleep(every * 5);
        assert!(landed.try_recv().is_err(), "an ended beat is not called");
    }

    #[test]
    fn jobs_run_between_beats_and_a_new_beat_replaces_the_old() {
        let worker = Worker::start("test-worker");
        let (old, old_beats) = mpsc::channel();
        let (new, new_beats) = mpsc::channel();
        worker.set_beat(Some((Duration::from_millis(5), move || {
            let _ = old.send(());
        })));
        old_beats
            .recv_timeout(Duration::from_secs(10))
            .expect("the old beat");
        worker.set_beat(Some((Duration::from_millis(5), move || {
            let _ = new.send(());
        })));
        let mut task = worker.run(|| "between");
        assert_eq!(task.join(), Some(Ok("between")));
        new_beats
            .recv_timeout(Duration::from_secs(10))
            .expect("the new beat");
        while old_beats.try_recv().is_ok() {}
        std::thread::sleep(Duration::from_millis(100));
        assert!(
            old_beats.try_recv().is_err(),
            "the old beat went with its replacement"
        );
    }

    #[test]
    fn a_beat_that_panics_does_not_end_the_worker() {
        let worker = Worker::start("test-worker");
        worker.set_beat(Some((Duration::from_millis(5), || panic!("on purpose"))));
        let mut task = worker.run(|| 3);
        assert_eq!(task.join(), Some(Ok(3)));
    }

    #[test]
    fn the_background_worker_is_one_thread_for_the_process() {
        let first = std::ptr::from_ref(background());
        let second = std::ptr::from_ref(background());
        assert_eq!(first, second);
    }
}
