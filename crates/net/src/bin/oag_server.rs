//! `oag-server`: the headless authoritative race server.
//!
//! Loads a title's race the way the game does (`oag_net::race::load`), listens
//! for WebTransport sessions with a self-signed certificate minted for this run,
//! seats `--people` clients, and once every one has loaded the same race (the
//! tick-0 state hash, checked), runs the race at 60 Hz on the wall clock: each
//! tick it takes each person's buffered input (repeating the last when there is
//! none), steps the simulation, and sends every client the inputs it applied and
//! the state hash it reached. The simulation itself never reads the clock; the
//! clock only paces when the next tick runs.
//!
//! It opens no window, no GPU device and no audio device, and links none: built
//! with this crate's default features it takes `oag-raceplay` without `view`
//! (rule 6 of `just check-deps`).
//!
//! ```sh
//! cargo run -p oag-net --bin oag-server -- --people 1
//! # prints: cert-hash <64 hex digits>; then, in another terminal:
//! cargo run -p oag-game -- <the same image> --connect 127.0.0.1:4433 --cert-hash <64 hex digits>
//! ```
//!
//! `oag-server lobby` is the online lobby (`docs/networking/online-lobby.md`): it lists rooms
//! for every title it has an image for that is offered online (ADR-0115) and runs each race as a
//! child, `oag-server race`, which reads its job off standard input; `--race-slots` of them at
//! once. `lobby --status-out FILE` keeps a public status file, which `oag-server status FILE`
//! reads.
//!
//! See `docs/networking/README.md`, "Running a local server".

#[path = "oag_server/extract_cmd.rs"]
mod extract_cmd;
#[path = "oag_server/lobby_cmd.rs"]
mod lobby_cmd;
#[path = "oag_server/race_cmd.rs"]
mod race_cmd;
#[path = "oag_server/status_cmd.rs"]
mod status_cmd;
#[path = "oag_server/stop.rs"]
mod stop;

// A server whose venue runs its mods' code must hold the module host, or every race with such a
// mod would be refused at the first hash.
const _: () = assert!(
    cfg!(feature = "extensions")
        || matches!(
            oag_net::venue::Venue::Online.modules(),
            oag_raceplay::race_mods::mounting::Modules::LeaveOut
        ),
    "online races run mod code: build oag-server with the `extensions` feature"
);

use std::net::SocketAddr;

use anyhow::{Context, Result};
use clap::Parser;
use oag_net::host::Host;
use oag_net::serve::Pace;
use oag_net::wire::RaceParams;
use web_time::Duration;

#[derive(clap::Subcommand, Debug)]
enum Cmd {
    /// The online lobby: rooms for every title it has an image for that is offered online (ADR-0115), one race a slot (`--race-slots`).
    Lobby(Box<lobby_cmd::Args>),
    /// Say how the lobby on this machine is doing, from the file `lobby --status-out` writes. Exit
    /// code 0 running or closing, 1 stopped or stale, 2 no readable status file.
    Status(status_cmd::Args),
    /// Keep only what the races a server offers read of a disc or folder (`docs/networking/online-lobby.md`).
    Extract(extract_cmd::Args),
    /// One race for the lobby (not run by hand): reads its job from standard input.
    Race(race_cmd::Args),
}

#[derive(Parser, Debug)]
#[command(
    name = "oag-server",
    about = "The headless authoritative race server (WebTransport)",
    version = oag_net::BUILD_VERSION,
    args_conflicts_with_subcommands = true
)]
struct Cli {
    #[command(subcommand)]
    cmd: Option<Cmd>,
    /// The address to listen on. Port 4433 is chosen, not standard.
    #[arg(long, default_value = "127.0.0.1:4433")]
    listen: SocketAddr,
    /// The disc image or unpacked folder to race from; the same search as the
    /// game's when absent.
    #[arg(long)]
    image: Option<String>,
    /// The circuit, as the game's `--track` takes it; the title's default when absent.
    #[arg(long, default_value = "")]
    track: String,
    /// The team a person flies, as the game's `--team` takes it. Repeat it for each seat in
    /// order (`--team a --team b`: seat 0 flies a, seat 1 b); a seat past the list flies the
    /// last one given.
    #[arg(long = "team")]
    teams: Vec<String>,
    /// The speed class, as the title spells it.
    #[arg(long, default_value = "VENOM")]
    class: String,
    /// The race mode (`oag_race::Mode::name`).
    #[arg(long, default_value = "single_race")]
    mode: String,
    /// The opponents' difficulty.
    #[arg(long, default_value = "elite")]
    difficulty: String,
    /// The control scheme every client flies (one per race in this engine).
    #[arg(long, default_value = "veteran")]
    scheme: String,
    /// The world seed; a fresh one is drawn when absent. The start line prints it.
    #[arg(long)]
    seed: Option<u64>,
    /// How many people race, each from their own client, in grid slots `0..N`.
    #[arg(long, default_value_t = 1)]
    people: u8,
    /// Laps the race runs; 0 is the mode's own count.
    #[arg(long, default_value_t = 0)]
    laps: u8,
    /// Switch weapons off in a Single Race; every other mode keeps its own weapons rule.
    #[arg(long)]
    no_weapons: bool,
    /// Switch barrel rolls off for every craft.
    #[arg(long)]
    no_barrel_rolls: bool,
    /// A Zone race ends at this zone; 0 is the original's Zone, which never ends but on destruction.
    #[arg(long, default_value_t = 0)]
    zone_target: u8,
    /// The Eliminator rule set (`native`, or `fury` on a title that offers it).
    #[arg(long, default_value = "native")]
    eliminator_rules: String,
    /// The score a FURY Eliminator ends on; 0 is the rules' own minimum.
    #[arg(long, default_value_t = 0)]
    score_target: u16,
    /// The kills an Eliminator ends on under the title's own rules; 0 is the mode's own.
    #[arg(long, default_value_t = 0)]
    kill_target: u8,
    /// Each person's Pilot Assist level in seat order (`off`, `normal`, `extreme`); a seat
    /// left out flies without it.
    #[arg(long, value_delimiter = ',')]
    assists: Vec<String>,
    /// No AI on the grid, only the people.
    #[arg(long)]
    no_opponents: bool,
    /// Ticks between telling the clients the race starts and running tick 0, so
    /// their first inputs are already here. Chosen.
    #[arg(long, default_value_t = 6)]
    lead_ticks: u16,
    /// Write the certificate hash to this file as well as printing it.
    #[arg(long)]
    hash_out: Option<std::path::PathBuf>,
    /// Another name the certificate is valid for (a LAN address), repeatable.
    #[arg(long = "cert-name")]
    cert_names: Vec<String>,
    /// Stop after this many ticks even if the race has not finished.
    #[arg(long)]
    max_ticks: Option<u32>,
    #[command(flatten)]
    log: oag_log::tool::LogArgs,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.cmd {
        Some(Cmd::Lobby(args)) => return lobby_cmd::run(&args),
        Some(Cmd::Race(args)) => return race_cmd::run(&args),
        Some(Cmd::Extract(args)) => return extract_cmd::run(&args),
        Some(Cmd::Status(args)) => status_cmd::run(&args),
        None => {}
    }
    oag_log::tool::start_server("oag-server", "warn,oag=info,oag_server=info", &cli.log);

