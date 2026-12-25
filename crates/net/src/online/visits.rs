//! What a lobby counts each UTC day, and the file that keeps it
//! (`docs/networking/self-hosting.md`, "Visitors per day").
//!
//! **Numbers and dates only**: nothing here is given a name, address, key or client id.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use oag_log::path::{Env, Os};
use serde::{Deserialize, Serialize};

/// The version of the file's layout; a file of another is set aside.
pub const FORMAT: u32 = 1;

/// The days the file keeps, the current one included. Chosen: a month.
pub const KEEP: usize = 31;

/// The least time between two writes of a changed file, so a peer reconnecting in a loop
/// does not cost a flush to disk each time. Chosen.
pub const WRITE_EVERY: Duration = Duration::from_secs(5);

/// The default file name, beside the logs' directory.
pub const FILE_NAME: &str = "lobby-visits.json";

/// One UTC day's totals.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Day {
    /// `YYYY-MM-DD`, UTC.
    pub day: String,
    /// People the lobby welcomed as new; the same person again counts again.
    pub connections: u64,
    /// The most people connected at once.
    pub peak_people: u64,
    /// Rooms made, server-run and player-hosted.
    pub rooms_opened: u64,
    /// Rooms that closed without ever having had a race come up.
    pub rooms_closed_without_race: u64,
    /// Races that came up and were handed to their people.
    pub races_started: u64,
    /// Races that ended with a result board.
    pub races_finished: u64,
    /// Those of `races_started` a player's machine ran.
    pub player_hosted_races: u64,
}

impl Day {
    /// The log line of this day.
    #[must_use]
    pub fn line(&self) -> String {
        format!(
            "day {}: connections={} peak_people={} rooms_opened={} rooms_closed_without_race={} \
             races_started={} races_finished={} player_hosted_races={}",
            self.day,
            self.connections,
            self.peak_people,
            self.rooms_opened,
            self.rooms_closed_without_race,
            self.races_started,
            self.races_finished,
            self.player_hosted_races,
        )
    }
}

#[derive(Serialize, Deserialize)]
struct File {
    format: u32,
    /// Oldest first.
    days: Vec<Day>,
}

/// Where a lobby keeps the counts when not told: beside the logs' directory
/// (`$XDG_STATE_HOME/oag/lobby-visits.json` on Linux). `None` when the platform names no
/// home.
#[must_use]
pub fn default_file(os: Os, env: &Env) -> Option<PathBuf> {
    let log = oag_log::path::default_path(os, env, "lobby")?;
    let logs = log.parent()?;
    let state = logs.parent().filter(|_| logs.ends_with("logs"));
    Some(state.unwrap_or(logs).join(FILE_NAME))
}

/// Reads the wall clock.
pub type Clock = Box<dyn Fn() -> SystemTime + Send>;

/// The counts of a running lobby, kept in memory and, with a path, in a file.
pub struct Visits {
    days: Vec<Day>,
    /// Which of `days` is being counted into.
    today: Option<usize>,
    path: Option<PathBuf>,
    clock: Clock,
    dirty: bool,
    written: Option<SystemTime>,
    /// A write failed and was warned about; quiet until one works again.
    failing: bool,
}

impl Default for Visits {
    /// Counted in memory only.
    fn default() -> Self {
        Self {
            days: Vec::new(),
            today: None,
            path: None,
            clock: Box::new(SystemTime::now),
            dirty: false,
            written: None,
            failing: false,
        }
    }
}

