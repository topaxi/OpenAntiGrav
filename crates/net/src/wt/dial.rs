//! Which of a server name's addresses a client dials.
//!
//! A name may have an IPv4 and an IPv6 address, and which family the link uses is not neutral:
//! the lobby checks a hosting port at the address the offer came from, and a home router
//! usually forwards IPv4 only (`docs/networking/online-lobby.md`, part 18). So IPv4 is dialled
//! first and the other family [`STAGGER`] later, or at once when IPv4 fails; the first to
//! answer wins. The certificate is judged against the name whichever address answers.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};

use anyhow::{Context, Result, anyhow};
use web_time::Duration;
use web_transport_quinn::{Session, crypto, quinn};

use super::{CONNECT_TIMEOUT, LinkLimits, Trust, WtLink, runtime, trust};

/// How long IPv4 has to answer before the other family is dialled beside it. Chosen: past
/// most round trips, and short for a player whose IPv4 path is dead.
const STAGGER: Duration = Duration::from_millis(400);

/// This machine has no route to the address, so no dial can reach it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("this machine has no {} route to that address", family(.v6))]
pub struct NoRoute {
    /// Whether the address is an IPv6 one.
    pub v6: bool,
}

/// Nothing answered the dial in time. Its message names the address, so it is for the log.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("connecting to {what}: no answer in {:?}", CONNECT_TIMEOUT)]
pub struct NoAnswer {
    /// The name or address dialled.
    pub what: String,
}

/// Connects to the server at `addr` (`host:port`), accepting what `trust` says. Blocks for at
/// most five seconds.
///
/// # Errors
///
/// The handshake failed or timed out ([`NoAnswer`]), or no address is routable from here
/// ([`NoRoute`]). A refused certificate is a [`super::CertRefusal`] (find any of them with
/// `downcast_ref`).
pub fn connect_trusting(addr: &str, trust: &Trust) -> Result<WtLink> {
    let url = url_of(addr)?;
    runtime().block_on(within(addr, dial_named(&url, trust)))
}

/// Looks the server of `url` up and dials it.
pub(super) async fn dial_named(url: &url::Url, trust: &Trust) -> Result<WtLink> {
    let (name, found) = look_up(url).await?;
    dial(url, &name, &found, trust, routable).await
}

/// The name a server's certificate is judged against, and its addresses.
async fn look_up(url: &url::Url) -> Result<(String, Vec<SocketAddr>)> {
    let port = url.port().unwrap_or(443);
    Ok(match url.host() {
        Some(url::Host::Domain(domain)) => {
            let found = tokio::net::lookup_host((domain, port))
                .await
                .with_context(|| format!("looking up {domain:?}"))?;
            (domain.to_string(), found.collect())
        }
        Some(url::Host::Ipv4(ip)) => (ip.to_string(), vec![(ip, port).into()]),
        Some(url::Host::Ipv6(ip)) => (ip.to_string(), vec![(ip, port).into()]),
        None => return Err(anyhow!("{url} names no host")),
    })
}

/// [`look_up`], keeping the one address of each family that this machine has a route to.
pub(super) async fn look_up_routable(url: &url::Url) -> Result<(String, Vec<SocketAddr>)> {
    let (name, found) = look_up(url).await?;
    Ok((name, order(&found, routable)?))
}

/// [`connect_trusting`] with the addresses given rather than looked up: `name` is what the
/// certificate is judged against.
///
/// # Errors
///
/// As [`connect_trusting`].
pub fn connect_to(name: &str, addrs: &[SocketAddr], trust: &Trust) -> Result<WtLink> {
    let port = addrs.first().map_or(443, SocketAddr::port);
    let url = url_of(&format!("{name}:{port}"))?;
    let name = url
        .host_str()
        .unwrap_or(name)
        .trim_matches(['[', ']'])
        .to_string();
    runtime().block_on(async { within(&name, dial(&url, &name, addrs, trust, routable)).await })
}

/// The same server over its other address family, for a link that has to be tried there.
#[derive(Debug, Clone)]
pub struct OtherFamily {
    name: String,
    /// The address the link is on, and the one to move to.
    from: SocketAddr,
    addr: SocketAddr,
    trust: Trust,
}

