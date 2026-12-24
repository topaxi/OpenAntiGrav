//! [`Link`] over WebTransport (HTTP/3 over QUIC), native: the server's listener,
//! the client's connect, and the certificate a listener presents.
//!
//! **Two ways to know the server** ([`Trust`]). By default a listener mints a self-signed
//! ECDSA P-256 certificate per run, valid for 13 days (chosen: a browser's
//! `serverCertificateHashes` refuses one valid for more than 14), and a client accepts the
//! certificate with the SHA-256 it was told: LAN hosts, self-hosters and the race child. A
//! lobby given an operator's certificate files ([`CertificateFiles`]) presents a certificate
//! authority's instead, which a client accepts for the name it dialled. A refusal arrives in
//! milliseconds with its reason ([`CertRefusal`]).
//!
//! The crate is `web-transport-quinn`, chosen in a spike against `wtransport`
//! (both worked on this workspace's MSRV;
//! [ADR-0070](../../../docs/architecture/adr/0070-the-network-transport-is-webtransport.md)).
//! Its TLS and QUIC packet cryptography is `rind`, pure Rust, so no `aws-lc` C
//! build reaches the Android and iOS builds; `ring` stays only to mint the
//! certificate (`rcgen`) and hash it.
//! The async half runs on a tokio runtime of its own, two worker threads, shared
//! by every link in the process; a [`WtLink`] is a set of channels to it.

mod admit;
mod dial;
mod path;
mod served;
mod steady;
mod trust;
mod validity;

pub use dial::{NoAnswer, NoRoute, OtherFamily, connect_to, connect_trusting};
pub use path::{
    HostPath, NoPath, PUNCH_FOR, PUNCHES, Puncher, Rehearsal, Through, connect_through, reach,
};
pub use served::{CertificateFiles, RELOAD_EVERY};
pub use trust::{CertRefusal, Trust};

use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, mpsc};

use anyhow::{Context, Result, anyhow};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use web_time::Duration;
use web_transport_quinn::{SessionError, WebTransportError};

use crate::limits::{Budget, LogLimit};
use crate::link::Link;
use crate::stats::PathStats;

/// How long a client waits for the handshake. Chosen.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

/// The largest reliable message accepted, so a broken peer cannot ask for 4 GiB. Chosen: four
/// times the largest message this protocol sends (a resend chunk of [`crate::host::RESEND_CHUNK`]
/// ticks of twelve seats, about 64 KiB).
pub(crate) const MAX_RELIABLE: usize = 256 << 10;

/// Reliable messages a link holds that its owner has not read; the reader waits for room, which
/// stops the peer through QUIC's flow control. Chosen.
const IN_RELIABLE: usize = 4;

/// Datagrams a link holds that its owner has not read; the next is dropped. Chosen: four
/// seconds of a peer sending at the tick rate.
const IN_DATAGRAMS: usize = 256;

/// The datagrams a listener's link accepts each second: twice the tick rate, so a client that
/// repeats itself is covered and one that floods is not. Chosen.
pub const DATAGRAM_RATE: u32 = 120;

/// The datagrams a quiet link may then send at once, one second's worth. Chosen.
pub const DATAGRAM_BURST: u32 = 120;

/// The datagrams a dialled link accepts each second, and at once: a mixed room's server sends a
/// record and a state in two parts every tick, and twice that covers a bunched arrival. Chosen.
pub const SERVED_DATAGRAMS: u32 = 360;

/// Sessions a listener has accepted that its owner has not yet taken; the next is closed.
/// Chosen: a server polls every 5 ms.
const UNTAKEN: usize = 256;

/// How long a handshake may take, to the message stream open, before it is dropped. Chosen.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);

/// What one link may queue to send and what it takes in.
#[derive(Debug, Clone, Copy)]
pub struct LinkLimits {
    /// Bytes queued for the peer and not yet written; past it the peer is closed as not
    /// draining.
    pub out_bytes: usize,
    /// Datagrams accepted each second; the next is dropped.
    pub datagram_rate: u32,
    /// Datagrams a quiet link may then send at once.
    pub datagram_burst: u32,
    /// Reliable messages held that the owner has not read ([`IN_RELIABLE`]).
    pub in_reliable: usize,
    /// Datagrams held that the owner has not read ([`IN_DATAGRAMS`]).
    pub in_datagrams: usize,
    /// Bytes a second the link keeps up while it loses packets without queueing them
    /// ([`steady`]); 0 leaves its rate to QUIC.
    pub steady_rate: u64,
}

/// The most a race server sends one person: a mixed room's record and state at eight seats,
/// 60 times a second, with their headers. Chosen.
const SERVED_RATE: u64 = 180_000;

/// The most one person sends: eight inputs and their signature, 60 times a second. Chosen.
const INPUT_RATE: u64 = 32_000;

impl LinkLimits {
    /// A lobby: it sends lists, at most 192 KiB each, and refusals. It reads its links every
    /// 5 ms and no datagrams at all, so it holds next to none of what arrives: it keeps
    /// [`crate::online::server::MAX_CONNECTIONS`] of these. Chosen.
    pub const LOBBY: Self = Self {
        out_bytes: 512 << 10,
        datagram_rate: DATAGRAM_RATE,
        datagram_burst: DATAGRAM_BURST,
        in_reliable: 1,
        in_datagrams: 1,
        steady_rate: 0,
    };
    /// A race: a seat that asks for a resend from tick 0 is sent the whole history, 249 bytes a
    /// tick at twelve seats, so 16 MiB holds a 17 minute race. Chosen.
    pub const RACE: Self = Self {
        out_bytes: 16 << 20,
        datagram_rate: DATAGRAM_RATE,
        datagram_burst: DATAGRAM_BURST,
        in_reliable: IN_RELIABLE,
        in_datagrams: IN_DATAGRAMS,
        steady_rate: SERVED_RATE,
    };
    /// The end that dialled, a race's or a lobby's: only this end hears a server's states.
    pub const DIALLED: Self = Self {
        datagram_rate: SERVED_DATAGRAMS,
        datagram_burst: SERVED_DATAGRAMS,
        steady_rate: INPUT_RATE,
        ..Self::RACE
    };
}

