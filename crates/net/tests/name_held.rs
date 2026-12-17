//! A name after the game that had it goes away, and who may take it back
//! (`docs/networking/online-lobby.md`, part 12). The leaving games are real client processes:
//! this test binary run again as the client.

use std::io::{BufRead, Write};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use oag_net::link::Link;
use oag_net::online::client::LobbyClient;
use oag_net::online::hostkey::{PlayerKey, hello_statement};
use oag_net::wire::online::{Message, Refusal};

use crate::online::{Lab, edition, thread_runner};

/// The environment variable that makes [`client_process`] a client:
/// `addr cert-hash mode key`.
const AS_CLIENT: &str = "OAG_NAME_CLIENT";

/// Well under the transport's idle timeout (30 s), well over a slow machine's handshake.
const AT_ONCE: Duration = Duration::from_secs(10);

/// How the client process leaves.
#[derive(Debug, Clone, Copy)]
enum Leaves {
    /// Its main returns with a thread still holding the link, as `--online` does.
    Returns,
    /// [`Self::Returns`] after joining room 1 and saying ready.
    Seated,
    /// Killed: the process says nothing more.
    Killed,
    /// Frozen: the network goes quiet while the process lives.
    Frozen,
}

fn key_from(hex: &str) -> PlayerKey {
    let bytes: Vec<u8> = (0..hex.len() / 2)
        .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).expect("hex"))
        .collect();
    PlayerKey::from_pkcs8(&bytes).expect("a key")
}

fn dial(lab: &Lab) -> Box<dyn Link> {
    Box::new(
        oag_net::wt::connect(&lab.server.local_addr().to_string(), lab.server.cert_hash())
            .expect("connects to the lobby"),
    )
}

/// `Ada` on `link`, signing with `key` when there is one.
fn ada(link: Box<dyn Link>, key: Option<&PlayerKey>) -> LobbyClient {
    let editions = [edition()];
    match key {
        Some(key) => LobbyClient::connect_signed(link, "Ada", &editions, "", key),
        None => LobbyClient::connect(link, "Ada", &editions, ""),
    }
}

/// Run only by the other tests of this file, as their client.
#[test]
fn client_process() {
    let Ok(said) = std::env::var(AS_CLIENT) else {
        return;
    };
    let words: Vec<&str> = said.split(' ').collect();
    let [addr, hash, mode, key] = words[..] else {
        panic!("{said:?}");
    };
    let hash = oag_net::wt::parse_hash(hash).expect("hex");
    let key = (key != "-").then(|| key_from(key));
    let link = Box::new(oag_net::wt::connect(addr, hash).expect("connects"));
    let mut client = ada(link, key.as_ref());
    let started = Instant::now();
    while !client.welcomed() {
        client.poll().expect("the lobby is there");
        assert!(started.elapsed() < Duration::from_secs(30), "no welcome");
        std::thread::sleep(Duration::from_millis(5));
    }
    println!("\nwelcomed");
    std::io::stdout().flush().expect("flushes");
    if mode == "seated" {
        client.join(1);
        while client.room.is_none() {
            client.poll().expect("joins");
            std::thread::sleep(Duration::from_millis(5));
        }
        client.ready("Qirex", true, oag_physics::pilot_assist::Level::Off);
    }
    std::thread::spawn(move || {
        while client.poll().is_ok() {
            std::thread::sleep(Duration::from_millis(20));
        }
    });
    if mode != "stays" {
        // What the game's `main` does on the way out.
        std::io::stdin()
            .read_line(&mut String::new())
            .expect("told");
        oag_net::wt::shutdown();
        return;
    }
    std::thread::sleep(Duration::from_secs(120));
}

struct Game(Child);

impl Drop for Game {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A welcomed client process named `Ada`.
fn game(lab: &mut Lab, leaves: Leaves, key: Option<&PlayerKey>) -> Game {
    let mode = match leaves {
        Leaves::Returns => "returns",
        Leaves::Seated => "seated",
        Leaves::Killed | Leaves::Frozen => "stays",
    };
    let mut command = Command::new(std::env::current_exe().expect("this binary"));
    command
        .args(["name_held::client_process", "--exact", "--nocapture"])
        .env(
            AS_CLIENT,
            format!(
                "{} {} {mode} {}",
                lab.server.local_addr(),
                lab.server.cert_hash_hex(),
                key.map_or_else(|| "-".to_string(), |k| oag_net::wt::hex(k.pkcs8())),
            ),
        )
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());
    let mut child = command.spawn().expect("the client starts");
    let lines = std::io::BufReader::new(child.stdout.take().expect("piped")).lines();
    let (said, welcomed) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for line in lines.map_while(Result::ok) {
            if line == "welcomed" {
                let _ = said.send(());
            }
        }
    });
    let game = Game(child);
    let started = Instant::now();
    while welcomed.try_recv().is_err() {
        assert!(started.elapsed() < Duration::from_secs(60), "no welcome");
        lab.pump();
    }
    game
}

