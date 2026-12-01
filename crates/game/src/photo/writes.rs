//! Photos being encoded and written off the frame's thread: a 4K frame takes longer than a
//! frame to compress (`docs/formats/shot-png.md`, "Compression"). Dropping [`Writes`] waits for
//! every one, so quitting right after a shot loses nothing.

use std::path::{Path, PathBuf};
use std::time::Duration;

use log::{debug, warn};

/// The writes under way.
#[derive(Debug, Default)]
pub struct Writes(Vec<Write>);

#[derive(Debug)]
struct Write {
    path: PathBuf,
    started: web_time::Instant,
    task: oag_thread::Task<anyhow::Result<()>>,
}

/// A write that has ended.
#[derive(Debug)]
pub struct Written {
    path: PathBuf,
    took: Duration,
    result: anyhow::Result<()>,
}

impl Writes {
    /// Runs `job` for the file at `path` on a thread of its own.
    pub fn start(
        &mut self,
        path: PathBuf,
        job: impl FnOnce(&Path) -> anyhow::Result<()> + Send + 'static,
    ) {
        let started = web_time::Instant::now();
        let target = path.clone();
        let task = oag_thread::Task::spawn("photo-write", move || job(&target));
        self.0.push(Write {
            path,
            started,
            task,
        });
    }

    /// Whether `path` is being written: its file may not be there yet, so the name is taken.
    #[must_use]
    pub fn holds(&self, path: &Path) -> bool {
        self.0.iter().any(|write| write.path == path)
    }

    /// The writes that have ended, without waiting for any.
    pub fn finished(&mut self) -> Vec<Written> {
        let (ended, under_way) = std::mem::take(&mut self.0)
            .into_iter()
            .partition::<Vec<_>, _>(|write| write.task.is_finished());
        self.0 = under_way;
        ended.into_iter().map(Write::end).collect()
    }

    /// Every write, waited for.
    pub fn wait(&mut self) -> Vec<Written> {
        std::mem::take(&mut self.0)
            .into_iter()
            .map(Write::end)
            .collect()
    }
}

impl Drop for Writes {
    fn drop(&mut self) {
        for written in self.wait() {
            written.report();
        }
    }
}

impl Write {
    fn end(mut self) -> Written {
        let result = match self.task.join() {
            Some(Ok(result)) => result,
            Some(Err(_)) => Err(anyhow::anyhow!("the writing thread panicked")),
            None => Err(anyhow::anyhow!("the writing thread did not start")),
        };
        Written {
            path: self.path,
            took: self.started.elapsed(),
            result,
        }
    }
}

impl Written {
    /// Logs how it ended, hands a finished file on ([`super::saved_word`]), and returns the id
    /// of the word to say.
    pub fn report(self) -> &'static str {
        match self.result {
            Ok(()) => {
                debug!(
                    "photo mode: saved {} ({:?} off the frame)",
                    self.path.display(),
                    self.took
                );
                super::saved_word(&self.path)
            }
            Err(why) => {
                warn!("photo mode: cannot save {}: {why:#}", self.path.display());
                super::strings::FAILED
            }
        }
    }
}
