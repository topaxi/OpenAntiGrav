//! Being asked to stop: SIGTERM or SIGINT on Unix, Ctrl-C or Ctrl-Break on Windows.
//!
//! The lobby counts the asks. The first closes it and lets its races finish within the drain
//! limit; the second, or the limit, ends them (`docs/networking/online-lobby.md`, part 15).
//! A race child only swallows them: a signal sent to every process of a service (`systemd`'s
//! default) must not cut a race the lobby is waiting for, and the lobby ends its children
//! with a kill, or by closing their standard input.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;

use anyhow::{Context, Result};
use log::{info, warn};
use oag_net::online::server::Server;
use web_time::{Duration, Instant};

use crate::status_cmd::Writer;

/// What the drain limit allows beyond a race's own bounds. Chosen.
const MARGIN: Duration = Duration::from_secs(30);

/// The times this process was asked to stop.
#[derive(Debug)]
pub struct Asked(Arc<AtomicU32>);

impl Asked {
    fn times(&self) -> u32 {
        self.0.load(Ordering::Relaxed)
    }
}

/// Takes over the stop signals from here on: none of them ends the process any more.
///
/// # Errors
///
/// The system refused a handler.
pub fn watch() -> Result<Asked> {
    let count = Arc::new(AtomicU32::new(0));
    let seen = count.clone();
    let (ready, installed) = mpsc::channel();
    std::thread::Builder::new()
        .name("oag-signals".into())
        .spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build();
            match runtime {
                Ok(runtime) => runtime.block_on(listen(&seen, &ready)),
                Err(e) => {
                    let _ = ready.send(Err(e));
                }
            }
        })
        .context("starting the signal thread")?;
    installed
        .recv()
        .context("the signal thread stopped")?
        .context("watching for stop signals")?;
    Ok(Asked(count))
}

#[cfg(unix)]
async fn listen(count: &AtomicU32, ready: &mpsc::Sender<std::io::Result<()>>) {
    use tokio::signal::unix::{SignalKind, signal};
    let handlers = signal(SignalKind::terminate())
        .and_then(|term| Ok((term, signal(SignalKind::interrupt())?)));
    let (mut term, mut int) = match handlers {
        Ok(handlers) => handlers,
        Err(e) => {
            let _ = ready.send(Err(e));
            return;
        }
    };
    let _ = ready.send(Ok(()));
    loop {
        tokio::select! {
            Some(()) = term.recv() => {}
            Some(()) = int.recv() => {}
            else => return,
        }
        count.fetch_add(1, Ordering::Relaxed);
    }
}

#[cfg(windows)]
async fn listen(count: &AtomicU32, ready: &mpsc::Sender<std::io::Result<()>>) {
    use tokio::signal::windows::{ctrl_break, ctrl_c};
    let handlers = ctrl_c().and_then(|c| Ok((c, ctrl_break()?)));
    let (mut c, mut brk) = match handlers {
        Ok(handlers) => handlers,
        Err(e) => {
            let _ = ready.send(Err(e));
            return;
        }
    };
    let _ = ready.send(Ok(()));
    loop {
        tokio::select! {
            Some(()) = c.recv() => {}
            Some(()) = brk.recv() => {}
            else => return,
        }
        count.fetch_add(1, Ordering::Relaxed);
    }
}

/// The drain limit when none is given: the longest a race the lobby starts can still take,
/// loading, waiting for its people and then `max_ticks` at 60 a second.
#[must_use]
pub fn default_drain(load_timeout: Duration, join_timeout: Duration, max_ticks: u32) -> Duration {
    load_timeout + join_timeout + Duration::from_secs(u64::from(max_ticks / 60)) + MARGIN
}

/// Serves until asked to stop and done: every race finished (`true`), or cut by a second ask
/// or by `drain` running out (`false`).
pub fn serve(
    mut server: Server,
    asked: &Asked,
    drain: Duration,
    status: &mut Option<Writer>,
) -> bool {
    while asked.times() == 0 {
        step(&mut server, status);
    }
    server.begin_closing();
    let since = Instant::now();
    let mut waiting = server.racing_rooms();
    info!(
        "stopping: no new race starts; waiting up to {}s for {} race(s), rooms {waiting:?}; \
         ask again to stop at once",
        drain.as_secs(),
        waiting.len()
    );
    let cut = loop {
        let racing = server.racing_rooms();
        if racing.is_empty() {
            break None;
        }
        if asked.times() > 1 {
            break Some("asked again".to_string());
        }
        if since.elapsed() >= drain {
            break Some(format!("the drain limit of {}s passed", drain.as_secs()));
        }
        if racing != waiting {
            info!("stopping: still waiting for rooms {racing:?}");
            waiting = racing;
        }
        step(&mut server, status);
    };
    match &cut {
        Some(why) => warn!(
            "stopping now ({why}): ending the race(s) of rooms {:?}",
            server.racing_rooms()
        ),
        None => info!("stopping: no race is running, exiting"),
    }
    if let Some(status) = status {
        status.stopped(&server);
    }
    server.finish();
    cut.is_none()
}

fn step(server: &mut Server, status: &mut Option<Writer>) {
    server.poll();
    if let Some(status) = status {
        status.poll(server);
    }
    std::thread::sleep(std::time::Duration::from_millis(5));
}