/// Makes the process leave as `leaves` says; the handle keeps a frozen one frozen.
fn leave(lab: &mut Lab, mut game: Game, leaves: Leaves) -> Game {
    match leaves {
        Leaves::Returns | Leaves::Seated => {
            writeln!(game.0.stdin.as_mut().expect("piped")).expect("told");
            let started = Instant::now();
            while game.0.try_wait().expect("waits").is_none() {
                assert!(started.elapsed() < Duration::from_secs(30), "still running");
                lab.pump();
            }
        }
        Leaves::Killed => {
            game.0.kill().expect("killed");
            game.0.wait().expect("reaped");
        }
        Leaves::Frozen => {
            let done = Command::new("kill")
                .args(["-STOP", &game.0.id().to_string()])
                .status()
                .expect("kill runs");
            assert!(done.success());
        }
    }
    game
}

/// Pumps until `client` is welcomed (`None`) or refused.
fn answer(lab: &mut Lab, client: &mut LobbyClient) -> Option<Refusal> {
    let started = Instant::now();
    loop {
        lab.pump();
        let lost = client.poll().is_err();
        if client.welcomed() {
            return None;
        }
        if let Some((code, _)) = client.refused {
            return Some(code);
        }
        assert!(!lost, "closed without a word");
        assert!(started.elapsed() < Duration::from_secs(10), "no answer");
    }
}

#[test]
fn a_game_that_quits_frees_its_name_at_once_key_or_not() {
    let mut lab = Lab::new(thread_runner(60));
    let gone = game(&mut lab, Leaves::Returns, None);
    let since = Instant::now();
    let _gone = leave(&mut lab, gone, Leaves::Returns);
    while lab.server.connected() > 0 {
        assert!(since.elapsed() < AT_ONCE, "the lobby still holds them");
        lab.pump();
    }
    let mut again = ada(dial(&lab), None);
    assert_eq!(answer(&mut lab, &mut again), None);
}

/// Seated in a race, a lost link keeps its person for `SEAT_GRACE`; a game that quit is not
/// coming back on it.
#[test]
fn a_seated_game_that_quits_frees_its_name_at_once() {
    let mut lab = Lab::new(thread_runner(600));
    let bob = lab.join("Bob");
    lab.people[bob].create(crate::online::settings());
    lab.until("the room", |lab| lab.people[bob].room.is_some());
    let gone = game(&mut lab, Leaves::Seated, None);
    lab.until("the join", |lab| {
        lab.people[bob]
            .room
            .as_ref()
            .is_some_and(|r| r.members.len() == 2)
    });
    lab.people[bob].ready("Feisar", true, oag_physics::pilot_assist::Level::Off);
    lab.until("both ready", |lab| {
        lab.people[bob]
            .room
            .as_ref()
            .is_some_and(|r| r.members.iter().all(|m| m.ready))
    });
    lab.people[bob].start();
    lab.until("the hand-off", |lab| lab.people[bob].has_handoff());
    let since = Instant::now();
    let _gone = leave(&mut lab, gone, Leaves::Seated);
    while lab.server.connected() > 1 {
        assert!(since.elapsed() < AT_ONCE, "the seat still holds them");
        lab.pump();
    }
    let mut again = ada(dial(&lab), None);
    assert_eq!(answer(&mut lab, &mut again), None);
}

/// The relaunched game of a player whose first one was killed, or lost the network: its own
/// key takes the name, a stranger without it does not.
#[cfg(unix)]
#[test]
fn a_killed_or_cut_off_game_gets_its_name_back_with_its_own_key_alone() {
    for leaves in [Leaves::Killed, Leaves::Frozen] {
        let mut lab = Lab::new(thread_runner(60));
        let key = PlayerKey::generate().expect("a key");
        let first = game(&mut lab, leaves, Some(&key));
        let _first = leave(&mut lab, first, leaves);
        let mut unsigned = ada(dial(&lab), None);
        assert_eq!(
            answer(&mut lab, &mut unsigned),
            Some(Refusal::BadName),
            "{leaves:?}"
        );
        let since = Instant::now();
        let mut again = ada(dial(&lab), Some(&key));
        assert_eq!(answer(&mut lab, &mut again), None, "{leaves:?}");
        assert!(
            since.elapsed() < AT_ONCE,
            "{leaves:?}: {:?}",
            since.elapsed()
        );
        lab.until("the old session gone", |lab| lab.server.connected() == 1);
    }
}

