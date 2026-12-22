//! Reaching a host behind a router that lets in only whom its machine has sent to
//! (`docs/architecture/adr/0125-a-host-behind-a-router-is-reached-by-udp-hole-punching.md`).
//!
//! **One socket on each side.** A host opens a link to the lobby from the socket it hosts on
//! ([`Puncher::open`]), so the lobby sees the address the host's router gives that socket, and
//! keeps it, which keeps the address. A guest opens one from a new socket, is told the host's
//! address there and dials it from the same socket ([`connect_through`]), while the lobby has
//! the host send to the guest. What a host sends is [`PUNCHES`] packets of four bytes that no
//! QUIC endpoint answers.

use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::sync::Arc;

use anyhow::{Context, Result};
use web_time::Duration;
use web_transport_quinn::{Session, quinn};

use super::{CONNECT_TIMEOUT, LinkLimits, Trust, WtLink, dial, runtime};
use crate::link::Link;
use crate::wire::online::{NoWay, PathMessage};

/// The packets a host sends for one dial, over [`PUNCH_FOR`]. Chosen: one gets out before the
/// guest's second try, and the rest cover loss.
pub const PUNCHES: u32 = 10;

/// How long they are spread over: as long as the dial they are for may take.
pub const PUNCH_FOR: Duration = CONNECT_TIMEOUT;

/// What a punch is. The QUIC fixed bit is clear and it is shorter than any packet, so an
/// endpoint drops it and answers nothing.
const PUNCH: [u8; 4] = [0; 4];

/// Punches a host has under way at once; past it an order is dropped. Chosen: a full room
/// coming back at the same time, twice over.
const TRAINS: usize = 16;

/// The round trip a guest's dial assumes before it has measured one. Chosen: it spaces the tries at
/// about 0, 0.3, 0.9, 2.1 and 4.5 s, so the packets that arrive before the host's first
/// punch cost a third of a second and not quinn's one.
const DIAL_RTT: Duration = Duration::from_millis(100);

/// How long a host waits before it opens a lost path again. Chosen.
const REOPEN: Duration = Duration::from_secs(2);

/// Asks of a guest whose host is away, a second apart, before it gives up. Chosen.
const ASKS: u32 = 4;

/// The lobby a path goes through: its address (`host:port`) and how its certificate is judged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Through {
    /// The address, as the lobby was dialled.
    pub addr: String,
    /// What its certificate is held to.
    pub trust: Trust,
}

/// The lobby knows no way to the host from here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("no way to the host from this network ({0:?})")]
pub struct NoPath(pub NoWay);

/// A listening socket as what sends punches and opens a path ([`super::Listener::puncher`]).
#[derive(Debug, Clone)]
pub struct Puncher {
    endpoint: quinn::Endpoint,
    socket: Arc<UdpSocket>,
    trains: Arc<tokio::sync::Semaphore>,
}

/// A host's links to the lobby, one for each address family the two share, from the hosting
/// socket. They are opened again when they close. Dropping it closes them.
#[derive(Debug)]
pub struct HostPath {
    task: tokio::task::AbortHandle,
}

impl Drop for HostPath {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Puncher {
    pub(super) fn new(endpoint: quinn::Endpoint, socket: Arc<UdpSocket>) -> Self {
        Self {
            endpoint,
            socket,
            trains: Arc::new(tokio::sync::Semaphore::new(TRAINS)),
        }
    }

    /// Opens the path the lobby gave `ticket` for, and does what the lobby asks on it. Returns
    /// at once.
    #[must_use]
    pub fn open(&self, through: Through, ticket: String) -> HostPath {
        let puncher = self.clone();
        let task = runtime().spawn(async move {
            let opened = async {
                let url = dial::url_of(&through.addr)?;
                let (name, addrs) = dial::look_up_routable(&url).await?;
                anyhow::Ok((url, name, addrs))
            };
            let (url, name, addrs) = match opened.await {
                Ok(found) => found,
                Err(e) => return log::debug!("net: no path to the lobby: {e:#}"),
            };
            // The set ends with this task, and a path with the set.
            let mut families = tokio::task::JoinSet::new();
            for addr in addrs {
                let (puncher, url, name) = (puncher.clone(), url.clone(), name.clone());
                let (trust, ticket) = (through.trust.clone(), ticket.clone());
                families.spawn(async move {
                    puncher.keep(&url, &name, addr, &trust, &ticket).await;
                });
            }
            while families.join_next().await.is_some() {}
        });
        HostPath {
            task: task.abort_handle(),
        }
    }

