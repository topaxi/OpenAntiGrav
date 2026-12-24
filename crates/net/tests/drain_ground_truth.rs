//! A lobby asked to stop, as an operator runs it: the real `oag-server lobby` process with a
//! real `oag-server race` child, signalled with `kill`
//! (`docs/networking/online-lobby.md`, part 15). Linux only: the children are read from
//! `/proc`.

use std::io::BufRead;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use oag_net::client::Client;
use oag_net::link::Link;
use oag_net::online::client::{Handoff, LobbyClient};
use oag_net::online::rooms::closing::CLOSING;
use oag_net::wire::online::{Edition, Phase, Refusal, RoomSettings};

use crate::net_ground_truth::{IMAGE, params, race_room, server_copy};
use crate::online::{Lab, settings, thread_runner};
use crate::pki::localhost;

/// The lobby process, everything it printed, and the people connected to it.
pub(crate) struct Lobby {
    pub(crate) child: Child,
    said: Arc<Mutex<Vec<String>>>,
    addr: std::net::SocketAddr,
    hash: [u8; 32],
    titles: [Edition; 1],
    pub(crate) people: Vec<LobbyClient>,
    source: String,
    _server: oag_testdata::scratch::TempDir,
}

impl Drop for Lobby {
    fn drop(&mut self) {
        // A failed test: the race child ends with its lobby's standard input.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Lobby {
    /// `None` without the disc image. The lobby stays in the test's process group, so a test
    /// that is cancelled takes it along.
    pub(crate) fn start(tag: &str, more: &[&str]) -> Option<Self> {
        Self::start_in(tag, more, false)
    }

    /// [`Self::start`]; with `own_group` the lobby leads a process group of its own, so a test
    /// can signal the group as a terminal's Ctrl-C does.
    fn start_in(tag: &str, more: &[&str], own_group: bool) -> Option<Self> {
        let image = oag_testdata::image(IMAGE)?;
        let source = image.display().to_string();
        let server = server_copy(tag);
        let any = std::net::SocketAddr::new(localhost(), 0).to_string();
        let mut command = Command::new(&*server);
        command
            .args(["lobby", "--image", &source])
            .args(["--listen", &any, "--race-listen", &any])
            .args([
                "--countdown-ms",
                "200",
                "--max-ticks",
                "9000",
                "--seed",
                "1",
            ])
            .args(more)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if own_group {
            command.process_group(0);
        }
        let mut child = oag_testdata::exec::spawn(&mut command).expect("the lobby starts");
        let said = Arc::new(Mutex::new(Vec::<String>::new()));
        let errors = std::io::BufReader::new(child.stderr.take().expect("piped"));
        let hear = said.clone();
        std::thread::spawn(move || {
            for line in errors.lines().map_while(Result::ok) {
                hear.lock().expect("log").push(line);
            }
        });
        let mut lines = std::io::BufReader::new(child.stdout.take().expect("piped")).lines();
        let (mut addr, mut hash) = (None, None);
        while addr.is_none() || hash.is_none() {
            let line = lines.next().expect("the lobby is up").expect("a line");
            if let Some(a) = line.strip_prefix("lobby listening on ") {
                addr = Some(a.parse().expect("an address"));
            } else if let Some(h) = line.strip_prefix("lobby cert-hash ") {
                hash = Some(oag_net::wt::parse_hash(h).expect("hash"));
            }
        }
        let hear = said.clone();
        std::thread::spawn(move || {
            for line in lines.map_while(Result::ok) {
                hear.lock().expect("log").push(line);
            }
        });
        let opened = oag_source::title::open_source(&source, Vec::new(), Vec::new())
            .expect("the image opens");
        let titles = [Edition {
            flies: Vec::new(),
            family: String::new(),
            mods: Vec::new(),
            installed: Vec::new(),
            runs_code: Vec::new(),
            title: opened.title.name.to_string(),
            platform: opened.archives.layout.platform.to_string(),
            content: oag_net::discovery::NO_MODS,
            build: oag_net::BUILD_VERSION.to_string(),
        }];
        Some(Self {
            child,
            said,
            addr: addr.expect("addr"),
            hash: hash.expect("hash"),
            titles,
            people: Vec::new(),
            source,
            _server: server,
        })
    }

    pub(crate) fn join(&mut self, name: &str) -> usize {
        let link =
            oag_net::wt::connect(&self.addr.to_string(), self.hash).expect("connects to the lobby");
        self.people.push(LobbyClient::connect(
            Box::new(link) as Box<dyn Link>,
            name,
            &self.titles,
            "",
        ));
        self.people.len() - 1
    }

    pub(crate) fn pump(&mut self, what: &str, done: impl Fn(&[LobbyClient]) -> bool) {
        let started = Instant::now();
        while !done(&self.people) {
            assert!(
                started.elapsed() < Duration::from_secs(120),
                "stalled waiting for {what}:\n{}",
                self.log()
            );
            for person in &mut self.people {
                let _ = person.poll();
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// A room of `owner` and `guest`, both ready.
    pub(crate) fn ready_room(&mut self, owner: usize, guest: usize) {
        self.people[owner].create(RoomSettings {
            legs: Vec::new(),
            title: "Wipeout Pulse".into(),
            track: params().track,
            class: "VENOM".into(),
            mode: "single_race".into(),
            max_players: 2,
            opponents: true,
            laps: 1,
            no_barrel_rolls: false,
            pilot_assist: false,
            weapons: false,
            zone_target: 0,
            eliminator_rules: String::new(),
            eliminator_score_target: 0,
            eliminator_kill_target: 0,
        });
        self.pump("the room", |p| p[owner].room.is_some());
        let room = self.people[owner].room.as_ref().expect("room").id;
        self.people[guest].join(room);
        self.pump("the join", |p| p[guest].room.is_some());
        self.people[owner].ready("Feisar", true, oag_physics::pilot_assist::Level::Off);
        self.people[guest].ready("Qirex", true, oag_physics::pilot_assist::Level::Off);
        self.pump("both ready", |p| {
            p[owner]
                .room
                .as_ref()
                .is_some_and(|r| r.members.iter().all(|m| m.ready))
        });
    }

    /// The race child of Ada and Bob's room up and waiting for them.
    pub(crate) fn race_up(&mut self) -> Vec<Handoff> {
        let (ada, bob) = (self.join("Ada"), self.join("Bob"));
        self.ready_room(ada, bob);
        self.people[ada].start();
        self.pump("the hand-offs", |p| {
            p[ada].has_handoff() && p[bob].has_handoff()
        });
        [ada, bob]
            .iter()
            .map(|&who| self.people[who].take_handoff().expect("handoff"))
            .collect()
    }

    pub(crate) fn log(&self) -> String {
        self.said.lock().expect("log").join("\n")
    }

    pub(crate) fn logged(&self, what: &str) -> bool {
        self.log().contains(what)
    }

    pub(crate) fn wait_for_log(&self, what: &str) {
        let started = Instant::now();
        while !self.logged(what) {
            assert!(
                started.elapsed() < Duration::from_secs(10),
                "the lobby never said {what:?}:\n{}",
                self.log()
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    pub(crate) fn signal(&self, signal: &str) {
        kill(signal, &self.child.id().to_string());
    }

    /// What `kill -signal -- -group` does: every process of the lobby's group.
    fn signal_group(&self, signal: &str) {
        kill(signal, &format!("-{}", self.child.id()));
    }

    /// Waits for the lobby to exit, and says with what code.
    pub(crate) fn exit(&mut self, within: Duration) -> Option<i32> {
        let started = Instant::now();
        loop {
            if let Some(status) = self.child.try_wait().expect("waits") {
                return status.code();
            }
            assert!(
                started.elapsed() < within,
                "the lobby is still running:\n{}",
                self.log()
            );
            for person in &mut self.people {
                let _ = person.poll();
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// The race children running now, with their process groups.
    fn race_children(&self) -> Vec<(u32, u32)> {
        let lobby = self.child.id();
        std::fs::read_dir("/proc")
            .expect("/proc")
            .filter_map(|entry| entry.ok()?.file_name().to_str()?.parse::<u32>().ok())
            .filter_map(|pid| {
                let (state, parent, group) = stat(pid)?;
                (parent == lobby && state != 'Z').then_some((pid, group))
            })
            .collect()
    }
}

fn kill(signal: &str, target: &str) {
    let done = Command::new("kill")
        .args([&format!("-{signal}"), "--", target])
        .status()
        .expect("kill runs");
    assert!(done.success(), "kill -{signal} {target}");
}

/// A process's state, parent and group; `None` once it is gone.
fn stat(pid: u32) -> Option<(char, u32, u32)> {
    let text = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let mut fields = text.rsplit_once(") ")?.1.split(' ');
    let state = fields.next()?.chars().next()?;
    let parent = fields.next()?.parse().ok()?;
    let group = fields.next()?.parse().ok()?;
    Some((state, parent, group))
}

fn running(pid: u32) -> bool {
    stat(pid).is_some_and(|(state, _, _)| state != 'Z')
}

/// No disc: the service in this process, finished right after it spoke.
#[test]
fn what_a_closing_lobby_said_last_arrives_before_its_links_close() {
    let mut lab = Lab::new(thread_runner(60));
    let who = lab.join("Ada");
    lab.people[who].create(settings());
    lab.until("the room", |lab| lab.people[who].room.is_some());
    let Lab {
        mut server,
        mut people,
        ..
    } = lab;
    server.begin_closing();
    server.finish();
    let started = Instant::now();
    while people[who].poll().is_ok() {
        assert!(started.elapsed() < Duration::from_secs(10), "still open");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(
        people[who].room.as_ref().map(|r| r.note.as_str()),
        Some(CLOSING)
    );
}

#[test]
#[ignore = "needs a disc image"]
fn a_stop_during_a_race_lets_it_finish_starts_no_other_and_exits_cleanly() {
    let Some(mut lobby) = Lobby::start("drain", &[]) else {
        return;
    };
    let handoffs = lobby.race_up();
    let (cy, dee) = (lobby.join("Cy"), lobby.join("Dee"));
    lobby.ready_room(cy, dee);
    lobby.people[cy].start();
    lobby.pump("the second room in line", |p| {
        p[cy]
            .room
            .as_ref()
            .is_some_and(|r| matches!(r.phase, Phase::Queued { .. }))
    });
    let children = lobby.race_children();
    let [(child, group)] = children[..] else {
        panic!("one race child, not {children:?}");
    };
    let (_, _, lobbys) = stat(lobby.child.id()).expect("the lobby runs");
    assert_ne!(
        group, lobbys,
        "the race is outside the lobby's process group"
    );

    let source = lobby.source.clone();
    let hash = lobby.hash;
    let racing =
        std::thread::spawn(move || race_room(&handoffs, ["Ada", "Bob"], &source, hash, true));
    lobby.signal("TERM");
    lobby.wait_for_log("stopping: no new race starts");
    // The room in line goes back to open and reads why; its START is refused.
    lobby.pump("the queued room to open", |p| {
        p[cy]
            .room
            .as_ref()
            .is_some_and(|r| r.phase == Phase::Open && r.note == CLOSING)
    });
    lobby.people[cy].start();
    lobby.pump("the refusal", |p| p[cy].refused.is_some());
    assert_eq!(
        lobby.people[cy].refused.take(),
        Some((Refusal::Closing, CLOSING.to_string()))
    );
    let late = lobby.join("Eve");
    lobby.pump("a late arrival's refusal", |p| p[late].refused.is_some());
    assert_eq!(
        lobby.people[late].refused.as_ref().map(|r| r.0),
        Some(Refusal::Closing)
    );
    // A group-wide signal, as systemd's default sends, must not cut the race either.
    kill("TERM", &child.to_string());
    std::thread::sleep(Duration::from_millis(500));
    assert!(running(child), "the race child swallows the signal");

    let started = Instant::now();
    while !racing.is_finished() {
        assert!(
            started.elapsed() < Duration::from_secs(240),
            "the race stalled"
        );
        for person in &mut lobby.people {
            let _ = person.poll();
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let board = racing
        .join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
        .expect("the race ran to a result");
    assert_eq!(
        lobby.exit(Duration::from_secs(20)),
        Some(0),
        "{}",
        lobby.log()
    );
    assert!(!running(child), "no child left");
    // What the lobby said last still reached both, after the process is gone.
    lobby.pump("the board in both rooms", |p| {
        p[..2].iter().all(|c| {
            c.room
                .as_ref()
                .is_some_and(|r| r.phase == Phase::Open && r.board == board && r.note == CLOSING)
        })
    });
    assert!(lobby.logged("no race is running"), "{}", lobby.log());
}

#[test]
#[ignore = "needs a disc image"]
fn a_second_stop_ends_a_race_at_once_with_no_child_left() {
    let Some(mut lobby) = Lobby::start_in("drain-twice", &[], true) else {
        return;
    };
    let _handoffs = lobby.race_up();
    let children = lobby.race_children();
    let [(child, _)] = children[..] else {
        panic!("one race child, not {children:?}");
    };
    // As a terminal's Ctrl-C: to the whole group.
    lobby.signal_group("INT");
    lobby.wait_for_log("stopping: no new race starts");
    std::thread::sleep(Duration::from_secs(1));
    assert!(running(child), "one Ctrl-C leaves the race running");
    assert!(lobby.child.try_wait().expect("waits").is_none());
    lobby.signal_group("INT");
    assert_eq!(
        lobby.exit(Duration::from_secs(10)),
        Some(1),
        "{}",
        lobby.log()
    );
    assert!(!running(child), "no child left");
    assert!(lobby.logged("asked again"), "{}", lobby.log());
}

#[test]
#[ignore = "needs a disc image"]
fn the_drain_limit_ends_a_race_with_no_child_left() {
    let Some(mut lobby) = Lobby::start("drain-limit", &["--drain-timeout", "2"]) else {
        return;
    };
    let _handoffs = lobby.race_up();
    let children = lobby.race_children();
    let [(child, _)] = children[..] else {
        panic!("one race child, not {children:?}");
    };
    let asked = Instant::now();
    lobby.signal("TERM");
    assert_eq!(
        lobby.exit(Duration::from_secs(20)),
        Some(1),
        "{}",
        lobby.log()
    );
    assert!(
        asked.elapsed() >= Duration::from_secs(2),
        "not before the limit"
    );
    assert!(!running(child), "no child left");
    assert!(lobby.logged("drain limit of 2s"), "{}", lobby.log());
}

#[test]
#[ignore = "needs a disc image"]
fn a_lobby_killed_outright_leaves_no_child_behind() {
    let Some(mut lobby) = Lobby::start("drain-killed", &[]) else {
        return;
    };
    let _handoffs = lobby.race_up();
    let children = lobby.race_children();
    let [(child, _)] = children[..] else {
        panic!("one race child, not {children:?}");
    };
    lobby.signal("KILL");
    let started = Instant::now();
    while running(child) {
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "the race child outlived its lobby"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// One race process killed outright ends that race alone: the other is flown to its end, the
/// lobby goes on answering, and the freed place goes to the room in line.
#[test]
#[ignore = "needs a disc image"]
fn a_race_process_killed_outright_takes_only_its_own_race_with_it() {
    let Some(mut lobby) = Lobby::start("drain-one-killed", &["--race-slots", "2"]) else {
        return;
    };
    let names = ["Ada", "Bob", "Cy", "Dee", "Eve", "Fay"];
    let who = names.map(|name| lobby.join(name));
    for owner in [0, 2, 4] {
        lobby.ready_room(who[owner], who[owner + 1]);
        lobby.people[who[owner]].start();
        lobby.pump("the start heard", |p| {
            p[owner]
                .room
                .as_ref()
                .is_some_and(|r| r.phase != Phase::Open)
        });
    }
    lobby.pump("the hand-offs", |p| {
        p[..4].iter().all(LobbyClient::has_handoff)
    });
    let handoffs: Vec<Handoff> = (0..4)
        .map(|i| lobby.people[i].take_handoff().expect("handoff"))
        .collect();
    let in_line = |p: &[LobbyClient]| p[4].room.as_ref().map(|r| r.phase);
    assert_eq!(
        in_line(&lobby.people),
        Some(Phase::Queued { position: 1 }),
        "both places are taken"
    );

    let children = lobby.race_children();
    assert_eq!(children.len(), 2, "{children:?}");
    kill("KILL", &children[0].0.to_string());
    lobby.pump("one room back open and the third handed off", |p| {
        let open = [0, 2]
            .iter()
            .filter(|&&i| p[i].room.as_ref().is_some_and(|r| r.phase == Phase::Open))
            .count();
        open == 1 && p[4].has_handoff() && p[5].has_handoff()
    });
    let spared = usize::from(
        lobby.people[0]
            .room
            .as_ref()
            .is_some_and(|r| r.phase == Phase::Open),
    ) * 2;
    lobby.join("Guy");
    lobby.pump("the lobby answers", |p| p[6].welcomed());

    let (hash, source) = (lobby.hash, lobby.source.clone());
    let seats = handoffs[spared..spared + 2].to_vec();
    let spared_names = [names[spared], names[spared + 1]];
    let board = std::thread::scope(|scope| {
        let race = scope.spawn(|| race_room(&seats, spared_names, &source, hash, true));
        while !race.is_finished() {
            for person in &mut lobby.people {
                let _ = person.poll();
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        race.join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    });
    assert!(board.is_some(), "the other race finished:\n{}", lobby.log());
}

/// The race process ends as soon as it gives a load up: what it told the games has left it by
/// then, or they stand on RECONNECTING until their own timeout.
#[test]
#[ignore = "needs a disc image"]
fn a_race_process_that_gives_a_load_up_tells_the_games_before_it_exits() {
    let Some(mut lobby) = Lobby::start("drain-unloaded", &["--join-timeout", "2"]) else {
        return;
    };
    let mut games: Vec<Client> = lobby
        .race_up()
        .iter()
        .zip(["Ada", "Bob"])
        .map(|(handoff, name)| {
            let to = std::net::SocketAddr::new(localhost(), handoff.port).to_string();
            let link = oag_net::wt::connect(&to, handoff.cert_hash).expect("the race answers");
            Client::connect_seat(Box::new(link), name, "", &handoff.token)
        })
        .collect();
    let started = Instant::now();
    for game in &mut games {
        while game.poll_welcome().expect("welcomed").is_none() {
            assert!(started.elapsed() < Duration::from_secs(10), "no welcome");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    for game in &mut games {
        while !matches!(game.phase(), oag_net::client::Phase::Over(_)) {
            assert!(
                started.elapsed() < Duration::from_secs(10),
                "never told, {:?}:\n{}",
                game.phase(),
                lobby.log()
            );
            game.poll();
            std::thread::sleep(Duration::from_millis(5));
        }
        let oag_net::client::Phase::Over(why) = game.phase() else {
            unreachable!()
        };
        assert!(why.contains("not everyone loaded"), "{why}");
    }
}