fn runtime() -> &'static tokio::runtime::Runtime {
    static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("oag-net")
            .enable_all()
            .build()
            .expect("the network runtime starts")
    })
}

/// A listener's certificate and key, and the hash a client pins.
pub struct Identity {
    chain: Vec<CertificateDer<'static>>,
    key: PrivateKeyDer<'static>,
    hash: [u8; 32],
}

impl Identity {
    /// A fresh self-signed certificate for `localhost`, `127.0.0.1` and `::1`, and
    /// any extra names given (a LAN address, a host name).
    ///
    /// # Errors
    ///
    /// The certificate could not be generated.
    pub fn self_signed(extra_names: &[String]) -> Result<Self> {
        let key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256)?;
        let mut names = vec!["localhost".to_string(), "127.0.0.1".into(), "::1".into()];
        names.extend(extra_names.iter().cloned());
        let mut params = rcgen::CertificateParams::new(names)?;
        let now = std::time::SystemTime::now();
        params.not_before = (now - std::time::Duration::from_secs(3_600)).into();
        params.not_after = (now + std::time::Duration::from_secs(13 * 86_400)).into();
        let cert = params.self_signed(&key)?;
        Self::from_parts(
            vec![cert.der().clone()],
            PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der())),
        )
    }

    /// A chain (the server's own certificate first) and its key.
    fn from_parts(
        chain: Vec<CertificateDer<'static>>,
        key: PrivateKeyDer<'static>,
    ) -> Result<Self> {
        let leaf = chain
            .first()
            .ok_or_else(|| anyhow!("a certificate chain with no certificate"))?;
        let hash = sha256(leaf);
        Ok(Self { chain, key, hash })
    }

    /// The SHA-256 of the certificate, what a client pins.
    #[must_use]
    pub fn hash(&self) -> [u8; 32] {
        self.hash
    }

    /// [`Self::hash`] as 64 lowercase hex digits, as `--cert-hash` takes it.
    #[must_use]
    pub fn hash_hex(&self) -> String {
        hex(&self.hash)
    }
}

/// The SHA-256 a certificate is pinned by.
fn sha256(cert: &CertificateDer<'_>) -> [u8; 32] {
    let digest = ring::digest::digest(&ring::digest::SHA256, cert.as_ref());
    let mut hash = [0; 32];
    hash.copy_from_slice(digest.as_ref());
    hash
}

/// The one address a test build of the game hosts on: `OAG_TEST_HOST_LISTEN=127.0.0.2`, so a
/// lobby on `127.0.0.1` finds the hosting port closed and the host is reached only through the
/// lobby (`docs/networking/online-lobby.md`, part 20). Always `None` without the `test-cheats`
/// feature, which only dev-dependencies turn on.
#[must_use]
pub fn test_host_listen() -> Option<IpAddr> {
    #[cfg(feature = "test-cheats")]
    {
        return std::env::var("OAG_TEST_HOST_LISTEN").ok()?.parse().ok();
    }
    #[cfg_attr(feature = "test-cheats", expect(unreachable_code))]
    None
}

/// Bytes as lowercase hex.
#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Parses 64 hex digits (colons allowed between bytes) into a certificate hash.
///
/// # Errors
///
/// Anything that is not 32 bytes of hex.
pub fn parse_hash(text: &str) -> Result<[u8; 32]> {
    let digits: String = text.chars().filter(|c| *c != ':').collect();
    if digits.len() != 64 {
        return Err(anyhow!(
            "a certificate hash is 64 hex digits, got {}",
            digits.len()
        ));
    }
    let mut hash = [0; 32];
    for (i, byte) in hash.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&digits[i * 2..i * 2 + 2], 16)
            .with_context(|| format!("certificate hash: {text:?} is not hex"))?;
    }
    Ok(hash)
}

/// How long a link may go without sending before it sends a keep-alive. Chosen: well inside
/// QUIC's default idle timeout.
const KEEP_ALIVE: std::time::Duration = std::time::Duration::from_secs(5);

/// How long a link being dropped waits for its peer to acknowledge what it sent last. Chosen.
pub(crate) const FLUSH_ON_CLOSE: Duration = Duration::from_secs(1);

/// The close code of a link [`shutdown`] ended: its owner quit, and will not be back on it
/// ([`Link::peer_quit`]).
const QUIT: u32 = 2;

/// How long [`shutdown`] waits for the links to say goodbye: past [`FLUSH_ON_CLOSE`], which
/// each may spend on a peer that no longer answers. Chosen.
const SHUTDOWN_TIMEOUT: Duration = Duration::from_millis(1_500);

/// How long the last packet is given to leave the socket once every link has closed. Chosen.
const LAST_PACKET: Duration = Duration::from_millis(50);

/// The links of this process still writing, and the word that ends them all.
struct Writers {
    open: AtomicUsize,
    quit: tokio::sync::watch::Sender<()>,
}

