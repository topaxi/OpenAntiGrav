//! An online race left by a game that is killed, and the game that is started again: real
//! processes, a real `oag-server lobby` and a real circuit on localhost.
//!
//! Two `oag-game --online --net-bot` clients race Pulse's circuit 01 (one lap) through the
//! lobby. One is SIGKILLed mid-race, after it has written `rejoin.toml`, and a new `oag-game`
//! with the same profile directories is driven through the menus (`--drive`) to ONLINE, where
//! the offer is made. The claims: REJOIN RACE takes the seat back and finishes the race with
//! no bad hash on either client; DECLINE deletes the record and leaves the seat to the away
//! driver, which finishes the race; a launch after the race has ended makes no offer.
//! The same lobby carries one claim about the room screen: its BACK pops to the ONLINE page.

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use oag_testdata::exec::{self, spawn};

const IMAGE: &str = "pulse-psp-eu.chd";
const TRACK: &str = "Data\\Environments\\01_Track\\track.vex";

/// A child process, killed (SIGKILL) and reaped when it goes out of scope.
pub(crate) struct Proc(pub(crate) Child);

impl Proc {
    pub(crate) fn kill(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }

    /// Stops the process where it stands (`STOP`) or lets it go on (`CONT`).
    #[cfg(unix)]
    pub(crate) fn signal(&self, name: &str) {
        let sent = Command::new("kill")
            .args([format!("-{name}"), self.0.id().to_string()])
            .status();
        assert!(sent.is_ok_and(|status| status.success()), "kill -{name}");
    }