    let source = oag_source::source::resolve(cli.image.as_deref(), None)?;
    let mut params = RaceParams {
        series: None,
        family: String::new(),
        liveries: Vec::new(),
        mods: Vec::new(),
        title: String::new(),
        track: cli.track.clone(),
        team: cli.teams.last().cloned().unwrap_or_default(),
        teams: cli.teams.clone(),
        class: cli.class.clone(),
        mode: cli.mode.clone(),
        difficulty: cli.difficulty.clone(),
        scheme: cli.scheme.clone(),
        seed: cli
            .seed
            .unwrap_or_else(oag_net::online::server::random_seed),
        people: cli.people.clamp(1, 8),
        opponents: !cli.no_opponents,
        weapons: oag_race::Mode::from_name(&cli.mode).map_or(!cli.no_weapons, |mode| {
            oag_net::race::room_weapons(mode, !cli.no_weapons)
        }),
        laps: cli.laps,
        no_barrel_rolls: cli.no_barrel_rolls,
        assists: cli
            .assists
            .iter()
            .map(|name| {
                oag_physics::pilot_assist::Level::from_name(name)
                    .map(oag_net::online::client::assist_index)
                    .ok_or_else(|| anyhow::anyhow!("unknown pilot assist level {name:?}"))
            })
            .collect::<anyhow::Result<_>>()?,
        zone_target: cli.zone_target,
        eliminator_rules: cli.eliminator_rules.clone(),
        eliminator_score_target: cli.score_target,
        eliminator_kill_target: cli.kill_target,
    };
    let (race, title) = oag_net::race::load(&params, &source)?;
    params.title = title.to_string();
    println!(
        "racing {title} from {source}: {} craft, {} people, weapons {}, seed {}",
        race.core.sim.world.ship_count,
        params.people,
        if params.weapons { "on" } else { "off" },
        params.seed
    );
    let mut host = Host::new(race, params);
    println!("fingerprint {:#018x}", host.fingerprint());

    let identity = oag_net::wt::Identity::self_signed(&cli.cert_names)?;
    let mut listener =
        oag_net::wt::Listener::bind(cli.listen, &identity, oag_net::wt::LinkLimits::RACE)?;
    println!("listening on {}", listener.local_addr());
    println!("cert-hash {}", identity.hash_hex());
    if let Some(path) = &cli.hash_out {
        std::fs::write(path, format!("{}\n", identity.hash_hex()))
            .with_context(|| format!("writing {}", path.display()))?;
    }

    // The lobby: seat people until every seat has loaded the race.
    let mut dialled = oag_net::limits::LogLimit::default();
    while !host.all_ready() {
        while let Some(link) = listener.accept() {
            if dialled.allow(web_time::Instant::now()).is_some() {
                println!("connection from {}", link.peer());
            }
            host.join(Box::new(link));
        }
        host.poll();
        std::thread::sleep(Duration::from_millis(5));
    }
    let pace = Pace {
        lead_ticks: cli.lead_ticks,
        max_ticks: cli.max_ticks,
        idle_ticks: None,
    };
    oag_net::serve::run(
        &mut host,
        pace,
        &mut || {
            listener
                .accept()
                .map(|link| Box::new(link) as Box<dyn oag_net::link::Link>)
        },
        &|| false,
        &mut |line| println!("{line}"),
    );
    Ok(())
}