fn writers() -> &'static Writers {
    static WRITERS: OnceLock<Writers> = OnceLock::new();
    WRITERS.get_or_init(|| Writers {
        open: AtomicUsize::new(0),
        quit: tokio::sync::watch::Sender::new(()),
    })
}

/// Closes every link of this process and waits, at most [`SHUTDOWN_TIMEOUT`], for the
/// goodbyes to leave. **A process calls it on its way out**: the runtime's threads stop with
/// `main`, and a peer that heard nothing keeps the session until its idle timeout (30 s),
/// the person's name with it (`docs/networking/online-lobby.md`, part 12).
pub fn shutdown() {
    let writers = writers();
    if writers.open.load(Ordering::SeqCst) == 0 {
        return;
    }
    writers.quit.send_replace(());
    let asked = web_time::Instant::now();
    while writers.open.load(Ordering::SeqCst) > 0 && asked.elapsed() < SHUTDOWN_TIMEOUT {
        std::thread::sleep(Duration::from_millis(2));
    }
    std::thread::sleep(LAST_PACKET);
}

enum Out {
    Datagram(Vec<u8>),
    Reliable(Vec<u8>),
}

impl Out {
    fn len(&self) -> usize {
        match self {
            Self::Datagram(bytes) | Self::Reliable(bytes) => bytes.len(),
        }
    }
}

/// One end of a WebTransport session.
pub struct WtLink {
    datagrams: tokio::sync::mpsc::Receiver<Vec<u8>>,
    reliable: tokio::sync::mpsc::Receiver<Vec<u8>>,
    out: tokio::sync::mpsc::UnboundedSender<Out>,
    /// Bytes in `out` not yet written.
    queued: Arc<AtomicUsize>,
    limits: LinkLimits,
    closed: Arc<Mutex<Option<String>>>,
    peer: SocketAddr,
    /// The other family's address of the name this link dialled, when it has one.
    alternate: Option<SocketAddr>,
    /// The socket this link was dialled from, `None` on a listener's end.
    endpoint: Option<web_transport_quinn::quinn::Endpoint>,
    session: web_transport_quinn::Session,
}

impl WtLink {
    /// The peer's address: on a listener's end the one the handshake completed at, so a peer
    /// cannot have forged it.
    #[must_use]
    pub fn peer(&self) -> SocketAddr {
        self.peer
    }

    /// Whether the peer's packets come from another address than [`Self::peer`] by now: its
    /// router gave its socket a new mapping. The new address is not told, because QUIC follows
    /// a packet before it has checked that the sender can be reached there; a new handshake
    /// proves one.
    #[must_use]
    pub fn moved(&self) -> bool {
        plain(self.session.remote_address()) != plain(self.peer)
    }

    /// The address of the other family that the dialled name also has, where this machine
    /// has a route to it.
    #[must_use]
    pub fn alternate(&self) -> Option<SocketAddr> {
        self.alternate
    }

    /// The SHA-256 of the certificate the peer presented; `None` on a listener's end, whose
    /// clients present none.
    #[must_use]
    pub fn peer_cert_hash(&self) -> Option<[u8; 32]> {
        let chain = (*self.session)
            .peer_identity()?
            .downcast::<Vec<CertificateDer<'static>>>()
            .ok()?;
        chain.first().map(sha256)
    }

