//! What a lobby counts each UTC day, and the file that keeps it
//! (`docs/networking/self-hosting.md`, "Visitors per day").
//!
//! **Numbers, dates and this build's own ids only**: nothing here is given a name, address,
//! key or client id, and no text of a peer is kept.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use oag_log::path::{Env, Os};
use serde::{Deserialize, Serialize};

use crate::wire::RaceParams;

/// The version of the file's layout; a file of another is set aside.
pub const FORMAT: u32 = 1;

/// The days the file keeps, the current one included. Chosen: a month.
pub const KEEP: usize = 31;

/// The least time between two writes of a changed file, so a peer reconnecting in a loop
/// does not cost a flush to disk each time. Chosen.
pub const WRITE_EVERY: Duration = Duration::from_secs(5);

/// The default file name, beside the logs' directory.
pub const FILE_NAME: &str = "lobby-visits.json";

/// The key of a title or mode this build does not know.
pub const OTHER: &str = "other";

/// One UTC day's totals. A field a file lacks is zero.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Day {
    /// `YYYY-MM-DD`, UTC.
    pub day: String,
    /// People the lobby welcomed as new; the same person again counts again.
    pub connections: u64,
    /// The most people connected at once.
    pub peak_people: u64,
    /// Hellos refused because the peer is another build.
    pub refused_wrong_build: u64,
    /// Refused because the lobby, or the peer's address, holds no more connections.
    pub refused_full: u64,
    /// Refused because the address is banned.
    pub refused_banned: u64,
    /// Refused for any other reason.
    pub refused_other: u64,
    /// Rooms made, server-run and player-hosted.
    pub rooms_opened: u64,
    /// Rooms that closed without ever having had a race come up.
    pub rooms_closed_without_race: u64,
    /// The most rooms waiting for a race slot at once.
    pub peak_queue: u64,
    /// The longest a room has waited for a race slot, in whole seconds.
    pub longest_wait_s: u64,
    /// Races that came up and were handed to their people.
    pub races_started: u64,
    /// Those that ended this day with a result board.
    pub races_finished: u64,
    /// Those that ended this day without one: everybody left or never arrived, the race sat
    /// idle or ran out of time, or its host closed it.
    pub races_aborted: u64,
    /// Those that ended this day because the race process died or hung, or a player host was
    /// lost.
    pub races_crashed: u64,
    /// Those still under way when the lobby stopped.
    pub races_cut_by_stop: u64,
    /// Launches that never came up, their retries included.
    pub races_failed_to_start: u64,
    /// The most races under way at once.
    pub peak_races: u64,
    /// Those of `races_started` a player's machine ran.
    pub player_hosted_races: u64,
    /// People sent into a started race, summed over the races.
    pub racers: u64,
    /// From hand-off to end, summed over `races_finished`, in whole seconds.
    pub race_seconds: u64,
    /// `races_started` by title slug.
    pub races_by_title: BTreeMap<String, u64>,
    /// `races_started` by race mode.
    pub races_by_mode: BTreeMap<String, u64>,
}

impl Day {
    /// The log lines of this day: the people, the rooms and races, what was raced.
    #[must_use]
    pub fn lines(&self) -> [String; 3] {
        let day = &self.day;
        let by = |map: &BTreeMap<String, u64>| {
            let each: Vec<String> = map.iter().map(|(k, n)| format!("{k}:{n}")).collect();
            if each.is_empty() {
                "none".to_string()
            } else {
                each.join(",")
            }
        };
        [
            format!(
                "day {day} people: connections={} peak_people={} racers={} \
                 refused_wrong_build={} refused_full={} refused_banned={} refused_other={}",
                self.connections,
                self.peak_people,
                self.racers,
                self.refused_wrong_build,
                self.refused_full,
                self.refused_banned,
                self.refused_other,
            ),
            format!(
                "day {day} races: rooms_opened={} rooms_closed_without_race={} peak_queue={} \
                 longest_wait_s={} started={} finished={} aborted={} crashed={} cut_by_stop={} \
                 failed_to_start={} peak_races={} player_hosted={}",
                self.rooms_opened,
                self.rooms_closed_without_race,
                self.peak_queue,
                self.longest_wait_s,
                self.races_started,
                self.races_finished,
                self.races_aborted,
                self.races_crashed,
                self.races_cut_by_stop,
                self.races_failed_to_start,
                self.peak_races,
                self.player_hosted_races,
            ),
            format!(
                "day {day} played: titles={} modes={} race_seconds={}",
                by(&self.races_by_title),
                by(&self.races_by_mode),
                self.race_seconds,
            ),
        ]
    }
}

/// What a race plays, as this build's own ids.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Played {
    title: &'static str,
    mode: &'static str,
}

impl Played {
    /// What `params` names, [`OTHER`] for anything this build does not know.
    #[must_use]
    pub fn of(params: &RaceParams) -> Self {
        Self::named(&params.title, &params.mode)
    }

    fn named(title: &str, mode: &str) -> Self {
        Self {
            title: title_id(title),
            mode: crate::series::mode(mode).map_or(OTHER, oag_race::Mode::name),
        }
    }
}

