//! The status file: the lobby's writer (`lobby --status-out FILE`) and the reader,
//! `oag-server status FILE` (`docs/networking/self-hosting.md`, "Is it running?").

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use log::warn;
use oag_net::online::server::Server;
use oag_net::online::status::{State, Status};
use web_time::{Duration, Instant};

/// The lobby runs (taking races, or closing).
const RUNNING: i32 = 0;
/// The lobby does not run: it stopped, or its file is stale.
const NOT_RUNNING: i32 = 1;
/// The file cannot be read as a status file.
const UNREADABLE: i32 = 2;

#[derive(clap::Args, Debug)]
pub struct Args {
    /// The file `oag-server lobby --status-out` writes.
    file: PathBuf,
    /// Print the file itself instead of the lines.
    #[arg(long)]
    json: bool,
}

/// Prints what `args.file` says and ends the process: exit code 0 when the lobby runs (or is
/// closing), 1 when it stopped or has not written for too long, 2 when the file is missing,
/// unreadable or of another format.
pub fn run(args: &Args) -> ! {
    let code = report(args);
    std::process::exit(code);
}

fn report(args: &Args) -> i32 {
    let file = args.file.display();
    let text = match std::fs::read_to_string(&args.file) {
        Ok(text) => text,
        Err(e) => {
            eprintln!("not running: {file} cannot be read: {e}");
            return UNREADABLE;
        }
    };
    let status = match Status::from_json(&text) {
        Ok(status) => status,
        Err(why) => {
            eprintln!("not running: {file}: {why}");
            return UNREADABLE;
        }
    };
    let now = SystemTime::now();
    if args.json {
        print!("{text}");
    } else {
        print!("{}", lines(&status, now));
    }
    if status.stale(now) {
        eprintln!(
            "not running: {file} has not been written since {}",
            status.written
        );
        NOT_RUNNING
    } else if status.state == State::Stopped {
        NOT_RUNNING
    } else {
        RUNNING
    }
}

/// The few lines a person reads.
fn lines(status: &Status, now: SystemTime) -> String {
    let state = if status.stale(now) {
        "not running (the status file is stale)"
    } else {
        match status.state {
            State::Running => "running",
            State::Closing => "closing: no new race starts",
            State::Stopped => "stopped",
        }
    };
    let mut out = format!("lobby: {state}\nversion: {}\n", status.version);
    out.push_str(&format!(
        "up: {} (as of {})\n",
        long(status.uptime_seconds),
        status.written
    ));
    out.push_str(&format!(
        "people: {}, rooms: {}, races: {} ({} on players' machines)\n",
        status.people, status.rooms, status.races, status.player_hosted_races
    ));
    for slot in &status.slots {
        match (&slot.title, slot.for_seconds) {
            (Some(title), Some(for_seconds)) => out.push_str(&format!(
                "race slot {}: {title}, {}\n",
                slot.slot,
                long(for_seconds)
            )),
            _ => out.push_str(&format!("race slot {}: free\n", slot.slot)),
        }
    }
    match &status.certificate_ends {
        Some(ends) => out.push_str(&format!("certificate ends: {ends}\n")),
        None => out.push_str("certificate ends: unknown\n"),
    }
    out
}

/// A span as `2d 3h`, `4h 5m` or `6m 7s`.
fn long(seconds: u64) -> String {
    let (days, hours, minutes) = (seconds / 86_400, seconds / 3600 % 24, seconds / 60 % 60);
    match (days, hours) {
        (0, 0) => format!("{minutes}m {}s", seconds % 60),
        (0, _) => format!("{hours}h {minutes}m"),
        _ => format!("{days}d {hours}h"),
    }
}

/// The lobby's side: the file, and what was last put in it.
pub struct Writer {
    path: PathBuf,
    every: Duration,
    written: Option<(Instant, Status)>,
    /// A write failed and was warned about; quiet until one works again.
    failing: bool,
}

impl Writer {
    pub fn new(path: PathBuf, every: Duration) -> Self {
        Self {
            path,
            every,
            written: None,
            failing: false,
        }
    }

    /// Writes when something changed or `every` has passed.
    pub fn poll(&mut self, server: &Server) {
        let status = server.status(self.every);
        let due = self
            .written
            .as_ref()
            .is_none_or(|(at, last)| at.elapsed() >= self.every || status.changed_from(last));
        if due {
            self.write(status);
        }
    }

    /// The last write: the lobby is stopping in order.
    pub fn stopped(&mut self, server: &Server) {
        let mut status = server.status(self.every);
        status.state = State::Stopped;
        status.people = 0;
        status.rooms = 0;
        status.races = 0;
        status.player_hosted_races = 0;
        for slot in &mut status.slots {
            (slot.racing, slot.title, slot.for_seconds) = (false, None, None);
        }
        self.write(status);
    }

    /// A failure is warned about once and never stops the lobby.
    fn write(&mut self, status: Status) {
        match oag_io::write(&self.path, status.to_json()) {
            Ok(()) => self.failing = false,
            Err(e) => {
                if !self.failing {
                    warn_unwritten(&self.path, &e);
                }
                self.failing = true;
            }
        }
        // Kept after a failure too, so the next try waits its turn.
        self.written = Some((Instant::now(), status));
    }
}

fn warn_unwritten(path: &Path, why: &std::io::Error) {
    warn!(
        "the status file {} cannot be written: {why}; the lobby goes on without it",
        path.display()
    );
}