    /// Waits for the process to exit by itself, killing it after `secs`.
    pub(crate) fn finish(&mut self, secs: u64) -> Option<std::process::ExitStatus> {
        let until = Instant::now() + Duration::from_secs(secs);
        while Instant::now() < until {
            if let Ok(Some(status)) = self.0.try_wait() {
                return Some(status);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        self.kill();
        None
    }
}

impl Drop for Proc {
    fn drop(&mut self) {
        self.kill();
    }
}

/// A private copy, in `dest`, of the `oag-server` binary built beside this crate's `oag-game`.
///
/// The server is built here, not found, so a test never runs a server older than the source
/// (`cargo nextest` builds only what it tests); the copy is what runs
/// (`oag_testdata::exec`).
fn server_binary(dest: &Path) -> PathBuf {
    let game = Path::new(env!("CARGO_BIN_EXE_oag-game"));
    let dir = game.parent().expect("the game binary's directory");
    let profile = dir.file_name().and_then(|n| n.to_str()).unwrap_or("debug");
    let build = || {
        let mut build = Command::new(env!("CARGO"));
        build.args(["build", "-p", "oag-net", "--bin", "oag-server"]);
        if profile != "debug" {
            build.args(["--profile", profile]);
        }
        let status = build.status().expect("cargo runs");
        assert!(status.success(), "oag-server builds");
    };
    exec::private_copy(
        &oag_testdata::scratch::cache("binary-copies"),
        &dir.join("oag-server"),
        dest,
        build,
    )
}

/// A lobby and the directory its clients keep their profiles in.
pub(crate) struct Lab {
    image: PathBuf,
    /// The disc the games run, when it is not the lobby's.
    pub(crate) game_image: Option<PathBuf>,
    /// The circuit a room made by [`Self::client_env`] races, as `--track` spells it.
    pub(crate) track: &'static str,
    pub(crate) addr: String,
    hash: String,
    _lobby: Proc,
    // Declared after the lobby: it is killed before its directory goes.
    pub(crate) dir: oag_testdata::scratch::TempDir,
}

impl Lab {
    /// Starts `oag-server lobby` with races that stop at `max_ticks`.
    pub(crate) fn new(tag: &str, image: PathBuf, max_ticks: u32) -> Self {
        Self::with_lobby_args(tag, image, max_ticks, &[])
    }

    /// [`Self::new`], the lobby given `extra` arguments as well.
    pub(crate) fn with_lobby_args(
        tag: &str,
        image: PathBuf,
        max_ticks: u32,
        extra: &[&str],
    ) -> Self {
        let dir = oag_testdata::scratch::dir(&format!("rejoin-{tag}"));
        std::fs::create_dir_all(dir.join("no-mods")).expect("a scratch directory");
        let log = File::create(dir.join("lobby.log")).expect("a log");
        let lobby = spawn(
            Command::new(server_binary(&dir))
                .arg("lobby")
                .arg("--image")
                .arg(&image)
                .args(["--listen", "127.0.0.1:0", "--race-listen", "127.0.0.1:0"])
                .args([
                    "--seed",
                    "1",
                    "--countdown-ms",
                    "200",
                    "--max-ticks",
                    &max_ticks.to_string(),
                ])
                .args(extra)
                // The race runs as a child whose lines the lobby logs at debug: a failure
                // report needs them.
                .env("RUST_LOG", "warn,oag=info,oag_server=info,oag_net=debug")
                .stdout(log.try_clone().expect("a handle"))
                .stderr(log),
        )
        .expect("the lobby starts");
        let mut lab = Self {
            dir,
            image,
            game_image: None,
            track: TRACK,
            addr: String::new(),
            hash: String::new(),
            _lobby: Proc(lobby),
        };
        lab.wait("the lobby to listen", 90, |lab| {
            lab.read("lobby").contains("lobby cert-hash ")
        });
        let text = lab.read("lobby");
        let after = |key: &str| {
            text.lines()
                .find_map(|line| line.strip_prefix(key))
                .expect("the lobby prints its address")
                .trim()
                .to_string()
        };
        lab.addr = after("lobby listening on ");
        lab.hash = after("lobby cert-hash ");
        lab
    }

    /// The race process the lobby forked dies under its race, the lobby living on.
    #[cfg(target_os = "linux")]
    pub(crate) fn kill_race(&self) {
        let tasks = std::fs::read_dir(format!("/proc/{}/task", self._lobby.0.id()))
            .expect("the lobby's threads");
        let children: Vec<String> = tasks
            .filter_map(|task| std::fs::read_to_string(task.ok()?.path().join("children")).ok())
            .flat_map(|list| {
                list.split_whitespace()
                    .map(str::to_string)
                    .collect::<Vec<_>>()
            })
            .collect();
        assert_eq!(children.len(), 1, "one race process: {children:?}");
        let sent = Command::new("kill").arg("-KILL").arg(&children[0]).status();
        assert!(sent.is_ok_and(|status| status.success()), "killed");
    }

    /// The lobby goes away, as a dead server does.
    pub(crate) fn kill_lobby(&mut self) {
        self._lobby.kill();
    }

    pub(crate) fn read(&self, log: &str) -> String {
        let mut text = String::new();
        if let Ok(mut file) = File::open(self.dir.join(format!("{log}.log"))) {
            let mut bytes = Vec::new();
            let _ = file.read_to_end(&mut bytes);
            text = String::from_utf8_lossy(&bytes).into_owned();
        }
        text
    }

    pub(crate) fn wait(&self, what: &str, secs: u64, mut done: impl FnMut(&Self) -> bool) {
        let until = Instant::now() + Duration::from_secs(secs);
        while !done(self) {
            assert!(Instant::now() < until, "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// What each process last said about the race, printed if the test holding the returned
    /// guard fails: its logs go with the scratch directory.
    pub(crate) fn report(&self) -> Report<'_> {
        Report(self)
    }

    /// `who`'s profile already knows this lobby, so its questions open prefilled.
    pub(crate) fn remember_lobby(&self, who: &str) {
        let config = self.dir.join(who).join("config/oag");
        std::fs::create_dir_all(&config).expect("a folder");
        std::fs::write(
            config.join("settings.toml"),
            format!(
                "[player]\nname = \"{who}\"\n[online]\naddress = \"{}\"\nhash = \"{}\"\n",
                self.addr, self.hash
            ),
        )
        .expect("written");
    }

    /// `who`'s `rejoin.toml`.
    pub(crate) fn record(&self, who: &str) -> PathBuf {
        self.dir
            .join(who)
            .join("state")
            .join("oag")
            .join("rejoin.toml")
    }

    /// An `oag-game` of `who`'s profile with `args`, its output in `<who><log>.log`.
    pub(crate) fn game(&self, who: &str, log: &str, args: &[&str]) -> Proc {
        self.game_env(who, log, args, &[])
    }

    /// [`Self::game`] with `env` set as well.
    pub(crate) fn game_env(
        &self,
        who: &str,
        log: &str,
        args: &[&str],
        env: &[(&str, &str)],
    ) -> Proc {
        let profile = self.dir.join(who);
        let out = File::create(self.dir.join(format!("{log}.log"))).expect("a log");
        let child = spawn(
            Command::new(env!("CARGO_BIN_EXE_oag-game"))
                .arg(self.game_image.as_ref().unwrap_or(&self.image))
                .args([
                    "--no-audio",
                    "--no-soundtrack",
                    "--no-effects",
                    "--no-intro",
                    "--net-bot",
                ])
                .args(args)
                .env("XDG_CONFIG_HOME", profile.join("config"))
                .env("XDG_DATA_HOME", profile.join("data"))
                .env("XDG_STATE_HOME", profile.join("state"))
                .env("OAG_MODS", self.dir.join("no-mods"))
                .env("OAG_TRACKS", self.dir.join("no-tracks"))
                // The caller's last, so a test may name its own mods folder.
                .envs(env.iter().copied())
                .env_remove("WAYLAND_DISPLAY")
                .env_remove("DISPLAY")
                .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
                .stdout(out.try_clone().expect("a handle"))
                .stderr(out),
        )
        .expect("oag-game starts");
        Proc(child)
    }

    /// A headless client of the lobby. `create` makes the room; the other joins it.
    fn client(&self, who: &str, create: bool) -> Proc {
        self.client_with(who, create, &[])
    }

    /// [`Self::client`] with `extra` arguments as well.
    pub(crate) fn client_with(&self, who: &str, create: bool, extra: &[&str]) -> Proc {
        self.client_env(who, create, extra, &[])
    }

    /// [`Self::client_with`] with `env` set as well.
    pub(crate) fn client_env(
        &self,
        who: &str,
        create: bool,
        extra: &[&str],
        env: &[(&str, &str)],
    ) -> Proc {
        let shot = self.dir.join(format!("{who}.png"));
        let mut args = vec![
            "--online",
            &self.addr,
            "--lobby-hash",
            &self.hash,
            "--online-name",
            who,
            "--online-team",
            "Feisar",
            "--screenshot",
        ];
        let shot = shot.display().to_string();
        args.push(&shot);
        args.extend(["--ticks", "20000"]);
        if create {
            args.extend([
                "--online-create",
                "--online-track",
                self.track,
                "--online-laps",
                "1",
                "--online-start-at",
                "2",
            ]);
        }
        args.extend(extra);
        self.game_env(who, who, &args, env)
    }

    /// The relaunch of `who`: the menus, then ONLINE, then `rest` of the script.
    pub(crate) fn relaunch(&self, who: &str, rest: &str) -> Proc {
        let script = format!(
            "boot; until stage=menu within 3000; select multiplayer; press cross; \
             select multiplayer_online; press cross; {rest}"
        );
        let state = self.dir.join(format!("{who}-state.jsonl"));
        let state = state.display().to_string();
        self.game(
            who,
            &format!("{who}-again"),
            &["--drive", &script, "--state-log", &state],
        )
    }

    /// Two clients race; `a` is on the road and has written its seat, `b` is in the race too.
    fn race(&self) -> (Proc, Proc) {
        let a = self.client("a", true);
        self.wait("the room to open", 90, |lab| {
            lab.read("a").contains("online: room 1: 1 in it")
        });
        let b = self.client("b", false);
        self.wait("both to be racing", 180, |lab| {
            lab.record("a").exists() && lab.progress("a").is_some_and(|(tick, _, _)| tick >= 300)
        });
        (a, b)
    }

    /// A client's per-second lines: the newest tick, and the hashes checked (ok, bad) in all of
    /// them (each line counts the second since the one before).
    pub(crate) fn progress(&self, log: &str) -> Option<(u32, u32, u32)> {
        let text = self.read(log);
        let number = |line: &str, after: &str| -> Option<u32> {
            line.split(after)
                .nth(1)?
                .split_whitespace()
                .next()?
                .parse()
                .ok()
        };
        let mut seen = None;
        let (mut ok, mut bad) = (0, 0);
        for line in text.lines().filter(|line| line.starts_with("net: tick ")) {
            seen = number(line, "net: tick ");
            ok += number(line, "hash ok ")?;
            bad += number(line, "bad ")?;
        }
        Some((seen?, ok, bad))
    }
}

/// See [`Lab::report`].
pub(crate) struct Report<'a>(&'a Lab);

/// What a log line says when it is about how a race or a seat went.
const TELLING: [&str; 12] = [
    "[ERROR",
    "[WARN ] net",
    "panicked",
    "net: seat",
    "net: the",
    "net: ready",
    "returns to seat",
    " left: ",
    "is over",
    "every person",
    "rejoin",
    "race finished",
];

impl Drop for Report<'_> {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            return;
        }
        for log in ["lobby", "a", "a-again", "b"] {
            let text = self.0.read(log);
            let lines: Vec<&str> = text.lines().collect();
            let telling: Vec<&str> = lines
                .iter()
                .filter(|line| TELLING.iter().any(|mark| line.contains(mark)))
                .copied()
                .collect();
            for (what, shown) in [("about the race", &telling), ("last lines", &lines)] {
                eprintln!("--- {log}.log, {what} ---");
                for line in &shown[shown.len().saturating_sub(20)..] {
                    eprintln!("{}", line.chars().take(300).collect::<String>());
                }
            }
        }
        // Where the relaunched game went, one line a change of stage or screen.
        eprintln!("--- a-state.jsonl ---");
        let mut last = String::new();
        for state in states(self.0, "a") {
            let now = format!(
                "stage {} screen {} demo {} humans {} endrace {}",
                state["stage"],
                state["screen"]["id"],
                state["demo"],
                state["humans"],
                state["endrace"]
            );
            if now != last {
                eprintln!(
                    "tick {} sim_tick {}: {now}",
                    state["tick"], state["sim_tick"]
                );
                last = now;
            }
        }
    }
}