/// The slug of the title of this name, in this build's own spelling.
fn title_id(name: &str) -> &'static str {
    const IDS: [&str; 5] = [
        "wipeout-pulse",
        "wipeout-pure",
        "wipeout-hd",
        "wipeout-omega-collection",
        "wipeout-2048",
    ];
    oag_source::title::ALL
        .into_iter()
        .find(|title| title.name == name)
        .and_then(|title| IDS.into_iter().find(|id| *id == title.slug()))
        .unwrap_or(OTHER)
}

/// Who was turned away at the door.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turned {
    WrongBuild,
    Full,
    Banned,
    Other,
}

/// How a race that came up ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Finished,
    Aborted,
    Crashed,
}

/// A race under way. Handed back to [`Visits::race_ended`], so it ends once.
#[derive(Debug)]
#[must_use]
pub struct Racing {
    since: SystemTime,
}

#[derive(Serialize, Deserialize)]
struct File {
    format: u32,
    /// Oldest first.
    days: Vec<Day>,
    /// Races under way when this was written: a lobby that died left them running.
    #[serde(default)]
    running: u64,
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
    /// Races under way.
    running: u64,
    /// Since when each room in line has waited.
    queued: BTreeMap<u32, SystemTime>,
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
            running: 0,
            queued: BTreeMap::new(),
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
                Ok((days, cut)) => {
                    visits.days = days;
                    // The last lobby died with races under way: its stop cut them.
                    if let Some(day) = visits.days.last_mut() {
                        day.races_cut_by_stop += cut;
                        visits.dirty = cut > 0;
                    }
                }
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

    /// The lobby is stopping: races still under way are cut, then the running day's lines
    /// and a last write.
    pub fn stop(&mut self) {
        let now = (self.clock)();
        let cut = std::mem::take(&mut self.running);
        if cut > 0 {
            self.count(|day| day.races_cut_by_stop += cut);
        }
        if let Some(day) = self.today() {
            for line in day.lines() {
                log::info!("lobby: stopping, so far on {line}");
            }
            self.save(now);
        }
    }

    /// A peer was refused.
    pub(crate) fn turned_away(&mut self, why: Turned) {
        self.count(|day| {
            *match why {
                Turned::WrongBuild => &mut day.refused_wrong_build,
                Turned::Full => &mut day.refused_full,
                Turned::Banned => &mut day.refused_banned,
                Turned::Other => &mut day.refused_other,
            } += 1;
        });
    }

    /// The rooms in line for a race slot, as they stand now.
    pub(crate) fn queue(&mut self, rooms: impl Iterator<Item = u32>) {
        let now = (self.clock)();
        let waiting: BTreeMap<u32, SystemTime> = rooms
            .map(|room| (room, self.queued.get(&room).copied().unwrap_or(now)))
            .collect();
        self.queued = waiting;
        let length = self.queued.len() as u64;
        let longest = self
            .queued
            .values()
            .map(|since| seconds(*since, now))
            .max()
            .unwrap_or(0);
        if self
            .today()
            .is_some_and(|day| length > day.peak_queue || longest > day.longest_wait_s)
        {
            self.count(|day| {
                day.peak_queue = day.peak_queue.max(length);
                day.longest_wait_s = day.longest_wait_s.max(longest);
            });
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

    /// A race came up and `racers` people were sent into it.
    pub(crate) fn race_started(
        &mut self,
        played: Played,
        racers: u64,
        player_hosted: bool,
    ) -> Racing {
        self.running += 1;
        let running = self.running;
        self.count(|day| {
            day.races_started += 1;
            day.player_hosted_races += u64::from(player_hosted);
            day.racers += racers;
            day.peak_races = day.peak_races.max(running);
            *day.races_by_title.entry(played.title.into()).or_default() += 1;
            *day.races_by_mode.entry(played.mode.into()).or_default() += 1;
        });
        Racing {
            since: (self.clock)(),
        }
    }

    /// A race that came up ended.
    pub(crate) fn race_ended(&mut self, racing: Racing, end: End) {
        self.running = self.running.saturating_sub(1);
        let lasted = seconds(racing.since, (self.clock)());
        self.count(|day| match end {
            End::Finished => {
                day.races_finished += 1;
                day.race_seconds += lasted;
            }
            End::Aborted => day.races_aborted += 1,
            End::Crashed => day.races_crashed += 1,
        });
    }

    /// A launch gave up without ever coming up.
    pub(crate) fn race_failed_to_start(&mut self) {
        self.count(|day| day.races_failed_to_start += 1);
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
            for line in day.lines() {
                log::info!("lobby: {line}");
            }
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
        day.peak_races = day.peak_races.max(self.running);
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
            running: self.running,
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

/// Whole seconds from `since` to `now`, zero for a clock gone backwards.
fn seconds(since: SystemTime, now: SystemTime) -> u64 {
    now.duration_since(since).map_or(0, |span| span.as_secs())
}

/// The days of a file's bytes, oldest first and at most one a date, and the races it says
/// were under way.
fn read(bytes: &[u8]) -> Result<(Vec<Day>, u64), String> {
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
    Ok((days, file.running))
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