    /// Wires a session and its reliable stream to channels, on the runtime.
    fn spawn(
        session: web_transport_quinn::Session,
        send: web_transport_quinn::SendStream,
        recv: web_transport_quinn::RecvStream,
        peer: SocketAddr,
        limits: LinkLimits,
    ) -> Self {
        let queued = Arc::new(AtomicUsize::new(0));
        let closed = Arc::new(Mutex::new(None));
        let close = {
            let closed = closed.clone();
            move |why: String| {
                let mut slot = closed
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                if slot.is_none() {
                    *slot = Some(why);
                }
            }
        };
        let (datagram_in, datagrams) = tokio::sync::mpsc::channel(limits.in_datagrams);
        let (reliable_in, reliable) = tokio::sync::mpsc::channel(limits.in_reliable);
        let (out, mut outgoing) = tokio::sync::mpsc::unbounded_channel::<Out>();
        let rt = runtime();

        let reader = session.clone();
        rt.spawn(async move {
            let mut budget = Budget::new(
                limits.datagram_rate,
                limits.datagram_burst,
                web_time::Instant::now(),
            );
            loop {
                match reader.read_datagram().await {
                    // Over budget: dropped before it is queued or decoded.
                    Ok(_) if !budget.take(web_time::Instant::now()) => {}
                    // The keep-alive of the other end's writer.
                    Ok(bytes) if bytes.is_empty() => {}
                    Ok(bytes) => match datagram_in.try_send(bytes.to_vec()) {
                        Ok(()) | Err(tokio::sync::mpsc::error::TrySendError::Full(_)) => {}
                        Err(tokio::sync::mpsc::error::TrySendError::Closed(_)) => break,
                    },
                    // The close is reported by the reliable reader below, once every message
                    // that arrived before it has been handed over: a close seen here first
                    // could be read ahead of a refusal still on its way to the queue.
                    Err(_) => break,
                }
            }
        });

        let on_close = close.clone();
        rt.spawn(async move {
            let mut recv = recv;
            loop {
                let mut len = [0u8; 4];
                if let Err(e) = recv.read_exact(&mut len).await {
                    on_close(format!("reliable stream: {e}"));
                    break;
                }
                let len = u32::from_le_bytes(len) as usize;
                if len > MAX_RELIABLE {
                    on_close(format!("reliable message of {len} bytes refused"));
                    break;
                }
                let mut bytes = vec![0; len];
                if let Err(e) = recv.read_exact(&mut bytes).await {
                    on_close(format!("reliable stream: {e}"));
                    break;
                }
                if reliable_in.send(bytes).await.is_err() {
                    break;
                }
            }
        });

        let counters = session.clone();
        let writer = session;
        let drained = queued.clone();
        let mut quit = writers().quit.subscribe();
        writers().open.fetch_add(1, Ordering::SeqCst);
        rt.spawn(async move {
            let mut send = send;
            let (mut code, mut reason): (u32, &[u8]) = (0, b"bye");
            loop {
                // A lobby can sit for minutes with nothing to say, and QUIC closes a quiet
                // connection: an empty datagram is the keep-alive (the other end drops it).
                let message = tokio::select! {
                    message = outgoing.recv() => message,
                    // The process is ending ([`shutdown`]).
                    _ = quit.changed() => {
                        (code, reason) = (QUIT, b"quit");
                        break;
                    }
                    () = tokio::time::sleep(KEEP_ALIVE) => {
                        let _ = writer.send_datagram(Vec::new().into());
                        continue;
                    }
                };
                let Some(message) = message else { break };
                drained.fetch_sub(message.len(), Ordering::Relaxed);
                match message {
                    // A datagram that will not go (too large, congestion) is lost,
                    // which the protocol's redundancy covers.
                    Out::Datagram(bytes) => {
                        let _ = writer.send_datagram(bytes.into());
                    }
                    Out::Reliable(bytes) => {
                        let len = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
                        if let Err(e) = send.write_all(&len.to_le_bytes()).await {
                            close(format!("reliable stream: {e}"));
                            break;
                        }
                        if let Err(e) = send.write_all(&bytes).await {
                            close(format!("reliable stream: {e}"));
                            break;
                        }
                    }
                }
            }
            // Closing the session now would discard what the stream has not yet delivered,
            // and the peer would read the close without the refusal sent just before it:
            // finish the stream and give the peer a moment to acknowledge it.
            if send.finish().is_ok() {
                let _ = tokio::time::timeout(FLUSH_ON_CLOSE, send.stopped()).await;
            }
            writer.close(code, reason);
            // The close is sent by tasks of its own: a shutdown waits for it to happen.
            let _ = tokio::time::timeout(FLUSH_ON_CLOSE, writer.closed()).await;
            writers().open.fetch_sub(1, Ordering::SeqCst);
        });

        Self {
            datagrams,
            reliable,
            out,
            queued,
            limits,
            closed,
            peer,
            alternate: None,
            endpoint: None,
            session: counters,
        }
    }
}

impl WtLink {
    /// Queues `message`, or closes the session when the peer has let more than the limit pile up.
    fn queue(&self, message: Out) {
        let len = message.len();
        let total = self.queued.fetch_add(len, Ordering::Relaxed) + len;
        if total > self.limits.out_bytes {
            let why = format!(
                "{} bytes queued to send and the peer does not drain them",
                self.limits.out_bytes
            );
            let mut slot = self
                .closed
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if slot.is_none() {
                *slot = Some(why);
                self.session.close(1, b"send queue full");
            }
            return;
        }
        let _ = self.out.send(message);
    }
}

