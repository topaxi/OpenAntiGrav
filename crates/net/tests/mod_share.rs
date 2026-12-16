//! A LAN host's mods sent to a joiner, no disc: the exchange with the real lobby over
//! WebTransport, what a joiner refuses from a hostile host, what the host refuses from a
//! joiner, the cache, and every other kind of host refusing the request
//! (`docs/architecture/adr/0118-a-lan-host-sends-its-race-mods.md`).

use std::cell::RefCell;
use std::io::{Cursor, Write};
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use oag_mod::share::{Limits, NotShareable, package};
use oag_net::link::{Link, Loopback};
use oag_net::lobby::Lobby;
use oag_net::mod_share::wire::{Message, Offered, Package};
use oag_net::mod_share::{CHUNK, Cache, Error, MAX_TOTAL, Progress, Shelf, ask, receive};
use oag_net::online::hostkey::PlayerKey;
use oag_net::wire::{Control, PROTOCOL};
use oag_net::wt::{Identity, LinkLimits, Listener, WtLink};
use oag_raceplay::race_mods::mounting::{content_hash, entry};
use oag_replay::{ContentHash, RaceMod};
use oag_testdata::scratch::TempDir;
use web_time::{Duration, Instant};
use zip::write::SimpleFileOptions;

use crate::online::{Lab, thread_runner};
use crate::player_host::{hosted_room_starts_keyed, player_host};

/// A licensed data mod of `id` in a folder, with `ballast` bytes that do not compress, so
/// its package is several chunks.
fn mod_folder(id: &str, license: &str, ballast: usize) -> (TempDir, oag_mod::Mod) {
    let dir = oag_testdata::scratch::dir(&format!("mod-share-{id}"));
    let license = if license.is_empty() {
        String::new()
    } else {
        format!("license = \"{license}\"\n")
    };
    std::fs::write(
        dir.join("oag-mod.toml"),
        format!(
            "toml-schema = {{ location = \"https://openantigrav.pages.dev/mods/schemas/v1/mod.tosd\", version = \"1.0.0\" }}\n\
             [mod]\nid = \"{id}\"\nname = \"Mod {id}\"\nversion = \"1.2.0\"\nauthors = [\"Ada\"]\n\
             description = \"t\"\n{license}\
             [weapon-stats.elimination.leachbeam]\ndamage = 0.2\n"
        ),
    )
    .unwrap();
    std::fs::create_dir_all(dir.join("fallback/wipeout-pulse")).unwrap();
    let mut state = 0x9e37_79b9_7f4a_7c15_u64 ^ id.len() as u64;
    let noise: Vec<u8> = (0..ballast)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 24) as u8
        })
        .collect();
    std::fs::write(dir.join("fallback/wipeout-pulse/ballast.bin"), noise).unwrap();
    let module = oag_mod::Mod::open(&dir).unwrap();
    (dir, module)
}

fn listed(module: &oag_mod::Mod) -> RaceMod {
    entry(module, content_hash(module), Vec::new())
}

fn cache(label: &str) -> (TempDir, Cache) {
    let dir = oag_testdata::scratch::dir(&format!("mod-share-cache-{label}"));
    let cache = Cache::at(dir.join("received"));
    (dir, cache)
}

fn files(cache: &Cache) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(&cache.dir)
        .into_iter()
        .flatten()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// A real lobby that offers `mods`, listening on localhost and polled on a thread.