/// The line a game logs when its network race ends short of the finish and it goes back to
/// the menus, where a wait on the race's end can only run out.
const LEFT_THE_RACE: &str = "the network race ended before the finish";

pub(crate) fn image() -> Option<PathBuf> {
    oag_testdata::image(IMAGE)
}

/// The state lines a driven run wrote, as JSON.
fn states(lab: &Lab, who: &str) -> Vec<serde_json::Value> {
    std::fs::read_to_string(lab.dir.join(format!("{who}-state.jsonl")))
        .unwrap_or_default()
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect()
}

fn screen_id(state: &serde_json::Value) -> &str {
    state["screen"]["id"].as_str().unwrap_or_default()
}

/// `who`'s lifetime statistics, `(laps, race ticks)`, both zero where none were written. A
/// network race moves no record or medal, so no records or campaign row
/// may be there (loyalty is banked by the results screen, as before).
pub(crate) fn lifetime(lab: &Lab, who: &str) -> (i64, i64) {
    let file = lab.dir.join(who).join("config/oag/records.toml");
    let Ok(text) = std::fs::read_to_string(file) else {
        return (0, 0);
    };
    let records: toml::Table = toml::from_str(&text).expect("the records are TOML");
    for kept in ["records", "campaign", "campaign_difficulty"] {
        let rows = records
            .get(kept)
            .and_then(toml::Value::as_array)
            .map_or(0, Vec::len);
        assert_eq!(rows, 0, "{who} filed {kept}:\n{text}");
    }
    let Some(row) = records.get("lifetime").map(|rows| &rows[0]) else {
        return (0, 0);
    };
    let ticks = row.get("race_ticks").and_then(|t| t.as_table());
    (
        row["laps"].as_integer().expect("laps"),
        ticks.map_or(0, |t| t.values().filter_map(toml::Value::as_integer).sum()),
    )
}