    /// Holds a path over one family until the lobby says the ticket is over.
    async fn keep(
        &self,
        url: &url::Url,
        name: &str,
        lobby: SocketAddr,
        trust: &Trust,
        ticket: &str,
    ) {
        loop {
            match self.link(url, name, lobby, trust).await {
                Ok(mut link) => {
                    say(
                        &mut link,
                        &PathMessage::Open {
                            ticket: ticket.to_string(),
                        },
                    );
                    while let Some(bytes) = link.reliable.recv().await {
                        match PathMessage::decode(&bytes) {
                            Ok(PathMessage::Rehearse { port }) => {
                                self.punch(SocketAddr::new(lobby.ip(), port));
                            }
                            Ok(PathMessage::Punch { to }) => self.punch(to),
                            Ok(PathMessage::No(_)) => return,
                            Ok(_) | Err(_) => {}
                        }
                    }
                }
                Err(e) => log::debug!("net: the path to the lobby is not open: {e:#}"),
            }
            tokio::time::sleep(REOPEN).await;
        }
    }

    async fn link(
        &self,
        url: &url::Url,
        name: &str,
        lobby: SocketAddr,
        trust: &Trust,
    ) -> Result<WtLink> {
        dial::within(name, async {
            let session = dial::attempt_from(&self.endpoint, url, name, lobby, trust, None).await?;
            started(session, lobby, &self.endpoint).await
        })
        .await
    }

    /// Sends [`PUNCHES`] packets to `to` over [`PUNCH_FOR`], the first at once.
    pub fn punch(&self, to: SocketAddr) {
        if !can_be_sent_to(to) {
            return;
        }
        let Ok(permit) = self.trains.clone().try_acquire_owned() else {
            return;
        };
        let to = self.spelled(to);
        // Weak, so a host that is gone has its port free and sends no more.
        let socket = Arc::downgrade(&self.socket);
        runtime().spawn(async move {
            let _permit = permit;
            for _ in 0..PUNCHES {
                let Some(socket) = socket.upgrade() else {
                    return;
                };
                // A refusal of the one before arrives as this one's error: neither matters.
                let _ = socket.send_to(&PUNCH, to);
                drop(socket);
                tokio::time::sleep(PUNCH_FOR / PUNCHES).await;
            }
        });
    }

    /// `to` as this socket takes it: one of both families wants an IPv4 address mapped.
    fn spelled(&self, to: SocketAddr) -> SocketAddr {
        match (to.ip().to_canonical(), self.socket.local_addr()) {
            (IpAddr::V4(ip), Ok(local)) if local.is_ipv6() => {
                SocketAddr::new(ip.to_ipv6_mapped().into(), to.port())
            }
            (ip, _) => SocketAddr::new(ip, to.port()),
        }
    }
}

/// Whether `to` is one machine's address.
fn can_be_sent_to(to: SocketAddr) -> bool {
    let ip = to.ip().to_canonical();
    let everyone = matches!(ip, IpAddr::V4(ip) if ip.is_broadcast());
    to.port() != 0 && !ip.is_unspecified() && !ip.is_multicast() && !everyone
}

/// The lobby's own dial of a host the way a guest will: from a socket the host has sent
/// nothing to but what [`PathMessage::Rehearse`] asked of it.
#[derive(Debug)]
pub struct Rehearsal {
    endpoint: quinn::Endpoint,
    port: u16,
    host: SocketAddr,
    hash: [u8; 32],
}

impl Rehearsal {
    /// A socket to dial the host seen at `host` from.
    ///
    /// # Errors
    ///
    /// No socket could be bound.
    pub fn new(host: SocketAddr, hash: [u8; 32]) -> Result<Self> {
        let _guard = runtime().enter();
        let endpoint = dial::client_endpoint(super::plain(host))?;
        let port = endpoint.local_addr()?.port();
        Ok(Self {
            endpoint,
            port,
            host,
            hash,
        })
    }

