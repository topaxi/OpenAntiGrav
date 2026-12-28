//! `oag-server lobby`: the online lobby, one process for every title it has an image for.
//!
//! ```sh
//! oag-server lobby --image data/images/pulse-psp-eu.chd --image data/images/hdfury-ps3-eu-dec.iso \
//!     --listen '[::]:60000' --race-listen '[::]:60001'
//! # prints: lobby cert-hash <64 hex digits>
//! ```
//!
//! With `--cert-chain` and `--cert-key` the lobby presents an operator's certificate instead of
//! minting one (`docs/networking/server-certificate.md`).
//!
//! The lobby listens on `--listen`; each race it runs is a child of this binary
//! (`oag-server race`), one per race slot (`--race-slots`), listening on `--race-listen`'s port
//! counted up by the slot. All are UDP (WebTransport over QUIC).

use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use log::{info, warn};
use oag_net::online::race_proc::{ChildRunner, Limits, check_race_ports};
use oag_net::online::rooms::Config as RoomsConfig;
use oag_net::online::server::{Config, Server};
use oag_net::online::status;
use oag_net::online::visits::{self, Visits};
use oag_net::server_mods::ServerMods;
use oag_net::wire::online::Edition;
use oag_net::wt::CertificateFiles;
use web_time::Duration;

use crate::{status_cmd, stop};

#[derive(clap::Args, Debug)]
pub struct Args {
    /// The address the lobby listens on (UDP). Port 60000 is chosen, not standard.
    #[arg(long, default_value = "[::]:60000")]
    listen: SocketAddr,
    /// The address the race child listens on (UDP). With more than one race slot, the first
    /// slot's: the others count up from its port. Port 0 picks a free port for every race.
    #[arg(long, default_value = "[::]:60001")]
    race_listen: SocketAddr,
    /// How many races run at once, each on its own UDP port from `--race-listen`'s. A room
    /// that presses START while all are taken waits in line.
    #[arg(long, value_name = "N", default_value_t = 1)]
    race_slots: u8,
    /// A disc image or unpacked folder to host, repeatable; its title is read from it.
    /// The first title found is the default when none is given.
    #[arg(long = "image")]
    images: Vec<String>,
    /// A folder of mods a server room can race: a room races those its creator has on, and
    /// each only when this folder holds the identical mod. A mod that runs code is never raced.
    /// No mods when not given; `OAG_MODS` and the game's mod folders are never read.
    #[arg(long)]
    mods: Option<std::path::PathBuf>,
    /// Another name the lobby's certificate is valid for, repeatable. Clients pin the hash,
    /// so none is needed to connect.
    #[arg(long = "cert-name", conflicts_with = "cert_chain")]
    cert_names: Vec<String>,
    /// The lobby's certificate chain (PEM, its own first), issued by a certificate authority
    /// for the host name people type. Read again when the file changes. Without it, a
    /// self-signed certificate is minted at each start and clients pin its hash.
    #[arg(long, value_name = "PEM", requires = "cert_key")]
    cert_chain: Option<PathBuf>,
    /// The private key of `--cert-chain`'s certificate (PEM).
    #[arg(long, value_name = "PEM", requires = "cert_chain")]
    cert_key: Option<PathBuf>,
    /// The fewest people START needs.
    #[arg(long, default_value_t = oag_net::wire::online::MIN_PLAYERS)]
    min_players: u8,
    /// Milliseconds between a room getting a race slot and its race starting loading.
    #[arg(long, default_value_t = 3000)]
    countdown_ms: u32,
    /// Seconds the people have to arrive and load once the race is up.
    #[arg(long, default_value_t = 60)]
    join_timeout: u64,
    /// Seconds the race child has to start accepting.
    #[arg(long, default_value_t = 120)]
    load_timeout: u64,
    /// A race is stopped after this many ticks (60 a second). Default 30 minutes.
    #[arg(long)]
    max_ticks: Option<u32>,
    /// Seconds a lobby asked to stop (SIGTERM, Ctrl-C) waits for its races before ending
    /// them; asking again ends them at once. By default the longest a race can still take:
    /// `--load-timeout`, `--join-timeout`, `--max-ticks` at 60 a second and 30 more (2010
    /// with the defaults).
    #[arg(long, value_name = "SECONDS")]
    drain_timeout: Option<u64>,
    /// Keep a small JSON file saying how the lobby is doing: rewritten every few seconds and
    /// at each change, and read by `oag-server status FILE`. It holds counts and no player's
    /// name or address, so a web server may publish it.
    #[arg(long, value_name = "FILE")]
    status_out: Option<std::path::PathBuf>,
    /// Keep the day's totals (numbers only) in this file, so a restart does not lose them.
    /// The default is `lobby-visits.json` in `$XDG_STATE_HOME/oag/`, beside `logs/`. An
    /// empty value writes no file: the totals are then only in the log.
    #[arg(long, value_name = "FILE")]
    visits_file: Option<String>,
    /// For tests only: the longest the status file is left alone, in milliseconds.
    #[arg(long, hide = true, value_name = "MS")]
    status_every: Option<u64>,
    /// Write the lobby's certificate hash to this file as well as printing it.
    #[arg(long)]
    hash_out: Option<std::path::PathBuf>,
    /// The moderation file for players who host a race: lines `key <64 hex> <date> [until
    /// <date>] [reason]` or `addr <ip> <date> [until <date>] [reason]` (no `until`: permanent),
    /// each date a UTC stamp (`2026-11-18T12:34:56.000Z`), read again when the file changes. The
    /// lobby appends a `strike` line for each proven cheat and a timed `key` ban when a key's
    /// strikes reach the threshold (`oag_net::online::moderation`).
    #[arg(long)]
    ban_file: Option<std::path::PathBuf>,
    /// Offer titles whose official servers still run (`Title::online_by_default` is false) in
    /// this lobby too. Without it the lobby lists, creates and accepts no room for them, with
    /// or without an image (`docs/architecture/adr/0115-online-lobbies-do-not-offer-a-title-whose-official-servers-run.md`).
    #[arg(long)]
    offer_titles_with_official_servers: bool,
    /// For tests only: fixes the base of every race's seed, player-hosted ones too, so anyone who
    /// knows it can tell a race's seed. Without it each race draws its own from the system's randomness.
    #[arg(long)]
    seed: Option<u64>,
    #[command(flatten)]
    log: oag_log::tool::LogArgs,
}