struct LanHost {
    addr: String,
    hash: [u8; 32],
    names: Arc<std::sync::Mutex<Vec<String>>>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl LanHost {
    fn start(listed: Vec<RaceMod>, installed: Vec<oag_mod::Mod>) -> Self {
        let identity = Identity::self_signed(&[]).unwrap();
        let mut listener = Listener::bind(
            SocketAddr::new(Ipv4Addr::LOCALHOST.into(), 0),
            &identity,
            LinkLimits::RACE,
        )
        .unwrap();
        let addr = format!("127.0.0.1:{}", listener.local_addr().port());
        let names = Arc::new(std::sync::Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let (said, stopped) = (Arc::clone(&names), Arc::clone(&stop));
        let thread = std::thread::spawn(move || {
            let mut lobby = Lobby::new();
            lobby.share(Shelf::new(listed, installed));
            while !stopped.load(Ordering::Relaxed) {
                while let Some(link) = listener.accept() {
                    lobby.join(Box::new(link));
                }
                lobby.poll();
                *said.lock().unwrap() = lobby.names();
                std::thread::sleep(Duration::from_millis(2));
            }
        });
        Self {
            addr,
            hash: identity.hash(),
            names,
            stop,
            thread: Some(thread),
        }
    }

    fn connect(&self) -> WtLink {
        oag_net::wt::connect(&self.addr, self.hash).expect("connects")
    }
}

impl Drop for LanHost {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn answer(link: &mut dyn Link) -> Vec<u8> {
    let until = Instant::now() + Duration::from_secs(20);
    loop {
        if let Some(bytes) = link.recv_reliable() {
            return bytes;
        }
        assert!(link.closed().is_none(), "closed with no answer");
        assert!(Instant::now() < until, "no answer");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn rejected(link: &mut dyn Link) -> String {
    match Control::decode(&answer(link)) {
        Ok(Control::Reject { reason }) => reason,
        other => panic!("not refused: {other:?}"),
    }
}

#[test]
fn a_mod_crosses_on_a_real_connection_whole_and_only_after_it_is_taken() {
    let (_dir, module) = mod_folder("real", "MIT OR Apache-2.0", 3 * CHUNK + 17);
    let host = LanHost::start(vec![listed(&module)], vec![module.clone()]);
    let (_cache_dir, cache) = cache("real");
    let mut link = host.connect();
    let progress = Progress::default();
    let offers = ask(&mut link, &[content_hash(&module)], &progress).expect("offered");
    assert_eq!(offers.len(), 1);
    let package = offers[0].package.expect("a package");
    assert!(package.size > 3 * CHUNK as u64 && !package.code);
    assert_eq!(offers[0].name, "Mod real");
    assert_eq!(offers[0].authors, ["Ada"]);
    // Offered is not sent: a joiner that says no has been given nothing.
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(link.recv_reliable(), None, "nothing before it is taken");
    assert!(!cache.dir.exists(), "nothing written");

    let got = receive(&mut link, &offers, &cache, &progress).expect("received");
    assert_eq!(content_hash(&got[0]), content_hash(&module));
    assert_eq!(progress.percent(), 100);
    assert_eq!(files(&cache).len(), 1);
    let again = cache.lookup(content_hash(&module)).expect("kept");
    assert_eq!(content_hash(&again), content_hash(&module));
    // And the joiner is then an ordinary one.
    link.send_control(&Control::Hello {
        protocol: PROTOCOL,
        name: "bob".into(),
        team: String::new(),
        token: String::new(),
    });
    let until = Instant::now() + Duration::from_secs(10);
    while host.names.lock().unwrap().as_slice() != ["bob"] {
        assert!(Instant::now() < until, "bob waits in the lobby");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn copy_tree(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let at = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &at);
        } else {
            std::fs::copy(entry.path(), at).unwrap();
        }
    }
}

#[test]
fn a_mod_with_a_wasm_module_arrives_whole_and_without_its_build_folders() {
    let Some(manifest) = oag_testdata::exact("assets/mods/examples/gusts/oag-mod.toml") else {
        return;
    };
    let dir = oag_testdata::scratch::dir("mod-share-gusts");
    copy_tree(manifest.parent().unwrap(), &dir);
    // What an author's build leaves beside a module, larger than a package may be.
    std::fs::create_dir_all(dir.join("guest/target")).unwrap();
    let build = std::fs::File::create(dir.join("guest/target/build.rlib")).unwrap();
    build.set_len(Limits::LAN.unpacked + 1).unwrap();
    let module = oag_mod::Mod::open(&dir).unwrap();
    let wasm = module
        .manifest
        .extension
        .as_ref()
        .and_then(|e| e.rules.as_ref())
        .expect("a rules module")
        .module
        .clone();
    let host = LanHost::start(vec![listed(&module)], vec![module.clone()]);
    let (_cache_dir, cache) = cache("gusts");
    let mut link = host.connect();
    let progress = Progress::default();
    let offers = ask(&mut link, &[content_hash(&module)], &progress).expect("offered");
    let package = offers[0].package.expect("a package");
    assert!(package.code, "the question says it holds code");
    let got = receive(&mut link, &offers, &cache, &progress).expect("received");
    assert_eq!(content_hash(&got[0]), content_hash(&module));
    assert_eq!(got[0].read(&wasm).unwrap(), module.read(&wasm).unwrap());
    assert!(
        got[0].names().iter().all(|n| !n.starts_with("guest/")),
        "{:?}",
        got[0].names()
    );
}

#[test]
fn two_joiners_take_the_mods_at_once() {
    let (_a, first) = mod_folder("one", "MIT", 24 * CHUNK);
    let (_b, second) = mod_folder("two-b", "CC-BY-4.0", 8 * CHUNK);
    let host = LanHost::start(
        vec![listed(&first), listed(&second)],
        vec![first.clone(), second.clone()],
    );
    let wanted = [content_hash(&first), content_hash(&second)];
    let start = std::sync::Barrier::new(2);
    std::thread::scope(|scope| {
        for who in ["ann", "ben"] {
            let (host, start, wanted) = (&host, &start, &wanted);
            scope.spawn(move || {
                let (_dir, cache) = cache(who);
                let mut link = host.connect();
                let progress = Progress::default();
                let offers = ask(&mut link, wanted, &progress).expect("offered");
                start.wait();
                let got = receive(&mut link, &offers, &cache, &progress).expect(who);
                let hashes: Vec<ContentHash> = got.iter().map(content_hash).collect();
                assert_eq!(hashes, wanted);
            });
        }
    });
}

#[test]
fn a_joiner_asking_for_what_is_not_listed_is_refused() {
    let (_dir, module) = mod_folder("listed", "MIT", 16);
    let (_other, unlisted) = mod_folder("unlisted-one", "MIT", 16);
    let host = LanHost::start(
        vec![listed(&module)],
        vec![module.clone(), unlisted.clone()],
    );
    let mut link = host.connect();
    let why = ask(&mut link, &[content_hash(&unlisted)], &Progress::default());
    assert_eq!(
        why,
        Err(Error::Host("the host does not list that mod".into()))
    );
    // Taking one with no offer, and one that was not asked for.
    let mut link = host.connect();
    link.send_reliable(Message::Take(content_hash(&module)).encode());
    assert_eq!(rejected(&mut link), "that mod was not on offer");
    let mut link = host.connect();
    ask(&mut link, &[content_hash(&module)], &Progress::default()).expect("offered");
    link.send_reliable(Message::Take(content_hash(&unlisted)).encode());
    assert_eq!(rejected(&mut link), "that mod was not on offer");
}

#[test]
fn a_joiner_takes_only_what_it_asked_for_and_each_once() {
    let (_a, first) = mod_folder("asked", "MIT", 16);
    let (_b, second) = mod_folder("not-asked", "MIT", 16);
    let host = LanHost::start(
        vec![listed(&first), listed(&second)],
        vec![first.clone(), second.clone()],
    );
    // Listed, so the host has it, but not among what this joiner asked for.
    let mut link = host.connect();
    ask(&mut link, &[content_hash(&first)], &Progress::default()).expect("offered");
    link.send_reliable(Message::Take(content_hash(&second)).encode());
    assert_eq!(rejected(&mut link), "that mod was not on offer");

    let mut link = host.connect();
    let offers = ask(&mut link, &[content_hash(&first)], &Progress::default()).expect("offered");
    let (_dir, cache) = cache("twice");
    receive(&mut link, &offers, &cache, &Progress::default()).expect("once");
    link.send_reliable(Message::Take(content_hash(&first)).encode());
    assert_eq!(rejected(&mut link), "that mod was not on offer");
}

#[test]
fn a_mod_without_a_licence_is_refused_by_the_host_and_named() {
    let (_dir, module) = mod_folder("unlicensed", "", 16);
    let host = LanHost::start(vec![listed(&module)], vec![module.clone()]);
    let mut link = host.connect();
    let offers = ask(&mut link, &[content_hash(&module)], &Progress::default()).expect("answers");
    assert_eq!(offers[0].name, "Mod unlicensed");
    assert_eq!(offers[0].package, Err(NotShareable::Licence));
    link.send_reliable(Message::Take(content_hash(&module)).encode());
    assert_eq!(rejected(&mut link), "that mod was not on offer");
}

/// A host that has already said everything it will say, ready for a joiner to read.
fn said(messages: &[Vec<u8>]) -> Loopback {
    let (mut host, joiner) = Loopback::pair();
    for message in messages {
        host.send_reliable(message.clone());
    }
    joiner
}

fn offer_of(module: &oag_mod::Mod, bytes: &[u8]) -> Offered {
    Offered {
        hash: content_hash(module),
        name: module.manifest.name.clone(),
        version: module.manifest.version.to_string(),
        authors: module.manifest.authors.clone(),
        package: Ok(Package {
            size: bytes.len() as u64,
            sha: sha(bytes),
            code: false,
        }),
    }
}

fn sha(bytes: &[u8]) -> [u8; 32] {
    let mut out = [0; 32];
    out.copy_from_slice(ring::digest::digest(&ring::digest::SHA256, bytes).as_ref());
    out
}

fn chunks(hash: ContentHash, bytes: &[u8]) -> Vec<Vec<u8>> {
    bytes
        .chunks(CHUNK)
        .enumerate()
        .map(|(at, data)| {
            Message::Chunk {
                hash,
                offset: (at * CHUNK) as u64,
                data: data.to_vec(),
            }
            .encode()
        })
        .collect()
}

/// What a joiner makes of a host that offers `offer` and then sends `bytes`; nothing may be
/// left in its cache when it refuses.
fn taken(label: &str, offer: &Offered, bytes: &[u8]) -> Result<usize, Error> {
    let mut link = said(&chunks(offer.hash, bytes));
    let (_dir, cache) = cache(label);
    let got = receive(
        &mut link,
        std::slice::from_ref(offer),
        &cache,
        &Progress::default(),
    );
    if got.is_err() {
        assert_eq!(files(&cache), Vec::<String>::new(), "{label}: written");
    }
    got.map(|mods| mods.len())
}

fn refused(got: Result<usize, Error>, why: &str) {
    match got {
        Err(Error::Refused(said)) => assert!(said.contains(why), "{said}"),
        other => panic!("{why}: {other:?}"),
    }
}

#[test]
fn a_joiner_keeps_nothing_that_is_not_what_was_offered() {
    let (_dir, module) = mod_folder("honest", "MIT", 2 * CHUNK);
    let bytes = package(&module, Limits::LAN).unwrap();
    let offer = offer_of(&module, &bytes);
    assert_eq!(taken("honest", &offer, &bytes), Ok(1));

    let mut wrong = bytes.clone();
    let middle = wrong.len() / 2;
    wrong[middle] ^= 1;
    refused(taken("wrong-bytes", &offer, &wrong), "not the ones offered");

    let mut longer = bytes.clone();
    longer.extend_from_slice(&[0; 64]);
    refused(taken("longer", &offer, &longer), "longer than offered");

    let mut claims = offer.clone();
    claims.hash = [7; 32];
    refused(
        taken("content", &claims, &bytes),
        "not the ones the host races",
    );

    let mut renamed = offer.clone();
    renamed.name = "Harmless".into();
    refused(taken("name", &renamed, &bytes), "not what the host said");

    let (_u, unlicensed) = mod_folder("nolicence", "", 16);
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for name in unlicensed.names() {
        writer
            .start_file(&name, SimpleFileOptions::default())
            .unwrap();
        writer
            .write_all(&unlicensed.read(&name).unwrap().unwrap())
            .unwrap();
    }
    let bare = writer.finish().unwrap().into_inner();
    refused(
        taken("unshareable", &offer_of(&unlicensed, &bare), &bare),
        "not one a host may send",
    );
}

#[test]
fn a_package_that_fails_the_checks_is_never_written() {
    let (_dir, module) = mod_folder("traversal", "MIT", 16);
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for name in module.names() {
        writer
            .start_file(&name, SimpleFileOptions::default())
            .unwrap();
        writer
            .write_all(&module.read(&name).unwrap().unwrap())
            .unwrap();
    }
    writer
        .start_file("../../escape", SimpleFileOptions::default())
        .unwrap();
    writer.write_all(b"out").unwrap();
    let bytes = writer.finish().unwrap().into_inner();
    refused(
        taken("traversal", &offer_of(&module, &bytes), &bytes),
        "not a path inside the mod",
    );
}

#[test]
fn a_joiner_refuses_an_offer_before_taking_anything() {
    let asked = [[1; 32]];
    let one = |hash: ContentHash, size: u64| Offered {
        hash,
        name: "x".into(),
        version: "1.0.0".into(),
        authors: Vec::new(),
        package: Ok(Package {
            size,
            sha: [0; 32],
            code: false,
        }),
    };
    let offered = |offers: Vec<Offered>, wanted: &[ContentHash]| {
        let mut link = said(&[Message::Offer(offers).encode()]);
        ask(&mut link, wanted, &Progress::default())
    };
    let why = |got: Result<Vec<Offered>, Error>| got.expect_err("refused").to_string();
    assert!(offered(vec![one([1; 32], 10)], &asked).is_ok());
    assert!(why(offered(vec![one([2; 32], 10)], &asked)).contains("not asked for"));
    assert!(
        why(offered(vec![one([1; 32], 10), one([2; 32], 10)], &asked)).contains("not asked for")
    );
    assert!(why(offered(Vec::new(), &asked)).contains("leaves out"));
    let big = Limits::LAN.package + 1;
    assert!(why(offered(vec![one([1; 32], big)], &asked)).contains("a mod is too large"));
    let three = [[1; 32], [2; 32], [3; 32]];
    let part = MAX_TOTAL / 3 + 1;
    let together = three.iter().map(|&h| one(h, part)).collect();
    assert!(why(offered(together, &three)).contains("the mods are too large"));
}

#[test]
fn a_host_that_quits_halfway_leaves_nothing_behind() {
    let (_dir, module) = mod_folder("halfway", "MIT", 4 * CHUNK);
    let bytes = package(&module, Limits::LAN).unwrap();
    let offer = offer_of(&module, &bytes);
    let (mut host, mut joiner) = Loopback::pair();
    let cut = host.cutter();
    let first = chunks(offer.hash, &bytes).remove(0);
    let (_cache_dir, cache) = cache("halfway");
    let progress = Progress::default();
    let got = std::thread::scope(|scope| {
        let progress = &progress;
        scope.spawn(move || {
            assert!(!answer(&mut host).is_empty(), "the take");
            host.send_reliable(first);
            while progress.received.load(Ordering::Relaxed) == 0 {
                std::thread::sleep(Duration::from_millis(1));
            }
            cut.cut();
        });
        receive(&mut joiner, std::slice::from_ref(&offer), &cache, progress)
    });
    assert!(
        matches!(&got, Err(Error::Host(why)) if why.contains("went away")),
        "{:?}",
        got.map(|m| m.len())
    );
    assert_eq!(files(&cache), Vec::<String>::new());

    // A host that starts its race under the transfer says why.
    let mut link = said(&[Control::Reject {
        reason: "the host started the race".into(),
    }
    .encode()]);
    let got = receive(
        &mut link,
        std::slice::from_ref(&offer),
        &cache,
        &Progress::default(),
    );
    assert_eq!(
        got.map(|m| m.len()),
        Err(Error::Host("the host started the race".into()))
    );
}

#[test]
fn a_cached_mod_is_checked_again_and_the_oldest_leaves_first() {
    let (_a, first) = mod_folder("old", "MIT", CHUNK);
    let (_b, second) = mod_folder("newer", "MIT", CHUNK);
    let (_c, third) = mod_folder("newest1", "MIT", CHUNK);
    let (_dir, mut cache) = cache("budget");
    cache.budget = 5 * CHUNK as u64 / 2;
    let keep = |cache: &Cache, module: &oag_mod::Mod| {
        let bytes = package(module, Limits::LAN).unwrap();
        let offer = offer_of(module, &bytes);
        let mut link = said(&chunks(offer.hash, &bytes));
        receive(&mut link, &[offer], cache, &Progress::default()).expect("kept");
        std::thread::sleep(Duration::from_millis(30));
    };
    keep(&cache, &first);
    keep(&cache, &second);
    // Used again, so `second` is now the older.
    assert!(cache.lookup(content_hash(&first)).is_some());
    keep(&cache, &third);
    assert_eq!(files(&cache).len(), 2);
    assert!(cache.lookup(content_hash(&second)).is_none(), "the oldest");
    assert!(cache.lookup(content_hash(&first)).is_some());
    assert!(cache.lookup(content_hash(&third)).is_some());

    // A file that is no longer what was stored is removed, not mounted.
    for name in files(&cache) {
        let path = cache.dir.join(name);
        let mut bytes = std::fs::read(&path).unwrap();
        bytes.push(0);
        std::fs::write(&path, bytes).unwrap();
    }
    assert!(cache.lookup(content_hash(&first)).is_none());
    assert_eq!(files(&cache).len(), 1, "the one looked up is gone");
}

/// The request as every host that is not a LAN lobby gets it: [`Message::Ask`] as a first
/// message.
fn asks(link: &mut dyn Link) {
    link.send_reliable(Message::Ask(vec![[1; 32]]).encode());
}

#[test]
fn a_race_host_refuses_the_request() {
    // The host `oag-server` runs for a race, and a player-hosted room's.
    let params = crate::loopback::params(1);
    let mut host = oag_net::host::Host::new(crate::loopback::headless(&params), params);
    let (server_end, mut joiner) = Loopback::pair();
    host.join(Box::new(server_end));
    asks(&mut joiner);
    host.poll();
    assert!(rejected(&mut joiner).contains("malformed"));
    assert_eq!(joiner.recv_reliable(), None, "and nothing else");
}

#[test]
fn an_online_lobby_and_a_player_hosted_room_refuse_the_request() {
    let mut lab = Lab::new(thread_runner(60));
    let link = RefCell::new(
        oag_net::wt::connect(&lab.server.local_addr().to_string(), lab.server.cert_hash())
            .expect("connects"),
    );
    asks(&mut *link.borrow_mut());
    let got = RefCell::new(None);
    lab.until("the lobby's answer", |_| {
        let mut link = link.borrow_mut();
        if let Some(bytes) = link.recv_reliable() {
            *got.borrow_mut() = Some(Some(bytes));
        } else if link.closed().is_some() {
            *got.borrow_mut() = Some(None);
        }
        got.borrow().is_some()
    });
    if let Some(Some(bytes)) = got.into_inner() {
        assert!(Message::decode(&bytes).is_err(), "no offer: {bytes:?}");
    }

    let owner = lab.join("owner");
    let guest = lab.join("guest");
    let mut hosting = player_host(60);
    let key = PlayerKey::generate().expect("a key");
    hosted_room_starts_keyed(&mut lab, owner, guest, &mut hosting, &key);
    let mut link = oag_net::wt::connect(&format!("127.0.0.1:{}", hosting.port()), hosting.hash())
        .expect("connects");
    asks(&mut link);
    let why = rejected(&mut link);
    assert!(why.contains("malformed"), "{why}");
}