    /// The port the host is to send to.
    #[must_use]
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Dials. Blocks for at most five seconds.
    ///
    /// # Errors
    ///
    /// The host was not reached, or shows another certificate.
    pub fn run(self) -> Result<()> {
        runtime()
            .block_on(to_host(&self.endpoint, self.host, self.hash))
            .map(knock)
    }
}

/// Connects to the host the lobby `through` knows by `ticket`, which is a race's seat token.
/// Accepts only the certificate with SHA-256 `hash`. Blocks while the lobby is asked and the
/// host dialled, at most five seconds each, and longer while the host is away.
///
/// # Errors
///
/// The lobby did not answer, knows no way ([`NoPath`]), or the host did not answer.
pub fn connect_through(through: &Through, ticket: &str, hash: [u8; 32]) -> Result<WtLink> {
    runtime().block_on(to_the_other_end(through, ticket, Some(hash)))
}

/// Whether the host the lobby `through` knows by `ticket` answers here. Blocks as
/// [`connect_through`].
///
/// # Errors
///
/// As [`connect_through`].
pub fn reach(through: &Through, ticket: &str) -> Result<()> {
    runtime()
        .block_on(to_the_other_end(through, ticket, None))
        .map(knock)
}

/// Completes the listener's side of the handshake, which waits for the first byte of the
/// stream, and hangs up.
fn knock(mut link: WtLink) {
    link.send_reliable(vec![0]);
}

async fn to_the_other_end(
    through: &Through,
    ticket: &str,
    pinned: Option<[u8; 32]>,
) -> Result<WtLink> {
    let url = dial::url_of(&through.addr)?;
    let mut lobby = dial::within(&through.addr, dial::dial_named(&url, &through.trust)).await?;
    let mut asks = 1;
    loop {
        match ask(&mut lobby, ticket).await? {
            PathMessage::To { to, cert_hash } => {
                let endpoint = lobby
                    .endpoint
                    .clone()
                    .context("a dialled link has a socket")?;
                return to_host(&endpoint, to, pinned.unwrap_or(cert_hash)).await;
            }
            PathMessage::No(NoWay::OtherFamily) if lobby.alternate().is_some() => {
                let name = url.host_str().unwrap_or_default().trim_matches(['[', ']']);
                let other: Vec<SocketAddr> = lobby.alternate().into_iter().collect();
                // It has no alternate of its own, so this is tried once.
                lobby = dial::within(
                    name,
                    dial::dial(&url, name, &other, &through.trust, |_| true),
                )
                .await?;
            }
            PathMessage::No(NoWay::Away) if asks < ASKS => {
                asks += 1;
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
            PathMessage::No(why) => return Err(NoPath(why).into()),
            _ => anyhow::bail!("the lobby said something else than a way"),
        }
    }
}

async fn ask(lobby: &mut WtLink, ticket: &str) -> Result<PathMessage> {
    say(
        lobby,
        &PathMessage::Open {
            ticket: ticket.to_string(),
        },
    );
    let answer = tokio::time::timeout(CONNECT_TIMEOUT, lobby.reliable.recv())
        .await
        .context("the lobby did not say the way")?
        .context("the lobby hung up")?;
    PathMessage::decode(&answer).map_err(|e| anyhow::anyhow!("the lobby's answer: {e}"))
}

async fn to_host(endpoint: &quinn::Endpoint, host: SocketAddr, hash: [u8; 32]) -> Result<WtLink> {
    let host = super::plain(host);
    let url = dial::url_of(&host.to_string())?;
    let name = host.ip().to_string();
    let trust = Trust::Pinned(hash);
    dial::within(&name, async {
        let session =
            dial::attempt_from(endpoint, &url, &name, host, &trust, Some(DIAL_RTT)).await?;
        started(session, host, endpoint).await
    })
    .await
}

async fn started(session: Session, peer: SocketAddr, endpoint: &quinn::Endpoint) -> Result<WtLink> {
    let (send, recv) = session.open_bi().await?;
    let mut link = WtLink::spawn(session, send, recv, peer, LinkLimits::DIALLED);
    link.endpoint = Some(endpoint.clone());
    Ok(link)
}

fn say(link: &mut WtLink, message: &PathMessage) {
    link.send_reliable(message.encode());
}

#[cfg(test)]
mod tests;