/// The game killed mid-race and started again takes REJOIN RACE: it is offered, the seat is
/// taken back, the race is finished by both clients with no bad hash, and the record is gone.
#[test]
#[ignore = "needs a disc image"]
fn a_killed_game_offered_its_race_takes_the_seat_back_and_finishes() {
    let Some(image) = image() else {
        return;
    };
    let lab = Lab::new("accept", image, 20_000);
    let _report = lab.report();
    let (mut a, mut b) = lab.race();
    a.kill();
    assert!(lab.record("a").exists(), "the killed game left its seat");
    let shot = lab.dir.join("offer.png");
    // The photo starts on the predicted finish, up to half a second ahead of the server, and a
    // game closed before the server confirms it has no finished lap to count.
    let mut again = lab.relaunch(
        "a",
        &format!(
            "until screen.id=rejoinrace within 3600; screenshot {}; press cross; \
             until stage=race within 3600; until endrace=photo within 20000; wait 2000",
            shot.display()
        ),
    );
    let until = Instant::now() + Duration::from_secs(280);
    let status = loop {
        let left = lab.read("a-again");
        let left = left.lines().find(|line| line.contains(LEFT_THE_RACE));
        assert!(left.is_none(), "{}", left.unwrap_or_default());
        if let Some(status) = again.0.try_wait().expect("the relaunch is waited on") {
            break status;
        }
        assert!(Instant::now() < until, "the relaunch never exited");
        std::thread::sleep(Duration::from_millis(100));
    };
    assert!(status.success(), "the relaunch ran to the end");
    assert!(shot.exists(), "the offer was drawn");
    let (_, ok, bad) = lab
        .progress("a-again")
        .expect("the rejoined client logged its hashes");
    assert_eq!(bad, 0, "the rejoined client's hashes");
    assert!(ok > 600, "{ok} confirmed ticks checked after the rejoin");
    let _ = b.finish(60);
    let (_, ok_b, bad_b) = lab
        .progress("b")
        .expect("the other client logged its hashes");
    assert_eq!(
        (bad_b, ok_b > 1500),
        (0, true),
        "the other client: ok {ok_b} bad {bad_b}"
    );
    lab.wait("the race to be over", 30, |lab| {
        lab.read("lobby").contains("every person has finished")
    });
    assert!(
        !lab.record("a").exists(),
        "the record is deleted at the end of the race"
    );
    // One lap, counted once by the game that came back to it and never left (`b` is a
    // `--screenshot` client, which writes no records file at all).
    let (laps, ticks) = lifetime(&lab, "a");
    assert_eq!(laps, 1, "lifetime laps");
    let flown = states(&lab, "a")
        .iter()
        .filter_map(|state| state["sim_tick"].as_i64())
        .max()
        .expect("the race was flown");
    assert!(
        ticks > 0 && ticks <= flown,
        "{ticks} ticks of a race finished at tick {flown}"
    );
}