impl Link for WtLink {
    fn send_datagram(&mut self, bytes: Vec<u8>) {
        self.queue(Out::Datagram(bytes));
    }
    fn recv_datagram(&mut self) -> Option<Vec<u8>> {
        self.datagrams.try_recv().ok()
    }
    fn send_reliable(&mut self, bytes: Vec<u8>) {
        self.queue(Out::Reliable(bytes));
    }
    fn recv_reliable(&mut self) -> Option<Vec<u8>> {
        self.reliable.try_recv().ok()
    }
    fn closed(&self) -> Option<String> {
        self.closed
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
    /// As of now: QUIC finds out what the path carries while the link runs, and goes back to
    /// the least when large packets get lost. A datagram over it is not sent at all.
    fn max_datagram(&self) -> usize {
        self.session.max_datagram_size()
    }
    fn peer_ip(&self) -> Option<std::net::IpAddr> {
        Some(self.peer.ip())
    }
    fn peer_quit(&self) -> bool {
        matches!(
            self.session.close_reason(),
            Some(SessionError::WebTransportError(WebTransportError::Closed(
                QUIT,
                _
            )))
        )
    }
    fn channel_binding(&self) -> Option<[u8; 32]> {
        let mut secret = [0; 32];
        (*self.session)
            .export_keying_material(&mut secret, b"EXPORTER-oag-lobby-hello", b"")
            .ok()?;
        Some(secret)
    }
    fn unsent(&self) -> Option<usize> {
        Some(self.queued.load(Ordering::Relaxed))
    }

    fn path(&self) -> Option<PathStats> {
        // `Session` derefs to quinn's `Connection`, whose `stats()` the session's own
        // shadows; the connection's carries the counters.
        let stats = (*self.session).stats();
        Some(PathStats {
            rtt: Some(self.session.rtt()),
            cwnd: Some(stats.path.cwnd),
            tx_bytes: stats.udp_tx.bytes,
            rx_bytes: stats.udp_rx.bytes,
            tx_datagrams: stats.udp_tx.datagrams,
            rx_datagrams: stats.udp_rx.datagrams,
            sent_packets: stats.path.sent_packets,
            lost_packets: stats.path.lost_packets,
            shim: None,
        })
    }
}

/// A server's listening socket. New sessions arrive through [`Self::accept`].
pub struct Listener {
    incoming: mpsc::Receiver<WtLink>,
    local: SocketAddr,
    endpoint: web_transport_quinn::quinn::Endpoint,
    /// The endpoint's own socket, for what is not QUIC ([`Self::puncher`]).
    socket: Arc<std::net::UdpSocket>,
    served: Arc<served::Served>,
    /// The operator's certificate files, when the certificate came from them.
    watch: Option<served::Watch>,
    /// Dropping the listener drops this, which ends the accept task and closes the socket,
    /// so the port is free for the next host in the same process.
    _stop: tokio::sync::oneshot::Sender<()>,
}

impl Listener {
    /// Listens on `addr` with `identity`'s certificate.
    ///
    /// # Errors
    ///
    /// The address could not be bound, or the certificate was refused.
    pub fn bind(addr: SocketAddr, identity: &Identity, limits: LinkLimits) -> Result<Self> {
        let rt = runtime();
        let _guard = rt.enter();
        let served = served::Served::new(identity)?;
        let (endpoint, socket) = server_on(addr, served.clone(), limits)
            .with_context(|| format!("listening on {addr}"))?;
        let local = endpoint.local_addr()?;
        let (found, incoming) = mpsc::sync_channel(UNTAKEN);
        let door = admit::Door::default();
        let refused = Arc::new(Mutex::new(LogLimit::default()));
        let (stop, mut stopped) = tokio::sync::oneshot::channel::<()>();
        let server = endpoint.clone();
        rt.spawn(async move {
            loop {
                let arrival = tokio::select! {
                    arrival = server.accept() => arrival,
                    _ = &mut stopped => break,
                };
                let Some(arrival) = arrival else { break };
                // The address the handshake completes at, or it does not complete. The
                // connection's own may have moved, unproven, by the time it is read.
                let peer = arrival.remote_address();
                let mut ticket = match door.arrive(peer.ip(), arrival.remote_address_validated()) {
                    admit::Verdict::Take(ticket) => ticket,
                    admit::Verdict::Retry => {
                        // Errs only for an arrival that has been retried, which is proven.
                        let _ = arrival.retry();
                        continue;
                    }
                    admit::Verdict::Refuse => {
                        arrival.refuse();
                        warn(&refused, || {
                            format!("net: {peer}: too many handshakes under way")
                        });
                        continue;
                    }
                };
                let found = found.clone();
                let refused = refused.clone();
                tokio::spawn(async move {
                    let shaken = tokio::time::timeout(HANDSHAKE_TIMEOUT, async {
                        let conn = arrival.await.map_err(|e| format!("no connection: {e}"))?;
                        if !ticket.prove() {
                            conn.close(0u32.into(), b"busy");
                            return Err("too many handshakes under way".to_string());
                        }
                        let session = web_transport_quinn::Request::accept(conn)
                            .await
                            .map_err(|e| format!("no session asked for: {e}"))?
                            .ok()
                            .await
                            .map_err(|e| format!("session refused: {e}"))?;
                        let (send, recv) = session
                            .accept_bi()
                            .await
                            .map_err(|e| format!("no reliable stream: {e}"))?;
                        Ok::<_, String>((session, send, recv))
                    })
                    .await;
                    match shaken {
                        Ok(Ok((session, send, recv))) => {
                            // A full queue drops the link, which closes its session.
                            let _ =
                                found.try_send(WtLink::spawn(session, send, recv, peer, limits));
                        }
                        Ok(Err(e)) => warn(&refused, || format!("net: {peer}: {e}")),
                        Err(_) => warn(&refused, || {
                            format!("net: {peer}: no handshake in {HANDSHAKE_TIMEOUT:?}")
                        }),
                    }
                });
            }
            server.close(0u32.into(), crate::ended::HOST_STOPPED.as_bytes());
        });
        Ok(Self {
            incoming,
            local,
            endpoint,
            socket: Arc::new(socket),
            served,
            watch: None,
            _stop: stop,
        })
    }

    /// Listens on `addr` with the certificate of `files`, read again when they change
    /// ([`Self::refresh`]).
    ///
    /// # Errors
    ///
    /// The files cannot be used, or the address could not be bound.
    pub fn bind_with_files(
        addr: SocketAddr,
        files: CertificateFiles,
        limits: LinkLimits,
    ) -> Result<Self> {
        let (watch, identity) = served::Watch::start(files)?;
        let mut listener = Self::bind(addr, &identity, limits)?;
        listener.watch = Some(watch);
        Ok(listener)
    }

    /// Looks at the certificate files again when it is time; open sessions keep theirs.
    pub fn refresh(&mut self) {
        if let Some(watch) = &mut self.watch {
            watch.refresh(&self.served);
        }
    }

    /// The SHA-256 of the certificate new connections are shown.
    #[must_use]
    pub fn cert_hash(&self) -> [u8; 32] {
        self.served.hash()
    }

    /// [`Self::cert_hash`] and those of the certificates shown before it, newest first.
    #[must_use]
    pub fn served_hashes(&self) -> Vec<[u8; 32]> {
        self.served.hashes()
    }

    /// When the certificate new connections are shown ends, if it can be read.
    #[must_use]
    pub fn certificate_ends(&self) -> Option<std::time::SystemTime> {
        self.served.ends()
    }

    /// This listener's socket as what opens a way in through the router in front of it
    /// (`docs/architecture/adr/0125-a-host-behind-a-router-is-reached-by-udp-hole-punching.md`).
    /// The port stays taken until it is dropped too.
    #[must_use]
    pub fn puncher(&self) -> Puncher {
        Puncher::new(self.endpoint.clone(), self.socket.clone())
    }

    /// The address actually bound (a port of 0 resolved).
    #[must_use]
    pub fn local_addr(&self) -> SocketAddr {
        self.local
    }

