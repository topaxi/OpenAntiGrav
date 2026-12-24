//! The races a LAN host runs after START: one, or a Tournament's legs one after another on the
//! same listener.
//!
//! Between legs each person dials again (the host player over a new loopback link) and names
//! their seat with [`seat_token`]. Chosen, not measured (`docs/networking/tournament.md`): the
//! next leg starts once everyone still racing has come back, or [`BETWEEN_LEGS`] after the leg
//! before for those who have not, whose craft our AI then flies for good. The host player is
//! waited for however long: the host is their machine.

use std::sync::mpsc::Receiver;

use anyhow::Result;
use web_time::{Duration, Instant};

use super::{Config, LOAD_TIMEOUT, Phase, Shared, set};
use crate::host::Host;
use crate::link::{Link, Loopback};
use crate::lobby::{Lobby, Titles};
use crate::series::Tournament;
use crate::serve::{self, Pace};
use crate::wire::board::Board;
use crate::wire::{Control, RaceParams};
use crate::wt::Listener;

/// How long after a leg's end the next starts without the joiners who have not come back.
/// Chosen.
pub const BETWEEN_LEGS: Duration = Duration::from_secs(60);

/// What a person's hello says to take `seat` again in the next leg.
#[must_use]
pub fn seat_token(seat: usize) -> String {
    format!("leg:{seat}")
}

/// A person for a seat of the race about to be loaded.
pub(super) type Seating = (usize, String, Box<dyn Link>);

/// Runs `params`' race for the people in `seats`, and every later leg of its Tournament.
pub(super) fn run(
    config: &Config,
    listener: &mut Listener,
    later: &Receiver<Loopback>,
    params: RaceParams,
    mut seats: Vec<Seating>,
    shared: &Shared,
) -> Result<String> {
    let stopped = || shared.2.load(std::sync::atomic::Ordering::Relaxed);
    let is_tournament = crate::series::mode(&params.mode) == Some(oag_race::Mode::Tournament);
    let mut tournament = is_tournament.then(|| {
        let mut legs = vec![params.track.clone()];
        // A mixed room names its circuits as the family does, later ones included.
        let shared = config.half.filter(|_| !params.family.is_empty());
        legs.extend(config.legs.iter().map(|leg| match shared {
            Some(half) => half.play().shared_name(leg).unwrap_or_else(|| leg.clone()),
            None => leg.clone(),
        }));
        Tournament::new(legs, params.seed)
    });
    let mut absent = 0;
    loop {
        let mut leg = params.clone();
        if let Some(tournament) = &tournament {
            leg.series = Some(tournament.series(absent));
            leg.track = tournament.track().to_string();
        }
        set(shared, Some(Phase::Loading), None);
        let board = race(config, listener, leg, seats, shared)?;
        let Some(running) = &mut tournament else {
            break;
        };
        if stopped() || board.is_empty() || !running.record(&board) {
            break;
        }
        let Some((came, gone)) =
            gather(listener, later, usize::from(params.people), absent, shared)
        else {
            break;
        };
        seats = came;
        absent = gone;
    }
    Ok(if stopped() {
        crate::ended::HOST_STOPPED.into()
    } else {
        "the race ended".into()
    })
}

/// Loads the race, seats its people, waits for them and runs it. The final board.
fn race(
    config: &Config,
    listener: &mut Listener,
    params: RaceParams,
    seats: Vec<Seating>,
    shared: &Shared,
) -> Result<Board> {
    let stopped = || shared.2.load(std::sync::atomic::Ordering::Relaxed);
    let loaded = crate::race::load_with(&params, &config.source, config.mount.clone());
    let (race, _title) = match loaded {
        Ok(loaded) => loaded,
        Err(e) => {
            let reason = format!("{}: {e:#}", crate::ended::HOST_COULD_NOT_LOAD);
            let mut links: Vec<_> = seats.into_iter().map(|(_, _, link)| link).collect();
            for link in &mut links {
                link.send_control(&Control::Reject {
                    reason: reason.clone(),
                });
            }
            // The listener goes with this, and every word still under way with it.
            let told = Instant::now();
            while told.elapsed() < Duration::from_secs(1)
                && links.iter().any(|link| link.closed().is_none())
            {
                std::thread::sleep(Duration::from_millis(10));
            }
            return Err(e.context("loading the hosted race"));
        }
    };
    let mut host = Host::new(race, params);
    log::info!("lan: fingerprint {:#018x}", host.fingerprint());
    for (seat, name, link) in seats {
        if let Err(why) = host.seat_at(Some(seat), link, name.clone()) {
            log::warn!("lan: {name:?} not seated: {why}");
        }
    }
    let asked = Instant::now();
    while !host.all_ready() {
        if stopped() {
            host.end(crate::ended::HOST_STOPPED);
            serve::linger(&mut host);
            anyhow::bail!("{}", crate::ended::HOST_STOPPED);
        }
        while let Some(link) = listener.accept() {
            host.join(Box::new(link));
        }
        host.poll();
        // A seat that is refused (different content) or closes while the others load ends
        // the start: nobody is left waiting on a seat that will never be ready.
        if asked.elapsed() > LOAD_TIMEOUT || host.departed() {
            host.end("a player did not load the race");
            serve::linger(&mut host);
            anyhow::bail!("a player did not load the race: {:?}", host.seat_names());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    set(shared, Some(Phase::Racing), None);
    serve::run(
        &mut host,
        Pace::default(),
        &mut || {
            listener
                .accept()
                .map(|link| Box::new(link) as Box<dyn Link>)
        },
        &stopped,
        &mut |line| log::info!("lan: {line}"),
    );
    Ok(host.board())
}

/// Waits for the people of a `people`-seat Tournament to come back for its next leg: those
/// seated, and the seats now nobody's. `None` when the host stopped.
fn gather(
    listener: &mut Listener,
    later: &Receiver<Loopback>,
    people: usize,
    absent: u8,
    shared: &Shared,
) -> Option<(Vec<Seating>, u8)> {
    let mut lobby = Lobby::new();
    lobby.take_titles(Titles::default());
    let ended = Instant::now();
    let wanted: Vec<usize> = (0..people)
        .filter(|&seat| !crate::series::seat_is(absent, seat))
        .collect();
    loop {
        if shared.2.load(std::sync::atomic::Ordering::Relaxed) {
            return None;
        }
        while let Some(link) = listener.accept() {
            lobby.join(Box::new(link));
        }
        while let Ok(own) = later.try_recv() {
            lobby.join(Box::new(own));
        }
        lobby.poll();
        let tokens = lobby.tokens();
        let back = |seat: &usize| tokens.contains(&seat_token(*seat));
        let due = ended.elapsed() >= BETWEEN_LEGS && back(&0);
        if wanted.iter().all(back) || due {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let tokens = lobby.tokens();
    let mut seats: Vec<Seating> = Vec::new();
    for (token, (name, mut link)) in tokens.into_iter().zip(lobby.take()) {
        match wanted
            .iter()
            .find(|&&seat| seat_token(seat) == token && !seats.iter().any(|s| s.0 == seat))
        {
            Some(&seat) => seats.push((seat, name, link)),
            None => link.send_control(&Control::Reject {
                reason: "the host is running a tournament: its people only".to_string(),
            }),
        }
    }
    let gone = (0..people)
        .filter(|seat| !seats.iter().any(|s| s.0 == *seat))
        .fold(absent, |mask, seat| mask | 1 << seat);
    Some((seats, gone))
}