/// A network race left for the menus counts what was flown of it, once, and files no record.
#[test]
#[ignore = "needs a disc image"]
fn a_race_left_for_the_menus_counts_in_the_lifetime_statistics_alone() {
    let Some(image) = image() else {
        return;
    };
    let lab = Lab::new("leave", image, 20_000);
    let _report = lab.report();
    let (mut a, mut b) = lab.race();
    a.kill();
    assert_eq!(lifetime(&lab, "a"), (0, 0), "a killed game filed nothing");
    let mut again = lab.relaunch(
        "a",
        "until screen.id=rejoinrace within 3600; press cross; until stage=race within 3600; \
         ticks 600; escape; ticks 5; expect stage=race; escape; until stage=menu within 600; ticks 20",
    );
    let status = again.finish(200);
    assert!(
        status.is_some_and(|s| s.success()),
        "the relaunch ran to the end"
    );
    let (laps, ticks) = lifetime(&lab, "a");
    let flown = states(&lab, "a")
        .iter()
        .filter_map(|state| state["sim_tick"].as_i64())
        .max()
        .expect("the race was flown");
    assert_eq!(laps, 0, "left inside the first lap");
    assert!(
        ticks > 0 && ticks <= flown,
        "{ticks} ticks of a race left at tick {flown}"
    );
    assert!(!lab.record("a").exists(), "leaving gives the seat up");
    let _ = b.finish(200);
}

/// Escape takes the offer down unanswered: online play ends there, the LAN pages work, and
/// the record stays, so ONLINE offers the seat again.
#[test]
#[ignore = "needs a disc image"]
fn an_offer_escaped_from_leaves_lan_play_working_and_is_made_again() {
    let Some(image) = image() else {
        return;
    };
    let lab = Lab::new("escaped", image, 20_000);
    let (mut a, _b) = lab.race();
    a.kill();
    let mut again = lab.relaunch(
        "a",
        "until screen.id=rejoinrace within 3600; escape; ticks 30; \
         select multiplayer_lan; press cross; ticks 30; select lan_join; press cross; \
         until screen=join within 600; ticks 30; press circle; until screen=page page=lan within 600; press circle; ticks 60; \
         select multiplayer_online; press cross; until screen.id=rejoinrace within 3600",
    );
    let status = again.finish(200);
    assert!(
        status.is_some_and(|s| s.success()),
        "the relaunch ran to the end:\n{}",
        lab.read("a-again")
    );
    assert!(lab.record("a").exists(), "the record stays");
}

