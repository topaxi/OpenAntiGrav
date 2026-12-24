//! A race slot's race: brought up behind a seam ([`Runner`]), as a child process
//! (`oag-server race`, [`ChildRunner`]) or on a thread ([`ThreadRunner`], what tests use).
//!
//! The race itself is [`run_race`], the same loop in both: seat the people the lobby named
//! (by the token each was given), wait for every one to load, then [`crate::serve::run`].
//! A person who never arrives is a timeout that ends the race with a reason, not a slot
//! held for ever.

use std::io::{BufRead, Write};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

use web_time::{Duration, Instant};

use crate::host::Host;
use crate::limits::LogLimit;
use crate::online::rooms::RACE_FAILED;
use crate::serve::Pace;
use crate::wire::board::Board;
use crate::wire::online::RaceJob;
use crate::wt::{Identity, Listener};

/// Where a brought-up race is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// Loading; not accepting yet.
    Starting,
    /// Accepting its people on `port`, under the certificate with SHA-256 `cert_hash`.
    Up {
        /// The UDP port.
        port: u16,
        /// The certificate's SHA-256.
        cert_hash: [u8; 32],
    },
    /// Over, and why: finished, crashed, timed out.
    Over(Ended),
}

/// How a race ended: the reason, and the server's final board when it ran to a result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ended {
    /// Why: finished, crashed, timed out.
    pub reason: String,
    /// The final board, empty when the race ended without placing anyone.
    pub board: Board,
}

impl Ended {
    /// An ending with no board.
    #[must_use]
    pub fn without_board(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
            board: Board::default(),
        }
    }
}

/// A race that was brought up. Dropping it ends the race.
pub trait Handle: Send {
    /// Where the race is now.
    fn poll(&mut self) -> Status;
}

/// Where the race of `slot` listens: the slot's own port, counted up from `base`'s. Port 0
/// stays 0, any free port for every slot.
///
/// # Errors
///
/// The slot's port would pass 65535.
pub fn slot_addr(base: SocketAddr, slot: u8) -> Result<SocketAddr, String> {
    let port = match base.port() {
        0 => 0,
        first => first.checked_add(u16::from(slot)).ok_or_else(|| {
            format!("race slot {slot} counted up from port {first} passes port 65535")
        })?,
    };
    Ok(SocketAddr::new(base.ip(), port))
}

/// Checks that `slots` races can each have a port counted up from `race`'s without one of them
/// landing past 65535 or on the lobby's own `listen`.
///
/// # Errors
///
/// A sentence for the operator: no slot, the range passes 65535, or it holds the lobby's port
/// on an address the lobby's overlaps.
pub fn check_race_ports(listen: SocketAddr, race: SocketAddr, slots: u8) -> Result<(), String> {
    let Some(extra) = slots.checked_sub(1) else {
        return Err("a lobby needs at least 1 race slot".into());
    };
    let first = race.port();
    if first == 0 {
        return Ok(());
    }
    let last = first.checked_add(u16::from(extra)).ok_or_else(|| {
        format!("{slots} race slots counted up from port {first} pass port 65535")
    })?;
    let overlap =
        listen.ip() == race.ip() || listen.ip().is_unspecified() || race.ip().is_unspecified();
    if overlap && (first..=last).contains(&listen.port()) {
        return Err(format!(
            "the lobby's port {} is one of the race ports {first} to {last}: give the lobby \
             a port outside them",
            listen.port()
        ));
    }
    Ok(())
}

/// Brings up a race for a [`RaceJob`].
pub trait Runner: Send {
    /// Starts the race of race slot `slot` loading.
    ///
    /// # Errors
    ///
    /// The race could not even be started (no image for the title, the program missing).
    fn launch(&mut self, job: &RaceJob, slot: u8) -> Result<Box<dyn Handle>, String>;
}

/// How long a seat whose link went while the others loaded is still waited for, once it is all
/// that holds the start, and how long a race everybody left while loading is kept: time for a crashed game or a short drop to take it back. Chosen.
pub const LEFT_WHILE_LOADING: Duration = Duration::from_secs(10);