    /// A session that has connected since the last call, if any.
    pub fn accept(&mut self) -> Option<WtLink> {
        self.incoming.try_recv().ok()
    }
}

/// One of a listener's warnings, under its limit.
fn warn(limit: &Mutex<LogLimit>, line: impl FnOnce() -> String) {
    limit
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .warn(line);
}

/// A listening socket on `addr`. **`[::]` takes IPv4 too on every system**, not only where
/// that is the default: a player's host must answer whichever family its lobby link uses, and
/// the link may move to the other (`online-lobby.md`, part 18).
fn bind_listening(addr: SocketAddr) -> std::io::Result<std::net::UdpSocket> {
    if addr.ip() != std::net::Ipv6Addr::UNSPECIFIED {
        return std::net::UdpSocket::bind(addr);
    }
    let socket = socket2::Socket::new(
        socket2::Domain::IPV6,
        socket2::Type::DGRAM,
        Some(socket2::Protocol::UDP),
    )?;
    // A system that cannot (OpenBSD) keeps the two apart.
    let _ = socket.set_only_v6(false);
    socket.bind(&addr.into())?;
    Ok(socket.into())
}

/// An address with an IPv4 one in its own form, however the socket spells it.
fn plain(addr: SocketAddr) -> SocketAddr {
    SocketAddr::new(addr.ip().to_canonical(), addr.port())
}

/// The endpoint a [`Listener`] accepts on: `web_transport_quinn`'s own setup, except that the
/// certificate is asked of `served` at each handshake rather than fixed. With it, a second
/// handle to its socket.
fn server_on(
    addr: SocketAddr,
    served: Arc<served::Served>,
    limits: LinkLimits,
) -> Result<(web_transport_quinn::quinn::Endpoint, std::net::UdpSocket)> {
    use web_transport_quinn::{crypto, quinn};
    let mut tls = rustls::ServerConfig::builder_with_provider(crypto::default_provider()?)
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .with_no_client_auth()
        .with_cert_resolver(served);
    tls.alpn_protocols = vec![web_transport_quinn::ALPN.as_bytes().to_vec()];
    let tls: crypto::QuicServerConfig = tls.try_into()?;
    let mut config = crypto::server_config(Arc::new(tls))?;
    config.transport_config(Arc::new(admit::transport(&limits)));
    let socket = bind_listening(addr)?;
    let second = socket.try_clone()?;
    let endpoint = quinn::Endpoint::new(
        crypto::endpoint_config()?,
        Some(config),
        socket,
        quinn::default_runtime().ok_or_else(|| anyhow!("no async runtime"))?,
    )?;
    Ok((endpoint, second))
}

/// Connects to the server at `addr` (`host:port`), accepting only the certificate
/// whose SHA-256 is `hash`. Blocks for at most five seconds.
///
/// # Errors
///
/// As [`connect_trusting`].
pub fn connect(addr: &str, hash: [u8; 32]) -> Result<WtLink> {
    connect_trusting(addr, &Trust::Pinned(hash))
}

impl std::fmt::Debug for Identity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Identity")
            .field("hash", &hex(&self.hash))
            .finish_non_exhaustive()
    }
}

impl std::fmt::Debug for WtLink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WtLink")
            .field("peer", &self.peer)
            .finish_non_exhaustive()
    }
}