/// DECLINE deletes the record and goes on to the lobby questions; the seat stays with the away
/// driver, which finishes the race with the other client.
#[test]
#[ignore = "needs a disc image"]
fn a_declined_offer_deletes_the_record_and_leaves_the_seat_to_the_away_driver() {
    let Some(image) = image() else {
        return;
    };
    let lab = Lab::new("decline", image, 20_000);
    let (mut a, mut b) = lab.race();
    a.kill();
    let mut again = lab.relaunch(
        "a",
        "until screen.id=rejoinrace within 3600; press left; press cross; until screen.id=online within 600; ticks 30",
    );
    let status = again.finish(200);
    assert!(
        status.is_some_and(|s| s.success()),
        "the relaunch ran to the end"
    );
    assert!(!lab.record("a").exists(), "DECLINE deleted the record");
    let seen = states(&lab, "a");
    assert!(
        seen.iter().any(|s| screen_id(s) == "rejoinrace"),
        "the offer was made"
    );
    assert_eq!(
        seen.last().map(screen_id),
        Some("online"),
        "the lobby questions follow"
    );
    lab.wait("the away seat to finish the race", 200, |lab| {
        lab.read("lobby").contains("every person has finished")
    });
    let _ = b.finish(60);
    let (_, ok_b, bad_b) = lab
        .progress("b")
        .expect("the other client logged its hashes");
    assert_eq!(
        (bad_b, ok_b > 1500),
        (0, true),
        "the other client: ok {ok_b} bad {bad_b}"
    );
}

/// A launch after the race has ended makes no offer: the record is deleted, the lobby
/// questions open with the reason.
#[test]
#[ignore = "needs a disc image"]
fn a_launch_after_the_race_has_ended_is_not_offered_it() {
    let Some(image) = image() else {
        return;
    };
    let lab = Lab::new("ended", image, 900);
    let (mut a, mut b) = lab.race();
    a.kill();
    lab.wait("the race to stop at its tick limit", 120, |lab| {
        lab.read("lobby").contains("is over")
    });
    let _ = b.finish(30);
    assert!(lab.record("a").exists(), "the killed game left its seat");
    let mut again = lab.relaunch("a", "until screen.id=online within 3600; ticks 30");
    let status = again.finish(200);
    assert!(
        status.is_some_and(|s| s.success()),
        "the relaunch reached the lobby questions"
    );
    let seen = states(&lab, "a");
    assert!(
        seen.iter().all(|s| screen_id(s) != "rejoinrace"),
        "an ended race was offered"
    );
    assert_eq!(seen.last().map(screen_id), Some("online"));
    assert!(!lab.record("a").exists(), "the stale record is deleted");
}

/// The online room screen pops back to the ONLINE page with the cursor on CREATE GAME, the row
/// that opened it, by the circle and by the right button, and stays gone: the connection is
/// kept, so the second room is made without asking the lobby questions again.
#[test]
#[ignore = "needs a disc image"]
fn the_online_room_pops_back_to_the_row_that_opened_it() {
    let Some(image) = image() else {
        return;
    };
    let lab = Lab::new("room-back", image, 20_000);
    lab.remember_lobby("c");
    let to_the_room = "press cross; until page=race; ticks 20; select launch_race; press cross; \
         until screen=picker; ticks 30; press cross; until screen.id=ship-select; ticks 30; \
         press cross; until screen=join within 900; expect page=online; ticks 60";
    let back_out = "until screen=page; expect page=online; expect focus=online_create; \
         ticks 60; expect screen=page";
    // The three lobby questions open prefilled, so START answers each.
    let mut game = lab.relaunch(
        "c",
        &format!(
            "ticks 10; press start; ticks 10; press start; ticks 10; press start; \
             until screen.id=online within 600; ticks 20; select online_create; {to_the_room}; \
             press circle; {back_out}; {to_the_room}; click right; {back_out}"
        ),
    );
    let status = game.finish(200);
    let log = lab.read("c-again");
    assert!(
        status.is_some_and(|s| s.success()),
        "the walk ran to the end:\n{}",
        &log[log.len().saturating_sub(2000)..]
    );
}