/// How long a race process that has come up may print nothing before the lobby takes it for
/// hung and stops it. Chosen: five seconds is five of the child's once-a-second `health`
/// and progress lines (`docs/networking/server-roadmap.md`, "Lobby and race server").
pub const QUIET_TIMEOUT: Duration = Duration::from_secs(5);

/// The line a race prints once a second while it waits for its people to load, so the lobby
/// can tell a waiting race from a hung one. The racing loop's own once-a-second line serves
/// after that.
const HEALTH_LINE: &str = "health: waiting for the people to load";

/// Whether a race prints `line` once a second while all is well.
fn is_heartbeat(line: &str) -> bool {
    line == HEALTH_LINE || (line.starts_with("tick ") && line.contains(" hash "))
}

/// How a race process is bounded.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// How long the people have to arrive and load once the race is up. Chosen.
    pub join_timeout: Duration,
    /// Stop after this many ticks even if nobody finished: 30 minutes. Chosen.
    pub max_ticks: u32,
    /// Stop once nobody's input has changed for this long, so a race nobody plays gives its
    /// slot back; `None` for a race that holds no slot. Chosen: 5 minutes is far past any
    /// stretch a person holds every control still in a race.
    pub idle_timeout: Option<Duration>,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            join_timeout: Duration::from_secs(60),
            max_ticks: 60 * 60 * 30,
            idle_timeout: Some(Duration::from_secs(5 * 60)),
        }
    }
}

/// Seats the people in `seats` by token, waits for all of them, runs the race to its end,
/// and says why it ended.
///
/// # Errors
///
/// Somebody did not arrive and load within `limits.join_timeout`, or `stop` came first.
pub fn run_race(
    host: &mut Host,
    listener: &mut Listener,
    seats: &[(String, String)],
    limits: Limits,
    stop: &dyn Fn() -> bool,
    say: &mut dyn FnMut(&str),
) -> Result<Ended, String> {
    host.expect_seats(seats.to_vec());
    let asked = Instant::now();
    let mut beat = Instant::now();
    // The port is open to anybody and the lobby logs what a race prints.
    let mut dialled = LogLimit::default();
    let mut gone_since = None;
    let mut empty_since = None;
    while !host.all_ready() {
        if beat.elapsed() >= Duration::from_secs(1) {
            beat = Instant::now();
            say(HEALTH_LINE);
        }
        if stop() {
            // The seats that are already waiting are told, not left to time out.
            host.end(host.stop_reason());
            return Err("the lobby stopped the race".into());
        }
        let empty = host.left_unloaded_by_all();
        empty_since = empty.then(|| *empty_since.get_or_insert_with(Instant::now));
        if empty_since.is_some_and(|since| since.elapsed() >= LEFT_WHILE_LOADING) {
            let why = format!("{}; everybody has left", crate::ended::NOT_LOADED);
            return Err(why);
        }
        // A race does not fail for a person who never arrives: they are left out, and our AI
        // flies their craft.
        let only_gone = host.waits_only_for_the_gone();
        gone_since = only_gone.then(|| *gone_since.get_or_insert_with(Instant::now));
        let given_up = gone_since.is_some_and(|since| since.elapsed() >= LEFT_WHILE_LOADING);
        if (given_up || asked.elapsed() > limits.join_timeout) && host.may_start_short() {
            host.vacate_missing();
            if host.all_ready() {
                break;
            }
        }
        if asked.elapsed() > limits.join_timeout {
            let missing: Vec<&str> = host
                .seat_names()
                .iter()
                .zip(seats)
                // A Tournament's absent seat has no name and is not waited for.
                .filter(|(joined, (name, _))| joined.is_none() && !name.is_empty())
                .map(|(_, (name, _))| name.as_str())
                .collect();
            let why = if missing.is_empty() {
                format!(
                    "{} within {}s",
                    crate::ended::NOT_LOADED,
                    limits.join_timeout.as_secs()
                )
            } else {
                format!(
                    "{} {}s waiting for {}",
                    crate::ended::TIMED_OUT,
                    limits.join_timeout.as_secs(),
                    missing.join(", ")
                )
            };
            // The games that did connect are told, not left with a dead link.
            host.end(&why);
            crate::serve::linger(host);
            return Err(why);
        }
        while let Some(link) = listener.accept() {
            if dialled.allow(Instant::now()).is_some() {
                say(&format!("connection from {}", link.peer()));
            }
            host.join(Box::new(link));
        }
        host.poll();
        std::thread::sleep(Duration::from_millis(5));
    }
    let mut ended = String::from("the race ended");
    let pace = Pace {
        max_ticks: Some(limits.max_ticks),
        idle_ticks: limits.idle_timeout.map(|idle| {
            let ticks = idle.as_secs_f64() * f64::from(oag_core::tick::TickRate::DEFAULT.hz());
            ticks as u32
        }),
        ..Pace::default()
    };
    crate::serve::run(
        host,
        pace,
        &mut || {
            listener
                .accept()
                .map(|link| Box::new(link) as Box<dyn crate::link::Link>)
        },
        stop,
        &mut |line| {
            // The once-a-second progress line also starts with `tick N`; it has a hash in it.
            if line.starts_with("tick ")
                && !line.contains(" hash ")
                && let Some((_, why)) = line.split_once(": ")
            {
                ended = why.to_string();
            }
            say(line);
        },
    );
    Ok(Ended {
        reason: ended,
        board: host.board(),
    })
}