pub fn run(args: &Args) -> Result<()> {
    oag_log::tool::start_server("oag-server-lobby", "warn,oag=info,oag_net=info", &args.log);
    check_race_ports(args.listen, args.race_listen, args.race_slots).map_err(anyhow::Error::msg)?;
    if args.seed.is_some() {
        warn!("--seed is for tests: every race's seed can be told from it");
    }
    let (folder, mods) = server_mods(args.mods.as_deref())?;
    let mut images = Vec::new();
    let mut editions = Vec::new();
    let mut offered = Vec::new();
    let sources = if args.images.is_empty() {
        vec![oag_source::source::resolve(None, None)?]
    } else {
        args.images.clone()
    };
    for source in sources {
        let mut opened = oag_source::title::open_server_source(&source, Vec::new(), Vec::new())
            .with_context(|| {
                format!("{source} is not a disc or folder of a title this build knows")
            })?;
        if !oag_net::online::rooms::not_offered_online(
            &[opened.title],
            args.offer_titles_with_official_servers,
        )
        .is_empty()
        {
            info!(
                "{} is not offered online: its official servers are still running (--offer-titles-with-official-servers opts in); LAN play is unaffected",
                opened.title.name
            );
            continue;
        }
        let platform = opened.archives.layout.platform.to_string();
        println!("hosting {} ({platform}) from {source}", opened.title.name);
        let listed = mods.race_mods(opened.title.name);
        if !listed.is_empty() {
            let names: Vec<String> = listed.iter().map(|m| m.label()).collect();
            info!("{} can race {}", opened.title.name, names.join(", "));
        }
        offered.push(oag_net::extract::offer_of(&mut opened).into_offered());
        editions.push(Edition {
            flies: Vec::new(),
            installed: listed
                .iter()
                .map(|m| oag_net::race_mods::Installed {
                    id: m.id.clone(),
                    whole: m.whole,
                })
                .collect(),
            content: oag_net::race_mods::overall_hash(&listed),
            mods: listed,
            runs_code: mods.code_mods(opened.title.name),
            title: opened.title.name.to_string(),
            platform,
            build: oag_net::BUILD_VERSION.to_string(),
            family: oag_title::cross_play::Half::of(
                opened.title,
                opened.archives.add_ons.iter().map(|add_on| add_on.archive),
            )
            .map_or_else(String::new, |half| half.play().family.to_string()),
        });
        images.push((opened.title.name.to_string(), source));
    }
    anyhow::ensure!(
        !editions.is_empty(),
        "no title to host: every image given is one this lobby does not offer online"
    );
    let titles = editions;
    let limits = Limits {
        join_timeout: Duration::from_secs(args.join_timeout),
        max_ticks: args.max_ticks.unwrap_or(Limits::default().max_ticks),
        ..Limits::default()
    };
    // The lobby re-simulates a reported player-hosted race from the job it issued, with the
    // same load a race child does (no renderer: `oag-raceplay` without `view`).
    let referee_images = images.clone();
    let referee: oag_net::online::race_proc::Loader = std::sync::Arc::new(move |params| {
        let (_, image) = referee_images
            .iter()
            .find(|(title, _)| *title == params.title)
            .ok_or_else(|| anyhow::anyhow!("no image for {}", params.title))?;
        mods.load_race(params, image).map(|(race, _)| race)
    });
    let runner = ChildRunner {
        program: std::env::current_exe().context("finding this binary to run races with")?,
        images,
        mods: folder,
        listen: args.race_listen,
        limits,
        load_timeout: Duration::from_secs(args.load_timeout),
        quiet_timeout: oag_net::online::race_proc::QUIET_TIMEOUT,
    };
    let config = Config {
        listen: args.listen,
        cert_names: args.cert_names.clone(),
        rooms: RoomsConfig {
            min_players: args.min_players,
            countdown_ms: args.countdown_ms,
            titles,
            offered,
            kin: oag_source::title::ALL.to_vec(),
            not_offered: oag_net::online::rooms::not_offered_online(
                &oag_source::title::ALL,
                args.offer_titles_with_official_servers,
            ),
            seed: args.seed,
            race_slots: args.race_slots,
        },
        max_connections: oag_net::online::server::MAX_CONNECTIONS,
        max_per_address: oag_net::online::server::MAX_PER_ADDRESS,
        ban_file: args.ban_file.clone(),
    };
    let mut server = match (&args.cert_chain, &args.cert_key) {
        (Some(chain), Some(key)) => Server::bind_with_certificate(
            config,
            CertificateFiles::new(chain.clone(), key.clone()),
            Box::new(runner),
        )?,
        _ => Server::bind(config, Box::new(runner))?,
    };
    server.set_referee(referee);
    let default = visits::default_file(
        oag_log::path::Os::here(),
        &oag_log::path::Env::from_process(),
    );
    if let Some(path) = oag_log::path::resolve(args.visits_file.as_deref(), None, default) {
        server.count_into(Visits::open(path));
    }
    // Before the lines a supervisor or a test waits for: from them on a stop is orderly.
    let asked = stop::watch()?;
    let drain = args.drain_timeout.map_or_else(
        || {
            stop::default_drain(
                Duration::from_secs(args.load_timeout),
                limits.join_timeout,
                limits.max_ticks,
            )
        },
        Duration::from_secs,
    );
    println!("lobby listening on {}", server.local_addr());
    let first = args.race_listen.port();
    match (first, args.race_slots) {
        (0, _) | (_, 1) => println!("race port {first}"),
        (_, slots) => println!("race ports {first} to {}", first + u16::from(slots) - 1),
    }
    println!("lobby cert-hash {}", server.cert_hash_hex());
    if let Some(path) = &args.hash_out {
        std::fs::write(path, format!("{}\n", server.cert_hash_hex()))
            .with_context(|| format!("writing {}", path.display()))?;
    }
    let mut status = args.status_out.clone().map(|path| {
        let every = args
            .status_every
            .map_or(status::EVERY, Duration::from_millis);
        status_cmd::Writer::new(path, every)
    });
    if !stop::serve(server, &asked, drain, &mut status) {
        // Races were cut: a supervisor should see that this was no clean stop.
        log::logger().flush();
        std::process::exit(1);
    }
    Ok(())
}

/// The mods of `--mods`, and the folder as the race child is given it. No folder is no mods.
fn server_mods(folder: Option<&Path>) -> Result<(Option<PathBuf>, ServerMods)> {
    let Some(folder) = folder else {
        return Ok((None, ServerMods::default()));
    };
    let folder =
        std::path::absolute(folder).with_context(|| format!("resolving {}", folder.display()))?;
    let (mods, left) = ServerMods::load(&folder, oag_net::venue::Venue::Online.modules())?;
    for reason in left.failed {
        warn!("mods: {reason}");
    }
    for name in left.code {
        warn!("mods: {name} runs code, which this server does not do: never raced");
    }
    Ok((Some(folder), mods))
}