/// CREATE GAME with the RACE page's RULES on FURY and TARGET on 300 makes a room whose race is
/// that: the lobby launches an Eliminator under FURY with the target, from the menus alone. Stills
/// of the page and the room go to `OAG_KEEP_SCRATCH`'s directory.
#[test]
#[ignore = "needs a disc image"]
fn a_room_made_on_the_race_page_with_fury_rules_launches_them() {
    let Some(image) = image() else {
        return;
    };
    let lab = Lab::with_lobby_args("fury-room", image, 300, &["--min-players", "1"]);
    lab.remember_lobby("c");
    let create = lab.dir.join("create.png");
    let shot = lab.dir.join("room.png");
    let mut game = lab.relaunch(
        "c",
        &format!(
            "ticks 10; press start; ticks 10; press start; ticks 10; press start; \
             until screen.id=online within 600; ticks 20; select online_create; press cross; \
             until page=race; ticks 20; set race.mode=eliminator; set race.eliminator_rules=fury; \
             set race.score_target=300; ticks 30; screenshot {}; ticks 20; select launch_race; press cross; \
             until screen=picker; ticks 30; press cross; until screen.id=ship-select; ticks 30; \
             press cross; until screen=join within 900; ticks 3000; \
             screenshot {}; expect focus=start; press cross; \
             until stage=race within 100000; ticks 5",
            create.display(),
            shot.display()
        ),
    );
    let status = game.finish(200);
    let walk = lab.read("c-again");
    assert!(
        status.is_some_and(|s| s.success()),
        "the walk ran to the race:\n{}",
        &walk[walk.len().saturating_sub(3000)..]
    );
    let log = lab.read("lobby");
    let launched = log
        .lines()
        .find(|line| line.contains(" races: "))
        .unwrap_or_default();
    for part in [
        "mode: \"eliminator\"",
        "eliminator_rules: \"fury\"",
        "eliminator_score_target: 300",
    ] {
        assert!(launched.contains(part), "no {part} in {launched:?}");
    }
    // The race this client then loaded from the welcome ends on the picked score.
    let state = states(&lab, "c");
    let race = &state.last().expect("states")["race"];
    assert_eq!(race["mode"].as_str(), Some("eliminator"), "{race}");
    assert_eq!(race["target"].as_u64(), Some(300), "{race}");
    assert!(shot.exists(), "{walk}");
}

/// An untouched TARGET row sends the target it shows, so the room says a number.
#[test]
#[ignore = "needs a disc image"]
fn a_fury_room_made_with_target_untouched_says_the_first_step() {
    let Some(image) = image() else {
        return;
    };
    let lab = Lab::with_lobby_args("fury-default", image, 300, &["--min-players", "1"]);
    lab.remember_lobby("c");
    let mut game = lab.relaunch(
        "c",
        "ticks 10; press start; ticks 10; press start; ticks 10; press start; \
         until screen.id=online within 600; ticks 20; select online_create; press cross; \
         until page=race; ticks 20; set race.mode=eliminator; set race.eliminator_rules=fury; \
         ticks 30; select launch_race; press cross; \
         until screen=picker; ticks 30; press cross; until screen.id=ship-select; ticks 30; \
         press cross; until screen=join within 900; ticks 3000; \
         expect focus=start; press cross; \
         until stage=race within 100000; ticks 5",
    );
    let status = game.finish(200);
    let walk = lab.read("c-again");
    assert!(
        status.is_some_and(|s| s.success()),
        "the walk ran to the race:\n{}",
        &walk[walk.len().saturating_sub(3000)..]
    );
    let log = lab.read("lobby");
    let launched = log
        .lines()
        .find(|line| line.contains(" races: "))
        .unwrap_or_default();
    assert!(
        launched.contains("eliminator_score_target: 200"),
        "{launched:?}"
    );
}

/// CREATE GAME with the RACE page's WEAPONS off makes a Single Race room with none, and the
/// race this client loads from the welcome has none.
#[test]
#[ignore = "needs a disc image"]
fn a_single_race_room_made_with_weapons_off_launches_without_them() {
    let Some(image) = image() else {
        return;
    };
    let lab = Lab::with_lobby_args("unarmed-room", image, 300, &["--min-players", "1"]);
    lab.remember_lobby("c");
    let mut game = lab.relaunch(
        "c",
        "ticks 10; press start; ticks 10; press start; ticks 10; press start; \
         until screen.id=online within 600; ticks 20; select online_create; press cross; \
         until page=race; ticks 20; set race.mode=single_race; set race.weapons=Off; ticks 30; \
         select launch_race; press cross; \
         until screen=picker; ticks 30; press cross; until screen.id=ship-select; ticks 30; \
         press cross; until screen=join within 900; ticks 3000; \
         expect focus=start; press cross; \
         until stage=race within 100000; ticks 5",
    );
    let status = game.finish(200);
    let walk = lab.read("c-again");
    assert!(
        status.is_some_and(|s| s.success()),
        "the walk ran to the race:\n{}",
        &walk[walk.len().saturating_sub(3000)..]
    );
    let log = lab.read("lobby");
    let launched = log
        .lines()
        .find(|line| line.contains(" races: "))
        .unwrap_or_default();
    for part in ["mode: \"single_race\"", "weapons: false"] {
        assert!(launched.contains(part), "no {part} in {launched:?}");
    }
    assert!(walk.contains("weapons off"), "{walk}");
}