/// Builds the race for a job's params.
pub type Loader =
    Arc<dyn Fn(&crate::wire::RaceParams) -> anyhow::Result<Box<oag_raceplay::Race>> + Send + Sync>;

/// A race on a thread of this process, loading with `load`: what the tests run, and a
/// runner for a server that does not want a child.
pub struct ThreadRunner {
    /// Builds the race for a job's params.
    pub load: Loader,
    /// Where the first slot's race listens ([`slot_addr`]; port 0: any).
    pub listen: SocketAddr,
    /// The bounds.
    pub limits: Limits,
}

impl std::fmt::Debug for ThreadRunner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ThreadRunner")
            .field("listen", &self.listen)
            .finish_non_exhaustive()
    }
}

struct ThreadHandle {
    status: mpsc::Receiver<Status>,
    last: Status,
    stop: Arc<AtomicBool>,
}

impl Handle for ThreadHandle {
    fn poll(&mut self) -> Status {
        while let Ok(status) = self.status.try_recv() {
            self.last = status;
        }
        self.last.clone()
    }
}

impl Drop for ThreadHandle {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Runner for ThreadRunner {
    fn launch(&mut self, job: &RaceJob, slot: u8) -> Result<Box<dyn Handle>, String> {
        let listen = slot_addr(self.listen, slot)?;
        let (tx, status) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let (load, limits, job) = (self.load.clone(), self.limits, job.clone());
        let flag = stop.clone();
        std::thread::Builder::new()
            .name("oag-race".into())
            .spawn(move || {
                // A failure to bring the race up names files and addresses of this machine.
                let hide = |e: anyhow::Error| {
                    log::warn!("lobby: the race could not be run: {e:#}");
                    RACE_FAILED.to_string()
                };
                let outcome = (|| -> Result<Ended, String> {
                    let race = load(&job.params).map_err(hide)?;
                    let mut host = Host::new(race, job.params.clone());
                    let identity = Identity::self_signed(&[]).map_err(hide)?;
                    let mut listener =
                        Listener::bind(listen, &identity, crate::wt::LinkLimits::RACE)
                            .map_err(hide)?;
                    let _ = tx.send(Status::Up {
                        port: listener.local_addr().port(),
                        cert_hash: identity.hash(),
                    });
                    run_race(
                        &mut host,
                        &mut listener,
                        &job.seats,
                        limits,
                        &|| flag.load(Ordering::Relaxed),
                        &mut |line| log::debug!("race: {line}"),
                    )
                })();
                let _ = tx.send(Status::Over(match outcome {
                    Ok(ended) => ended,
                    Err(why) => Ended::without_board(why),
                }));
            })
            .map_err(|e| format!("starting the race thread: {e}"))?;
        Ok(Box::new(ThreadHandle {
            status,
            last: Status::Starting,
            stop,
        }))
    }
}

/// Windows' `CREATE_NEW_PROCESS_GROUP`: the child gets no Ctrl-C of its parent's console.
#[cfg(windows)]
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

/// A race as a child process: `oag-server race`, which reads its job off standard input,
/// prints `listening on ADDR` and `cert-hash HEX` once it accepts, and exits when the race
/// is over (status 0) or fails (non-zero, with the reason on stderr).
#[derive(Debug)]
pub struct ChildRunner {
    /// The program to run: this binary, `std::env::current_exe`.
    pub program: PathBuf,
    /// The disc image or folder for each title, by `Title::name`.
    pub images: Vec<(String, String)>,
    /// The mods folder the child loads ([`crate::server_mods`]), `None` for no mods.
    pub mods: Option<PathBuf>,
    /// Where the first slot's child listens ([`slot_addr`]; port 0 for any).
    pub listen: SocketAddr,
    /// The bounds, passed down.
    pub limits: Limits,
    /// How long the child may take to start accepting (loading a race). Chosen.
    pub load_timeout: Duration,
    /// How long a child that is up may print nothing before it is stopped as hung
    /// ([`QUIET_TIMEOUT`]).
    pub quiet_timeout: Duration,
}

struct ChildHandle {
    child: Child,
    /// The child's standard input, held open for the whole race: the child treats its end
    /// of file as "the lobby is gone" and stops, so a lobby that dies for any reason
    /// (SIGKILL included, when the kernel closes the pipe) does not orphan its race.
    _stdin: Option<std::process::ChildStdin>,
    /// The threads draining the child's two pipes; each ends at the pipe's end of file.
    readers: Vec<std::thread::JoinHandle<()>>,
    lines: mpsc::Receiver<String>,
    port: Option<u16>,
    hash: Option<[u8; 32]>,
    started: Instant,
    load_timeout: Duration,
    quiet_timeout: Duration,
    /// When the child last printed a line.
    heard: Instant,
    /// The child's last lines of output, for a failure's reason.
    tail: Arc<Mutex<Vec<String>>>,
    over: Option<Ended>,
}

impl ChildHandle {
    fn reason(&self, status: &std::process::ExitStatus) -> Ended {
        let tail = self.tail.lock().map(|t| t.clone()).unwrap_or_default();
        let last = |prefix: &str| {
            tail.iter()
                .rev()
                .find_map(|l| l.strip_prefix(prefix).map(str::to_string))
        };
        if status.success() {
            Ended {
                reason: last("race-over ").unwrap_or_else(|| "the race ended".into()),
                board: last("race-board ")
                    .and_then(|line| Board::from_line(&line).ok())
                    .unwrap_or_default(),
            }
        } else {
            let detail = last("error: ").unwrap_or_default();
            log::warn!("lobby: the race process exited with {status}: {detail}");
            // A `race-over` line of a failed race is one the child wrote for the players.
            Ended::without_board(last("race-over ").unwrap_or_else(|| RACE_FAILED.into()))
        }
    }
}

impl Handle for ChildHandle {
    fn poll(&mut self) -> Status {
        if let Some(ended) = &self.over {
            return Status::Over(ended.clone());
        }
        while let Ok(line) = self.lines.try_recv() {
            self.heard = Instant::now();
            if let Some(addr) = line.strip_prefix("listening on ") {
                self.port = addr.trim().parse::<SocketAddr>().ok().map(|a| a.port());
            } else if let Some(hex) = line.strip_prefix("cert-hash ") {
                self.hash = crate::wt::parse_hash(hex.trim()).ok();
            }
        }
        match self.child.try_wait() {
            Ok(Some(status)) => {
                // Lines still in the pipe when it exited are in the readers' hands: wait for
                // their end of file (bounded, a grandchild may hold a pipe) so the reason is
                // the child's own, whatever the machine's load.
                let waited = Instant::now();
                while self.readers.iter().any(|r| !r.is_finished())
                    && waited.elapsed() < Duration::from_secs(2)
                {
                    std::thread::sleep(Duration::from_millis(5));
                }
                let ended = self.reason(&status);
                self.over = Some(ended.clone());
                return Status::Over(ended);
            }
            Ok(None) => {}
            Err(e) => {
                log::warn!("lobby: lost the race process: {e}");
                let ended = Ended::without_board(RACE_FAILED);
                self.over = Some(ended.clone());
                return Status::Over(ended);
            }
        }
        if let (Some(port), Some(cert_hash)) = (self.port, self.hash) {
            if self.heard.elapsed() > self.quiet_timeout {
                log::warn!(
                    "lobby: the race process printed nothing for {}s: stopping it",
                    self.quiet_timeout.as_secs()
                );
                let _ = self.child.kill();
                let ended = Ended::without_board(format!(
                    "the race process went quiet for {}s and was stopped",
                    self.quiet_timeout.as_secs()
                ));
                self.over = Some(ended.clone());
                return Status::Over(ended);
            }
            return Status::Up { port, cert_hash };
        }
        if self.started.elapsed() > self.load_timeout {
            let _ = self.child.kill();
            let ended = Ended::without_board(format!(
                "the race did not come up within {}s",
                self.load_timeout.as_secs()
            ));
            self.over = Some(ended.clone());
            return Status::Over(ended);
        }
        Status::Starting
    }
}

impl Drop for ChildHandle {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Runner for ChildRunner {
    fn launch(&mut self, job: &RaceJob, slot: u8) -> Result<Box<dyn Handle>, String> {
        let listen = slot_addr(self.listen, slot)?;
        let image = self
            .images
            .iter()
            .find(|(title, _)| *title == job.params.title)
            .map(|(_, path)| path.clone())
            .ok_or_else(|| format!("no image for {}", job.params.title))?;
        let mut command = Command::new(&self.program);
        command.arg("race");
        if let Some(mods) = &self.mods {
            command.arg("--mods").arg(mods);
        }
        command
            .args(["--image", &image])
            .args(["--listen", &listen.to_string()])
            .args([
                "--join-timeout",
                &self.limits.join_timeout.as_secs().to_string(),
            ])
            .args(["--max-ticks", &self.limits.max_ticks.to_string()])
            .args([
                "--idle-timeout",
                &self
                    .limits
                    .idle_timeout
                    .map_or(0, |idle| idle.as_secs())
                    .to_string(),
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // A Ctrl-C on the lobby's terminal reaches its whole process group: a race the lobby
        // is waiting for must not be in it.
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(
            &mut command,
            CREATE_NEW_PROCESS_GROUP,
        );
        let mut child = command
            .spawn()
            .map_err(|e| format!("starting {}: {e}", self.program.display()))?;
        let mut stdin = child.stdin.take();
        if let Some(stdin) = stdin.as_mut() {
            let _ = writeln!(stdin, "{}", job.to_line());
            let _ = stdin.flush();
        }
        // Both pipes are drained for the whole race: a full pipe would block the child
        // and look like a frozen race.
        let (tx, lines) = mpsc::channel();
        let tail = Arc::new(Mutex::new(Vec::new()));
        let mut readers = Vec::new();
        for pipe in [
            child
                .stdout
                .take()
                .map(|p| Box::new(p) as Box<dyn std::io::Read + Send>),
            child
                .stderr
                .take()
                .map(|p| Box::new(p) as Box<dyn std::io::Read + Send>),
        ]
        .into_iter()
        .flatten()
        {
            let (tx, tail) = (tx.clone(), tail.clone());
            readers.push(std::thread::spawn(move || {
                for line in std::io::BufReader::new(pipe).lines().map_while(Result::ok) {
                    // The once-a-second lines would push everything else out of the lobby's
                    // bounded log within a day or two of racing.
                    let level = if is_heartbeat(&line) {
                        log::Level::Trace
                    } else {
                        log::Level::Debug
                    };
                    log::log!(level, "race process (slot {slot}): {line}");
                    if let Ok(mut tail) = tail.lock() {
                        tail.push(line.clone());
                        let excess = tail.len().saturating_sub(16);
                        tail.drain(..excess);
                    }
                    if tx.send(line).is_err() {
                        break;
                    }
                }
            }));
        }
        Ok(Box::new(ChildHandle {
            child,
            _stdin: stdin,
            readers,
            lines,
            port: None,
            hash: None,
            started: Instant::now(),
            load_timeout: self.load_timeout,
            quiet_timeout: self.quiet_timeout,
            heard: Instant::now(),
            tail,
            over: None,
        }))
    }
}
