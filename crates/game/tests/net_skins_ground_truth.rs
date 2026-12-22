//! A network race wears every person's skin on every machine, on HD's disc and on Omega's: a
//! LAN host and a joiner each say hello with their own skin, and each machine's loaded race paints
//! slot 0 and slot 1 the same way (`docs/formats/race-setup.md`, "HD-era model unlocks"). A room
//! HD and 2048 share does too, each off its own files.

use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::time::{Duration, Instant};

use oag_game::mods::Mods;
use oag_game::net_play::{NetPlay, Pending};
use oag_game::online_screen::Held;
use oag_net::lan::{Config, Hosted};
use oag_net::wire::{Pick, RaceParams};
use oag_title::cross_play::Half;

fn welcomed(pending: &mut Pending) -> NetPlay {
    let until = Instant::now() + Duration::from_secs(120);
    loop {
        if let Some(net) = pending.poll().expect("welcomed") {
            return net;
        }
        assert!(Instant::now() < until, "no welcome");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A hash of the texels of every texture each slot's hull binds.
fn paint(options: &oag_raceplay::Options) -> Vec<Vec<u64>> {
    oag_raceplay::load(options)
        .expect("the race loads")
        .liveries
        .iter()
        .map(|livery| {
            livery
                .hull
                .textures
                .iter()
                .flatten()
                .map(|texture| {
                    let mut hasher = DefaultHasher::new();
                    texture.to_rgba().expect("decodes").hash(&mut hasher);
                    hasher.finish()
                })
                .collect()
        })
        .collect()
}

/// What each machine (the host, then the joiner) is told to paint and paints, from a lobby
/// in which the two, on their own titles, asked for `picks`.
fn race_of(
    on: [(&'static oag_title::Title, &str); 2],
    mods: &Mods,
    picks: [Pick<'_>; 2],
) -> [Vec<Vec<u64>>; 2] {
    let half = |(title, _): (&'static oag_title::Title, &str)| {
        let needs = title.cross_play.map_or(&[][..], |play| play.needs);
        Half::of(title, needs.iter().copied())
    };
    let (title, source) = on[0];
    let mixed = title.name != on[1].0.name;
    let picks = [0, 1].map(|at| Pick {
        title: on[at].0.name,
        family: half(on[at]).map_or("", |half| half.play().family),
        ..picks[at]
    });
    let shared = half(on[0])
        .filter(|_| mixed)
        .and_then(|half| half.play().entry("vineta_k/track.vex"));
    let params = RaceParams {
        title: title.name.to_string(),
        track: shared.unwrap_or_default(),
        team: if mixed { picks[0].team } else { "" }.to_string(),
        class: "VENOM".into(),
        mode: "single_race".into(),
        difficulty: "elite".into(),
        scheme: "veteran".into(),
        seed: 0x5EED,
        people: 1,
        ..RaceParams::default()
    };
    let discovery = std::net::UdpSocket::bind(("127.0.0.1", 0))
        .expect("a free port")
        .local_addr()
        .expect("bound")
        .port();
    let (hosted, own_link) = Hosted::spawn(Config {
        half: half(on[0]).filter(|_| mixed),
        source: source.to_string(),
        mount: None,
        content: Default::default(),
        params,
        name: "ada".into(),
        track_label: String::new(),
        platform: String::new(),
        build: oag_net::BUILD_VERSION.to_string(),
        port: 0,
        discovery_port: discovery,
        absent_ships: Vec::new(),
        legs: Vec::new(),
        share: None,
    })
    .expect("hosts");
    let own = Box::new(own_link);
    let mut host = Pending::new(own, "ada", picks[0], "", false, "host", None);
    let link = oag_net::wt::connect(&format!("127.0.0.1:{}", hosted.port()), hosted.hash())
        .expect("connects");
    let link = Box::new(link);
    let mut joiner = Pending::new(link, "bob", picks[1], "", false, "joiner", None);
    let until = Instant::now() + Duration::from_secs(120);
    while hosted.status().names.len() < 2 {
        let _ = host.poll();
        let _ = joiner.poll();
        assert!(Instant::now() < until, "both in the lobby");
        std::thread::sleep(Duration::from_millis(5));
    }
    hosted.start();
    let mut nets = [welcomed(&mut host), welcomed(&mut joiner)];
    assert_eq!([nets[0].seat(), nets[1].seat()], [0, 1]);
    if mixed {
        for (net, on) in nets.iter_mut().zip(on) {
            assert!(net.mixed(), "a room of one title");
            net.find_circuit(&Held::default().in_family(half(on)));
        }
    }
    [0, 1].map(|machine| {
        // What this machine's own RACE page held: its own pick, for its own craft.
        let mine = oag_raceplay::Options {
            source: on[machine].1.to_string(),
            no_effects: true,
            livery: Some(picks[machine].livery.to_string()),
            ..oag_raceplay::Options::default()
        };
        let options = nets[machine]
            .race_options(mine, mods, &Default::default())
            .expect("the options");
        paint(&options)
    })
}

/// The paint a lone race of `team` in `livery` gives its craft.
fn alone(source: &str, team: &str, livery: Option<&str>) -> Vec<u64> {
    paint(&oag_raceplay::Options {
        source: source.to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        team: Some(team.to_string()),
        livery: livery.map(str::to_string),
        opponents: false,
        no_effects: true,
        ..oag_raceplay::Options::default()
    })
    .remove(0)
}

/// Both machines of a race in `picks` paint each slot as a lone race of that slot's pick, a
/// `refused` skin standing for the default paint.
fn check(on: (&'static oag_title::Title, &str), picks: [Pick<'_>; 2], refused: &str) {
    let source = on.1;
    let mods = Mods::extras_only().expect("the built-in extras");
    let [host, joiner] = race_of([on, on], &mods, picks);
    assert!(
        host.len() >= 2 && host == joiner,
        "{picks:?}: the machines differ"
    );
    for (slot, pick) in picks.iter().enumerate() {
        let livery = Some(pick.livery).filter(|livery| *livery != refused);
        assert!(
            host[slot] == alone(source, pick.team, livery),
            "{picks:?}: slot {slot} does not wear its pick"
        );
        if livery.is_some() {
            assert!(
                host[slot] != alone(source, pick.team, None),
                "{picks:?}: slot {slot} wears the default paint"
            );
        }
    }
}

fn pick<'a>(team: &'a str, livery: &'a str) -> Pick<'a> {
    Pick {
        team,
        livery,
        ..Pick::default()
    }
}

#[test]
#[ignore = "needs a disc image"]
fn both_machines_paint_each_seat_in_the_skin_its_person_picked() {
    let Some(image) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let source = image.display().to_string();
    let on = (oag_hd::TITLE, source.as_str());
    // The same team in two skins, then two teams, one in its concept directory, then a skin
    // nobody's table lists for the team beside a real one.
    for picks in [
        [pick("Feisar", "livery2"), pick("Feisar", "livery3")],
        [pick("Feisar_c1", "livery4"), pick("Qirex", "livery2")],
        [pick("Qirex", "livery9"), pick("Feisar", "livery2")],
    ] {
        check(on, picks, "livery9");
    }
}

#[test]
#[ignore = "needs the Omega extract"]
fn both_machines_of_an_omega_race_paint_each_seat_in_its_persons_skin() {
    let Some(path) = oag_testdata::exact("data/extracted/ps4") else {
        return;
    };
    let source = path.display().to_string();
    // Two skins of one team only: an Omega hull is about 90 MB of texels a livery.
    check(
        (oag_omega::TITLE, source.as_str()),
        [pick("Feisar", "livery2"), pick("Feisar", "livery3")],
        "",
    );
}

/// The two titles list the same skins for a craft, so a skin only one of them has is a name
/// neither lists: it is the default paint on both machines, and the race loads.
#[test]
#[ignore = "needs HD Fury and 2048 data"]
fn a_mixed_room_paints_each_seat_in_its_persons_skin_or_the_default_paint() {
    let (Some(hd), Some(vita)) = (
        oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso"),
        oag_testdata::exact("data/extracted/vita/PCSF00007"),
    ) else {
        return;
    };
    let (hd, vita) = (hd.display().to_string(), vita.display().to_string());
    let on = [
        (oag_hd::TITLE, hd.as_str()),
        (oag_2048::TITLE, vita.as_str()),
    ];
    let mods = Mods::extras_only().expect("the built-in extras");
    let machines = race_of(
        on,
        &mods,
        [pick("Qirex", "livery9"), pick("Feisar", "livery2")],
    );
    for ((title, source), seats) in on.iter().zip(machines) {
        let worn = [
            alone(source, "Qirex", None),
            alone(source, "Feisar", Some("livery2")),
        ];
        assert!(worn[1] != alone(source, "Feisar", None), "{}", title.name);
        assert!(
            seats[..2] == worn,
            "{}: a seat does not wear its pick",
            title.name
        );
    }
}