/// A seat keeps a dropped person for `SEAT_GRACE`: their relaunched game is not held by it,
/// and takes nothing of the old session with it.
#[test]
fn a_seated_player_relaunched_takes_the_name_and_inherits_nothing() {
    let mut lab = Lab::new(thread_runner(600));
    let key = PlayerKey::generate().expect("a key");
    let mut first = ada(dial(&lab), Some(&key));
    assert_eq!(answer(&mut lab, &mut first), None);
    lab.people.push(first);
    let bob = lab.join("Bob");
    lab.room_starts(0, bob, ["Feisar", "Qirex"]);
    lab.until("the hand-offs", |lab| lab.people[0].has_handoff());
    // Their link stays open and unread: to the lobby, a player whose network went.
    let mut again = ada(dial(&lab), Some(&key));
    assert_eq!(answer(&mut lab, &mut again), None);
    for _ in 0..50 {
        lab.pump();
        again.poll().expect("open");
    }
    assert!(again.take_handoff().is_none(), "no seat token is given out");
    assert!(again.room.is_none(), "no room is inherited");
    assert_eq!(lab.server.connected(), 2);
}

/// A relaunch the lobby would refuse (another build) costs the player their first session
/// nothing.
#[test]
fn a_refused_relaunch_leaves_the_earlier_session_alone() {
    let mut lab = Lab::new(thread_runner(60));
    let key = PlayerKey::generate().expect("a key");
    let mut first = ada(dial(&lab), Some(&key));
    assert_eq!(answer(&mut lab, &mut first), None);
    let mut other_build = edition();
    other_build.build = "another".into();
    let mut again = LobbyClient::connect_signed(dial(&lab), "Ada", &[other_build], "", &key);
    assert_eq!(answer(&mut lab, &mut again), Some(Refusal::Version));
    for _ in 0..20 {
        lab.pump();
    }
    first.poll().expect("still connected");
    assert_eq!(lab.server.connected(), 1);
}

/// Everything a stranger can send with what they can learn of a player: the public key (which a
/// room's race job holds), and a proof that player made on their own connection.
#[test]
fn a_stranger_with_a_players_public_key_disturbs_nobody() {
    let mut lab = Lab::new(thread_runner(60));
    let victim = PlayerKey::generate().expect("a key");
    let link = dial(&lab);
    let captured = victim.sign(&hello_statement(
        &link.channel_binding().expect("a binding"),
        "Ada",
    ));
    let mut first = ada(link, Some(&victim));
    assert_eq!(answer(&mut lab, &mut first), None);
    lab.people.push(first);
    lab.people[0].create(crate::online::settings());
    lab.until("the room", |lab| lab.people[0].room.is_some());
    let room = lab.people[0].room.clone();

    let attacker = PlayerKey::generate().expect("a key");
    let mut unsigned = LobbyClient::connect_keyed(
        dial(&lab),
        "Ada",
        std::slice::from_ref(&edition()),
        "",
        victim.public(),
    );
    assert_eq!(answer(&mut lab, &mut unsigned), Some(Refusal::BadName));
    let mut own_key = ada(dial(&lab), Some(&attacker));
    assert_eq!(answer(&mut lab, &mut own_key), Some(Refusal::BadName));
    for (what, proof) in [
        ("a proof made on another connection", captured),
        ("a proof by another key", attacker.sign(b"oag")),
    ] {
        let mut link = dial(&lab);
        link.send_lobby(&Message::hello(
            "Ada",
            &[edition()],
            "",
            victim.public(),
            proof,
        ));
        let started = Instant::now();
        let answered = loop {
            lab.pump();
            if let Some(message) = link.recv_lobby() {
                break message.expect("parses");
            }
            assert!(started.elapsed() < Duration::from_secs(10), "no answer");
        };
        assert!(
            matches!(
                answered,
                Message::Rejected {
                    code: Refusal::BadName,
                    ..
                }
            ),
            "{what}: {answered:?}"
        );
    }
    for _ in 0..50 {
        lab.pump();
    }
    lab.people[0].poll().expect("still connected");
    assert_eq!(lab.people[0].room, room, "their room is as it was");
    assert_eq!(lab.people[0].left, None);
    assert_eq!(lab.server.connected(), 1);
}