/// An Omega room made with the TARGET row untouched says the 200 Omega's slider opens on.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn an_omega_room_made_with_target_untouched_says_its_authored_default() {
    let Some(source) = oag_testdata::exact("data/extracted/ps4") else {
        return;
    };
    let lab = Lab::with_lobby_args(
        "omega-target",
        source,
        300,
        &["--min-players", "1", "--offer-titles-with-official-servers"],
    );
    lab.remember_lobby("c");
    // Omega's main page is columns, which `select` does not cross: MULTIPLAYER is two RIGHTs.
    let script = "boot; until stage=menu within 3000; ticks 60; press right; ticks 30; \
         press right; ticks 30; expect focus=multiplayer; press cross; \
         select multiplayer_online; press cross; \
         ticks 10; press start; ticks 10; press start; ticks 10; press start; \
         until screen.id=online within 600; ticks 20; select online_create; press cross; \
         until page=race; ticks 20; set race.mode=eliminator; ticks 30; select launch_race; press cross; \
         until screen=picker; ticks 30; press cross; until screen.id=ship-select; ticks 30; \
         press cross; until screen=join within 900; ticks 3000; \
         expect focus=start; press cross; \
         until stage=race within 100000; ticks 5";
    let mut game = lab.game("c", "c-again", &["--drive", script]);
    let status = game.finish(300);
    let walk = lab.read("c-again");
    assert!(
        status.is_some_and(|s| s.success()),
        "the walk ran:\n{}",
        &walk[walk.len().saturating_sub(3000)..]
    );
    let log = lab.read("lobby");
    let launched = log
        .lines()
        .find(|line| line.contains(" races: "))
        .unwrap_or_default();
    assert!(
        launched.contains("eliminator_score_target: 200"),
        "{launched:?}\n{walk}"
    );
}

/// An Omega client connects to a lobby that does not offer Omega online and is told so: the
/// room it asks for is refused with the lobby's reason, shown on its ONLINE screen
/// (`OAG_ONLINE_NOT_OFFERED`), and the lobby runs no race.
#[test]
#[ignore = "needs a Pulse disc image and the decrypted PS4 package pair in data/extracted/ps4/"]
fn an_omega_client_of_a_lobby_that_denies_omega_is_told_it_is_not_offered() {
    let (Some(image), Some(omega)) = (image(), oag_testdata::exact("data/extracted/ps4")) else {
        return;
    };
    let mut lab = Lab::with_lobby_args("omega-denied", image, 300, &["--min-players", "1"]);
    lab.game_image = Some(omega);
    lab.remember_lobby("c");
    let shot = lab.dir.join("not-offered.png");
    let script = format!(
        "boot; until stage=menu within 3000; ticks 60; press right; ticks 30; \
         press right; ticks 30; expect focus=multiplayer; press cross; \
         select multiplayer_online; press cross; \
         ticks 10; press start; ticks 10; press start; ticks 10; press start; \
         until screen.id=online within 600; ticks 20; select online_create; press cross; \
         until page=race; ticks 20; select launch_race; press cross; \
         until screen=picker; ticks 30; press cross; until screen.id=ship-select; ticks 30; \
         press cross; ticks 300; screenshot {}; ticks 5",
        shot.display()
    );
    let mut game = lab.game("c", "c-denied", &["--drive", &script]);
    let status = game.finish(300);
    let walk = lab.read("c-denied");
    assert!(
        status.is_some_and(|s| s.success()),
        "the walk ran:\n{}",
        &walk[walk.len().saturating_sub(3000)..]
    );
    assert!(shot.exists(), "no screenshot of the refusal");
    if let Some(keep) = std::env::var_os("OAG_KEEP_SHOT") {
        std::fs::copy(&shot, keep).expect("kept");
    }
    assert!(
        !lab.read("lobby").contains(" races: "),
        "the lobby ran a race"
    );
    assert!(
        lab.read("c-denied").contains("not offered online"),
        "the client never logged the refusal:\n{walk}"
    );
}