impl Visits {
    /// The counts kept in `path`, read back from it. Never fails: a missing file starts
    /// empty, a damaged one is set aside as `<name>.damaged`, and one that cannot be read
    /// at all is left alone and nothing is written.
    #[must_use]
    pub fn open(path: PathBuf) -> Self {
        let mut visits = Self::default();
        match std::fs::read(&path) {
            Ok(bytes) => match read(&bytes) {
                Ok(days) => visits.days = days,
                Err(why) => {
                    if !set_aside(&path, &why) {
                        return visits;
                    }
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                log::warn!(
                    "lobby: the visit counts {} cannot be read: {e}; counting in memory only",
                    path.display()
                );
                return visits;
            }
        }
        visits.path = Some(path);
        visits
    }

    /// Reads the time from `clock` instead of the system's.
    #[must_use]
    pub fn with_clock(mut self, clock: Clock) -> Self {
        self.clock = clock;
        self
    }

    /// The days counted, oldest first.
    #[must_use]
    pub fn days(&self) -> &[Day] {
        &self.days
    }

    /// The day being counted into.
    #[must_use]
    pub fn today(&self) -> Option<&Day> {
        self.today.map(|at| &self.days[at])
    }

    /// One pass of the lobby with `people` connected: turns the day over and writes a
    /// changed file when it is due.
    pub fn poll(&mut self, people: usize) {
        let now = (self.clock)();
        self.turn_to(now, people);
        let due = self.written.is_none_or(|at| {
            now.duration_since(at)
                .map_or(true, |since| since >= WRITE_EVERY)
        });
        if self.dirty && due {
            self.save(now);
        }
    }

    /// The lobby is stopping: the running day's line, and a last write.
    pub fn stop(&mut self) {
        let now = (self.clock)();
        if let Some(day) = self.today() {
            log::info!("lobby: stopping, so far on {}", day.line());
            self.save(now);
        }
    }

    /// A new person was welcomed, with `people` connected counting them.
    pub(crate) fn connection(&mut self, people: usize) {
        self.count(|day| {
            day.connections += 1;
            day.peak_people = day.peak_people.max(people as u64);
        });
    }

    pub(crate) fn rooms(&mut self, opened: u64, closed_without_race: u64) {
        if opened == 0 && closed_without_race == 0 {
            return;
        }
        self.count(|day| {
            day.rooms_opened += opened;
            day.rooms_closed_without_race += closed_without_race;
        });
    }

    pub(crate) fn race_started(&mut self, player_hosted: bool) {
        self.count(|day| {
            day.races_started += 1;
            day.player_hosted_races += u64::from(player_hosted);
        });
    }

    pub(crate) fn race_finished(&mut self) {
        self.count(|day| day.races_finished += 1);
    }

    /// Counts into the day of the latest [`Self::poll`].
    fn count(&mut self, add: impl FnOnce(&mut Day)) {
        if self.today.is_none() {
            let now = (self.clock)();
            self.turn_to(now, 0);
        }
        if let Some(at) = self.today {
            add(&mut self.days[at]);
            self.dirty = true;
        }
    }

    /// Makes the day of `now` the one counted into, adding it if it is new.
    fn turn_to(&mut self, now: SystemTime, people: usize) {
        let stamp = oag_log::stamp::format(now);
        let date = &stamp[..10];
        if self.today().is_some_and(|day| day.day == date) {
            return;
        }
        if let Some(day) = self.today() {
            log::info!("lobby: {}", day.line());
        }
        let at = self.days.partition_point(|day| day.day.as_str() < date);
        if self.days.get(at).is_none_or(|day| day.day != date) {
            let day = Day {
                day: date.to_string(),
                ..Day::default()
            };
            self.days.insert(at, day);
        }
        let day = &mut self.days[at];
        day.peak_people = day.peak_people.max(people as u64);
        self.today = Some(at);
        // The oldest go, never the day just turned to.
        while self.days.len() > KEEP {
            let drop = usize::from(self.today == Some(0));
            self.days.remove(drop);
            self.today = self.today.map(|at| at - usize::from(at > drop));
        }
        self.dirty = true;
    }

    fn save(&mut self, now: SystemTime) {
        self.written = Some(now);
        let Some(path) = &self.path else {
            self.dirty = false;
            return;
        };
        let file = File {
            format: FORMAT,
            days: self.days.clone(),
        };
        let mut text = serde_json::to_string(&file).expect("plain data serialises");
        text.push('\n');
        let written = path
            .parent()
            .filter(|dir| !dir.as_os_str().is_empty())
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| oag_io::write(path, text));
        match written {
            Ok(()) => {
                self.dirty = false;
                self.failing = false;
            }
            Err(e) => {
                if !self.failing {
                    log::warn!(
                        "lobby: the visit counts {} cannot be written: {e}; counting goes on",
                        path.display()
                    );
                }
                self.failing = true;
            }
        }
    }
}

impl std::fmt::Debug for Visits {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Visits")
            .field("path", &self.path)
            .field("today", &self.today())
            .finish_non_exhaustive()
    }
}

/// The days of a file's bytes, oldest first and at most one a date.
fn read(bytes: &[u8]) -> Result<Vec<Day>, String> {
    let file: File = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    if file.format != FORMAT {
        return Err(format!(
            "it is of format {}, this build reads {FORMAT}",
            file.format
        ));
    }
    let mut days = file.days;
    days.sort_by(|a, b| a.day.cmp(&b.day));
    days.dedup_by(|a, b| a.day == b.day);
    Ok(days)
}

/// Moves a file that does not read out of the way, so it is not overwritten. `false` when
/// it cannot be moved.
fn set_aside(path: &Path, why: &str) -> bool {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".damaged");
    let aside = path.with_file_name(name);
    match std::fs::rename(path, &aside) {
        Ok(()) => {
            log::warn!(
                "lobby: the visit counts {} do not read ({why}): kept as {}, counting afresh",
                path.display(),
                aside.display()
            );
            true
        }
        Err(e) => {
            log::warn!(
                "lobby: the visit counts {} do not read ({why}) and cannot be moved ({e}); \
                 counting in memory only",
                path.display()
            );
            false
        }
    }
}

#[cfg(test)]
mod tests;