impl std::fmt::Debug for Listener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Listener")
            .field("local", &self.local)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::{Control, PROTOCOL};

    fn wait<T>(mut poll: impl FnMut() -> Option<T>) -> T {
        let start = std::time::Instant::now();
        loop {
            if let Some(value) = poll() {
                return value;
            }
            assert!(
                start.elapsed() < std::time::Duration::from_secs(5),
                "timed out"
            );
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }

    /// A host that stops frees its port: the second HOST GAME of a session binds the same one.
    #[test]
    fn dropping_a_listener_frees_its_port() {
        let identity = Identity::self_signed(&[]).expect("certificate");
        let first = Listener::bind(
            "127.0.0.1:0".parse().expect("addr"),
            &identity,
            LinkLimits::RACE,
        )
        .expect("bind");
        let addr = first.local_addr();
        drop(first);
        let started = std::time::Instant::now();
        loop {
            match Listener::bind(addr, &identity, LinkLimits::RACE) {
                Ok(_) => break,
                Err(e) => assert!(
                    started.elapsed() < std::time::Duration::from_secs(5),
                    "the port stayed taken: {e:#}"
                ),
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }

    /// The spike's claim, kept: both channel kinds both ways over a real socket on
    /// localhost, the certificate pinned, and a wrong pin refused by the handshake
    /// rather than by a timeout.
    #[test]
    fn a_session_carries_both_kinds_and_a_wrong_pin_is_refused() {
        let identity = Identity::self_signed(&[]).expect("certificate");
        let mut listener = Listener::bind(
            "127.0.0.1:0".parse().expect("addr"),
            &identity,
            LinkLimits::RACE,
        )
        .expect("bind");
        let addr = listener.local_addr().to_string();

        let wrong = connect(&addr, [7; 32]).expect_err("a wrong pin connected");
        let why = format!("{wrong:#}");
        assert!(why.contains("certificate"), "{why}");

        let mut client = connect(&addr, identity.hash()).expect("connect");
        client.send_control(&Control::Hello {
            flies: Vec::new(),
            chooses: false,
            family: String::new(),
            title: String::new(),
            livery: String::new(),
            protocol: PROTOCOL,
            name: "test".into(),
            team: String::new(),
            token: String::new(),
        });
        let mut server = wait(|| listener.accept());
        let hello = wait(|| server.recv_control()).expect("parses");
        assert!(matches!(
            hello,
            Control::Hello {
                protocol: PROTOCOL,
                ..
            }
        ));
        server.send_reliable(vec![5; 3000]);
        assert_eq!(wait(|| client.recv_reliable()), vec![5; 3000]);
        client.send_datagram(vec![1, 2, 3]);
        assert_eq!(wait(|| server.recv_datagram()), vec![1, 2, 3]);
        server.send_datagram(vec![4]);
        assert_eq!(wait(|| client.recv_datagram()), vec![4]);
        assert!(client.max_datagram() >= 1_200, "{}", client.max_datagram());
        // The overlay's counters: a link that fell back to the default `None` would
        // show a blank RTT and zero rates.
        let path = client.path().expect("a WebTransport link keeps counters");
        assert!(path.rtt.is_some(), "{path:?}");
        assert!(path.tx_bytes > 0 && path.rx_bytes > 0, "{path:?}");
        assert!(path.tx_datagrams > 0 && path.rx_datagrams > 0, "{path:?}");
    }

    /// A UDP relay to `server` that delays every datagram by 50 ms and holds every fifth back
    /// until [`OVERTAKEN_BY`] more have gone past it. The depth is counted in datagrams, not in
    /// time: a starved relay thread reads a backlog at once, and a time would let all of it
    /// overtake. Returns where to dial instead.
    fn reordering_relay(server: SocketAddr) -> SocketAddr {
        use std::collections::VecDeque;
        use std::net::UdpSocket;
        use std::time::{Duration, Instant};
        /// Past QUIC's own 3 and short of ours.
        const OVERTAKEN_BY: u32 = 8;
        let front = UdpSocket::bind("127.0.0.1:0").expect("a port");
        let back = UdpSocket::bind("127.0.0.1:0").expect("a port");
        let here = front.local_addr().expect("addr");
        std::thread::spawn(move || {
            let pause = Some(Duration::from_millis(1));
            front.set_read_timeout(pause).expect("a timeout");
            back.set_read_timeout(pause).expect("a timeout");
            let mut client = None;
            let mut queued: VecDeque<(Instant, bool, Vec<u8>)> = VecDeque::new();
            // Per direction: how many came in, and the ones held back with the count and the
            // time that release them. The time is for a link gone quiet.
            let mut counts = [0u32; 2];
            let mut held: [VecDeque<(u32, Instant, Vec<u8>)>; 2] = Default::default();
            let mut buffer = [0; 65536];
            let ends = Instant::now() + Duration::from_secs(20);
            while Instant::now() < ends {
                for up in [true, false] {
                    let way = usize::from(up);
                    let from = if up { &front } else { &back };
                    while let Ok((len, source)) = from.recv_from(&mut buffer) {
                        if up {
                            client = Some(source);
                        }
                        counts[way] += 1;
                        let now = Instant::now();
                        let due = now + Duration::from_millis(50);
                        let bytes = buffer[..len].to_vec();
                        if counts[way] % 5 == 0 {
                            let until = counts[way] + OVERTAKEN_BY;
                            held[way].push_back((until, now + Duration::from_millis(60), bytes));
                        } else {
                            queued.push_back((due, up, bytes));
                        }
                        while held[way]
                            .front()
                            .is_some_and(|(until, ..)| *until <= counts[way])
                        {
                            if let Some((.., bytes)) = held[way].pop_front() {
                                queued.push_back((due, up, bytes));
                            }
                        }
                    }
                    while held[way]
                        .front()
                        .is_some_and(|(_, late, _)| *late <= Instant::now())
                    {
                        if let Some((.., bytes)) = held[way].pop_front() {
                            queued.push_back((
                                Instant::now() + Duration::from_millis(50),
                                up,
                                bytes,
                            ));
                        }
                    }
                }
                while queued
                    .front()
                    .is_some_and(|(due, ..)| *due <= Instant::now())
                {
                    let Some((_, up, bytes)) = queued.pop_front() else {
                        break;
                    };
                    if up {
                        let _ = back.send_to(&bytes, server);
                    } else if let Some(client) = client {
                        let _ = front.send_to(&bytes, client);
                    }
                }
            }
        });
        here
    }

    /// A race's worth of datagrams over a link that reorders them and drops none: hardly any
    /// may be called lost, or the window shrinks under the race's rate.
    #[test]
    fn a_link_that_reorders_is_not_read_as_one_that_loses() {
        let identity = Identity::self_signed(&[]).expect("certificate");
        let mut listener = Listener::bind(
            "127.0.0.1:0".parse().expect("addr"),
            &identity,
            LinkLimits::RACE,
        )
        .expect("bind");
        let through = reordering_relay(listener.local_addr()).to_string();
        let mut client = connect(&through, identity.hash()).expect("connect");
        client.send_reliable(vec![1]);
        let mut server = wait(|| listener.accept());
        wait(|| server.recv_reliable());
        for _ in 0..600 {
            server.send_datagram(vec![0; 400]);
            client.send_datagram(vec![0; 400]);
            while client.recv_datagram().is_some() {}
            while server.recv_datagram().is_some() {}
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        for (end, link) in [("dialling", &client), ("listening", &server)] {
            let path = link.path().expect("counters");
            assert!(
                path.lost_packets * 50 < path.sent_packets,
                "{end}: {} of {} called lost",
                path.lost_packets,
                path.sent_packets
            );
        }
    }

    /// A UDP relay to `server` that delays every datagram by 50 ms and carries `bytes_per_second`
    /// each way: what does not fit is dropped, as a narrow or lossy link drops it.
    fn narrow_relay(server: SocketAddr, bytes_per_second: f64) -> SocketAddr {
        use std::net::UdpSocket;
        use std::time::{Duration, Instant};
        let front = UdpSocket::bind("127.0.0.1:0").expect("a port");
        let back = UdpSocket::bind("127.0.0.1:0").expect("a port");
        let here = front.local_addr().expect("addr");
        std::thread::spawn(move || {
            let pause = Some(Duration::from_millis(1));
            front.set_read_timeout(pause).expect("a timeout");
            back.set_read_timeout(pause).expect("a timeout");
            let mut client = None;
            let mut held: std::collections::VecDeque<(Instant, bool, Vec<u8>)> = Default::default();
            let mut buffer = [0; 65536];
            let mut room = [0.0f64; 2];
            let mut filled = Instant::now();
            let ends = Instant::now() + Duration::from_secs(30);
            while Instant::now() < ends {
                let more = filled.elapsed().as_secs_f64() * bytes_per_second;
                filled = Instant::now();
                for room in &mut room {
                    *room = (*room + more).min(8_000.0);
                }
                for up in [true, false] {
                    let from = if up { &front } else { &back };
                    while let Ok((len, source)) = from.recv_from(&mut buffer) {
                        if up {
                            client = Some(source);
                        }
                        if room[usize::from(up)] >= len as f64 {
                            room[usize::from(up)] -= len as f64;
                            let due = Instant::now() + Duration::from_millis(50);
                            held.push_back((due, up, buffer[..len].to_vec()));
                        }
                    }
                }
                while held.front().is_some_and(|(due, ..)| *due <= Instant::now()) {
                    let Some((_, up, bytes)) = held.pop_front() else {
                        break;
                    };
                    if up {
                        let _ = back.send_to(&bytes, server);
                    } else if let Some(client) = client {
                        let _ = front.send_to(&bytes, client);
                    }
                }
            }
        });
        here
    }

    /// A race's ticks over a link that carries less than they take, both ways: what arrives
    /// stays recent, whatever had to be dropped, and a reliable message still gets through.
    #[test]
    fn a_link_narrower_than_the_race_drops_old_ticks_and_keeps_the_new_ones_recent() {
        use std::time::{Duration, Instant};
        const SENT: u32 = 800;
        let identity = Identity::self_signed(&[]).expect("certificate");
        let mut listener = Listener::bind(
            "127.0.0.1:0".parse().expect("addr"),
            &identity,
            LinkLimits::RACE,
        )
        .expect("bind");
        let through = narrow_relay(listener.local_addr(), 20_000.0).to_string();
        let mut client = connect(&through, identity.hash()).expect("connect");
        client.send_reliable(vec![1]);
        let mut server = wait(|| listener.accept());
        wait(|| server.recv_reliable());
        let number = |bytes: Vec<u8>| u32::from_le_bytes(bytes[..4].try_into().expect("a number"));
        let numbered = |n: u32, len: usize| {
            let mut bytes = vec![0; len];
            bytes[..4].copy_from_slice(&n.to_le_bytes());
            bytes
        };
        // Both ends send a few times what the link carries. Inputs are smaller than this in a
        // race, and need a narrower link to queue; the queue is what is under test.
        let started = Instant::now();
        let mut heard = [0u32; 2];
        let mut behind = [0u32; 2];
        let mut answered = None;
        for n in 0..SENT {
            server.send_datagram(numbered(n, 800));
            client.send_datagram(numbered(n, 800));
            if n == SENT / 2 {
                server.send_reliable(vec![2]);
            }
            while let Some(bytes) = client.recv_datagram() {
                heard[0] = heard[0].max(number(bytes));
            }
            while let Some(bytes) = server.recv_datagram() {
                heard[1] = heard[1].max(number(bytes));
            }
            if answered.is_none() && client.recv_reliable().is_some() {
                answered = Some(n - SENT / 2);
            }
            if n >= SENT * 3 / 4 {
                for (behind, heard) in behind.iter_mut().zip(heard) {
                    *behind = (*behind).max(n - heard);
                }
            }
            let due = started + Duration::from_secs_f64(f64::from(n + 1) / 60.0);
            std::thread::sleep(due.saturating_duration_since(Instant::now()));
        }
        // 60 sends a second, so 90 behind is a second and a half.
        assert!(
            behind[0] < 90,
            "the listener's ticks arrive {} sends late",
            behind[0]
        );
        assert!(
            behind[1] < 90,
            "the dialler's inputs arrive {} sends late",
            behind[1]
        );
        assert!(answered.is_some(), "a reliable message never arrived");
    }

    /// An empty certificate field asks for an authority's certificate; a hash pins.
    #[test]
    fn a_certificate_field_means_an_authority_when_empty_and_a_pin_otherwise() {
        assert_eq!(Trust::from_field("  ").expect("empty"), Trust::authority());
        let hex = "ab".repeat(32);
        assert_eq!(
            Trust::from_field(&hex).expect("a hash"),
            Trust::Pinned([0xab; 32])
        );
        assert!(Trust::from_field("abc").is_err());
    }

    #[test]
    fn a_hash_round_trips_through_hex() {
        let hash: [u8; 32] = std::array::from_fn(|i| i as u8 * 7);
        assert_eq!(parse_hash(&hex(&hash)).expect("parses"), hash);
        let colons: Vec<String> = hash.iter().map(|b| format!("{b:02X}")).collect();
        assert_eq!(parse_hash(&colons.join(":")).expect("parses"), hash);
        assert!(parse_hash("abc").is_err());
    }
}