impl OtherFamily {
    /// What `link`, dialled as `server` (`host:port`) under `trust`, can move to; `None` for
    /// a server with one family, or one this machine cannot route to.
    #[must_use]
    pub fn of(link: &WtLink, server: &str, trust: &Trust) -> Option<Self> {
        let name = server.rsplit_once(':').map_or(server, |(name, _)| name);
        Some(Self {
            name: name.to_string(),
            from: link.peer(),
            addr: link.alternate()?,
            trust: trust.clone(),
        })
    }

    /// The way back, once a link has moved.
    #[must_use]
    pub fn reversed(&self) -> Self {
        Self {
            from: self.addr,
            addr: self.from,
            ..self.clone()
        }
    }

    /// Connects over it. Blocks for at most five seconds.
    ///
    /// # Errors
    ///
    /// As [`connect_trusting`].
    pub fn dial(&self) -> Result<WtLink> {
        connect_to(&self.name, &[self.addr], &self.trust)
    }
}

fn family(v6: &bool) -> &'static str {
    if *v6 { "IPv6" } else { "IPv4" }
}

pub(super) fn url_of(addr: &str) -> Result<url::Url> {
    url::Url::parse(&format!("https://{addr}/oag"))
        .with_context(|| format!("--connect {addr:?} is not host:port"))
}

pub(super) async fn within<T>(what: &str, work: impl Future<Output = Result<T>>) -> Result<T> {
    tokio::time::timeout(CONNECT_TIMEOUT, work)
        .await
        .map_err(|_| NoAnswer { what: what.into() })?
}

/// Whether this machine has a route to `addr`. Connecting a UDP socket only looks the route
/// up: nothing is sent.
fn routable(addr: SocketAddr) -> bool {
    UdpSocket::bind(any_of(addr))
        .and_then(|socket| socket.connect(addr))
        .is_ok()
}

pub(super) fn any_of(addr: SocketAddr) -> SocketAddr {
    let any: IpAddr = if addr.is_ipv4() {
        Ipv4Addr::UNSPECIFIED.into()
    } else {
        Ipv6Addr::UNSPECIFIED.into()
    };
    SocketAddr::new(any, 0)
}

/// The addresses to dial, in order: the first routable IPv4 one, then the first routable IPv6
/// one.
fn order(found: &[SocketAddr], routable: impl Fn(SocketAddr) -> bool) -> Result<Vec<SocketAddr>> {
    let plain = |addr: &SocketAddr| SocketAddr::new(addr.ip().to_canonical(), addr.port());
    let found: Vec<SocketAddr> = found.iter().map(plain).collect();
    let pick = |v4: bool| {
        found
            .iter()
            .copied()
            .find(|addr| addr.is_ipv4() == v4 && routable(*addr))
    };
    let picked: Vec<SocketAddr> = pick(true).into_iter().chain(pick(false)).collect();
    if picked.is_empty() {
        let first = found
            .first()
            .ok_or_else(|| anyhow!("the name has no address"))?;
        return Err(NoRoute {
            v6: first.is_ipv6(),
        }
        .into());
    }
    Ok(picked)
}

pub(super) async fn dial(
    url: &url::Url,
    name: &str,
    found: &[SocketAddr],
    trust: &Trust,
    routable: fn(SocketAddr) -> bool,
) -> Result<WtLink> {
    let addrs = order(found, routable).with_context(|| format!("connecting to {name}"))?;
    let ((session, endpoint), winner) = match addrs[..] {
        [only] => (attempt(url, name, only, trust).await?, only),
        [first, second, ..] => either(url, name, (first, second), trust).await?,
        [] => return Err(anyhow!("the name has no address")),
    };
    let peer = session.remote_address();
    let (send, recv) = session.open_bi().await?;
    let mut link = WtLink::spawn(session, send, recv, peer, LinkLimits::DIALLED);
    link.alternate = addrs.into_iter().find(|addr| *addr != winner);
    link.endpoint = Some(endpoint);
    Ok(link)
}

/// `first`, with `second` beside it after [`STAGGER`] or as soon as `first` fails. A refused
/// certificate is final: the other address is the same server's.
async fn either(
    url: &url::Url,
    name: &str,
    (first, second): (SocketAddr, SocketAddr),
    trust: &Trust,
) -> Result<(Dialled, SocketAddr)> {
    let refused = |e: &anyhow::Error| e.downcast_ref::<super::CertRefusal>().is_some();
    let mut one = std::pin::pin!(attempt(url, name, first, trust));
    let mut early = None;
    tokio::select! {
        done = &mut one => match done {
            Ok(session) => return Ok((session, first)),
            Err(e) if refused(&e) => return Err(e),
            Err(e) => early = Some(e),
        },
        () = tokio::time::sleep(STAGGER) => {}
    }
    let mut two = std::pin::pin!(attempt(url, name, second, trust));
    if let Some(e) = early {
        return two
            .await
            .map(|session| (session, second))
            .map_err(|other| if refused(&other) { other } else { e });
    }
    tokio::select! {
        done = &mut one => match done {
            Ok(session) => Ok((session, first)),
            Err(e) if refused(&e) => Err(e),
            Err(e) => two.await.map(|session| (session, second)).map_err(|_| e),
        },
        done = &mut two => match done {
            Ok(session) => Ok((session, second)),
            Err(e) if refused(&e) => Err(e),
            Err(_) => one.await.map(|session| (session, first)),
        },
    }
}

/// A session, and the socket it was dialled from.
type Dialled = (Session, quinn::Endpoint);

async fn attempt(url: &url::Url, name: &str, addr: SocketAddr, trust: &Trust) -> Result<Dialled> {
    let endpoint =
        client_endpoint(addr).with_context(|| format!("connecting to {name} at {addr}"))?;
    let session = attempt_from(&endpoint, url, name, addr, trust, None).await?;
    Ok((session, endpoint))
}

/// A socket of its own to dial `addr` from.
pub(super) fn client_endpoint(addr: SocketAddr) -> Result<quinn::Endpoint> {
    Ok(quinn::Endpoint::new(
        crypto::endpoint_config()?,
        None,
        UdpSocket::bind(any_of(addr))?,
        quinn::default_runtime().ok_or_else(|| anyhow!("no async runtime"))?,
    )?)
}

/// One handshake from a socket that is already there. `rtt` is the round trip assumed until
/// one is measured, which spaces the first retries; `None` leaves quinn's.
pub(super) async fn attempt_from(
    endpoint: &quinn::Endpoint,
    url: &url::Url,
    name: &str,
    addr: SocketAddr,
    trust: &Trust,
    rtt: Option<Duration>,
) -> Result<Session> {
    let (mut config, refused) = trust::client(trust)?;
    let mut transport = super::admit::tolerant(LinkLimits::DIALLED.steady_rate);
    transport.datagram_send_buffer_size(super::admit::DIALLED_SEND_QUEUE);
    if let Some(rtt) = rtt {
        transport.initial_rtt(rtt);
    }
    config.transport_config(std::sync::Arc::new(transport));
    let connected: Result<Session> = async {
        let conn = endpoint.connect_with(config, addr, name)?.await?;
        Ok(Session::connect(conn, url.clone()).await?)
    }
    .await;
    connected.map_err(|e| {
        let why = *refused
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        why.map_or(e, |why| anyhow!(why))
            .context(format!("connecting to {name} at {addr}"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn addr(text: &str) -> SocketAddr {
        text.parse().expect("an address")
    }

    #[test]
    fn ipv4_is_dialled_first_and_only_what_has_a_route() {
        let both = [
            addr("[2001:db8::1]:9"),
            addr("192.0.2.1:9"),
            addr("192.0.2.2:9"),
        ];
        assert_eq!(
            order(&both, |_| true).expect("routable"),
            vec![addr("192.0.2.1:9"), addr("[2001:db8::1]:9")]
        );
        assert_eq!(
            order(&both, |a| a.is_ipv6()).expect("routable"),
            vec![addr("[2001:db8::1]:9")]
        );
    }

    #[test]
    fn an_address_with_no_route_is_refused_by_family_without_a_dial() {
        let only = [addr("[2001:db8::1]:9")];
        let error = order(&only, |_| false).expect_err("no route");
        assert_eq!(error.downcast_ref::<NoRoute>(), Some(&NoRoute { v6: true }));
        let mapped = [addr("[::ffff:192.0.2.1]:9")];
        let error = order(&mapped, |_| false).expect_err("no route");
        assert_eq!(
            error.downcast_ref::<NoRoute>(),
            Some(&NoRoute { v6: false })
        );
    }

    /// The dial's time running out is told apart by type, not by its words.
    #[test]
    fn a_dial_nothing_answers_is_a_no_answer() {
        let waited =
            runtime().block_on(within("192.0.2.1:9", std::future::pending::<Result<()>>()));
        let error = waited.expect_err("nothing answers");
        assert!(error.downcast_ref::<NoAnswer>().is_some(), "{error:#}");
    }
}
