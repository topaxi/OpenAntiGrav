//! Asks the default gateway to forward one UDP port to this machine: PCP (RFC 6887), NAT-PMP
//! (RFC 6886) and UPnP IGD, in that order. The mapping is leased for a short time, renewed while
//! the [`Mapping`] is held and removed when it is dropped
//! (`docs/networking/online-lobby.md`, "The router port").
//!
//! Only the default gateway is ever spoken to and only its answers are read. Nothing is asked for
//! but this one port, and an entry somebody else holds is left alone.
#![cfg(not(target_arch = "wasm32"))]

mod http;
mod pmp;
mod upnp;

use std::hash::{BuildHasher, Hasher, RandomState};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};

/// The lease asked for: short, so a game that died leaves the port open for no longer than this.
/// It is renewed at half of what the router grants. **Chosen.**
pub const LEASE: Duration = Duration::from_secs(120);

/// The least time between two renewals, whatever lifetime a router claims to grant.
const RENEW_FLOOR: Duration = Duration::from_secs(1);

/// The gateway and where on it each protocol is spoken to.
#[derive(Debug, Clone)]
pub struct Router {
    /// The only address whose answers are read.
    pub gateway: Ipv4Addr,
    /// Where PCP and NAT-PMP requests go.
    pub pmp: SocketAddr,
    /// Where the UPnP search goes. The gateway itself and the SSDP group: some routers answer
    /// only one, and a desktop firewall may drop the answer to the group.
    pub search: Vec<SocketAddr>,
}

impl Router {
    /// `gateway` on the protocols' own ports.
    #[must_use]
    pub fn at(gateway: Ipv4Addr) -> Self {
        Self {
            gateway,
            pmp: SocketAddr::new(gateway.into(), 5351),
            search: vec![
                SocketAddr::new(gateway.into(), 1900),
                SocketAddr::from(([239, 255, 255, 250], 1900)),
            ],
        }
    }

    /// The default IPv4 gateway of this machine, where it has one.
    #[must_use]
    pub fn default_gateway() -> Option<Self> {
        let device = netdev::get_default_gateway()
            .inspect_err(|why| log::debug!("router: no default gateway: {why}"))
            .ok()?;
        device.ipv4.first().copied().map(Self::at)
    }

    /// The address of this machine on the way to the gateway.
    fn local(&self) -> Option<Ipv4Addr> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
        socket.connect(self.pmp).ok()?;
        match socket.local_addr().ok()?.ip() {
            IpAddr::V4(local) => Some(local),
            IpAddr::V6(_) => None,
        }
    }
}

/// How a port was opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Protocol {
    Pcp,
    NatPmp,
    Upnp,
}

impl std::fmt::Display for Protocol {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Pcp => "PCP",
            Self::NatPmp => "NAT-PMP",
            Self::Upnp => "UPnP",
        })
    }
}

/// What the router said, as far as it has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// No answer yet.
    Asking,
    /// The router forwards this port of its own to ours. It need not be the port asked for.
    Open {
        external_port: u16,
        protocol: Protocol,
    },
    /// No mapping: no router answered, or it would not.
    No,
}

#[derive(Debug)]
struct Held {
    state: State,
    dropped: bool,
    done: bool,
}

#[derive(Debug)]
struct Shared {
    held: Mutex<Held>,
    changed: Condvar,
}

/// The removals still on their way, for [`flush`].
static REMOVING: (Mutex<usize>, Condvar) = (Mutex::new(0), Condvar::new());

/// Every mapping started, for [`shutdown`].
static ALL: Mutex<Vec<Weak<Shared>>> = Mutex::new(Vec::new());

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One UDP port being asked of the router, on a thread of its own. Dropping it has the port
/// closed again without blocking; [`flush`] waits for that before a process exits.
#[derive(Debug)]
pub struct Mapping {
    shared: Arc<Shared>,
}

impl Mapping {
    /// Starts asking for the local UDP `port` to be forwarded, by `router`, or by the default
    /// gateway when that is `None`. Returns at once.
    #[must_use]
    pub fn start(port: u16, router: Option<Router>) -> Self {
        Self::start_leased(port, router, LEASE)
    }

    /// [`Mapping::start`] with a lease other than [`LEASE`].
    #[must_use]
    pub fn start_leased(port: u16, router: Option<Router>, lease: Duration) -> Self {
        let shared = Arc::new(Shared {
            held: Mutex::new(Held {
                state: State::Asking,
                dropped: false,
                done: false,
            }),
            changed: Condvar::new(),
        });
        let worker = Arc::clone(&shared);
        {
            let mut all = lock(&ALL);
            all.retain(|held| held.strong_count() > 0);
            all.push(Arc::downgrade(&shared));
        }
        let spawned = std::thread::Builder::new()
            .name("portmap".into())
            .spawn(move || run(&worker, port, router, lease));
        if let Err(why) = spawned {
            log::debug!("router: no thread: {why}");
            let mut held = lock(&shared.held);
            held.state = State::No;
            held.done = true;
        }
        Self { shared }
    }

    /// Where the asking stands.
    #[must_use]
    pub fn state(&self) -> State {
        lock(&self.shared.held).state
    }

    /// Waits at most `limit` for an answer. [`State::Asking`] when none came: the asking goes
    /// on, and a port opened later is still renewed and removed.
    #[must_use]
    pub fn wait(&self, limit: Duration) -> State {
        let held = lock(&self.shared.held);
        let (held, _) = self
            .shared
            .changed
            .wait_timeout_while(held, limit, |held| held.state == State::Asking)
            .unwrap_or_else(PoisonError::into_inner);
        held.state
    }
}

impl Drop for Mapping {
    fn drop(&mut self) {
        release(&self.shared);
    }
}

/// Waits at most `limit` for the dropped mappings to be removed: what a process does last.
pub fn flush(limit: Duration) {
    let removing = lock(&REMOVING.0);
    drop(
        REMOVING
            .1
            .wait_timeout_while(removing, limit, |left| *left > 0),
    );
}

/// Removes every mapping still held and waits at most `limit` for that: what a process that
/// is about to exit does, for a mapping a thread of its own still holds.
pub fn shutdown(limit: Duration) {
    for shared in lock(&ALL).drain(..).filter_map(|held| held.upgrade()) {
        release(&shared);
    }
    flush(limit);
}

fn release(shared: &Shared) {
    let mut held = lock(&shared.held);
    if !held.dropped && !held.done {
        *lock(&REMOVING.0) += 1;
    }
    held.dropped = true;
    shared.changed.notify_all();
}

/// The router a test build of the game is told to ask instead of the gateway, whatever the
/// lobby's address: `OAG_TEST_ROUTER=pmp,search`, both `address:port`. Always `None` without
/// the `test-router` feature, which only dev-dependencies turn on.
#[must_use]
pub fn test_router() -> Option<Router> {
    #[cfg(feature = "test-router")]
    {
        let told = std::env::var("OAG_TEST_ROUTER").ok()?;
        let (pmp, search) = told.split_once(',')?;
        let pmp: SocketAddr = pmp.parse().ok()?;
        let IpAddr::V4(gateway) = pmp.ip() else {
            return None;
        };
        return Some(Router {
            gateway,
            pmp,
            search: vec![search.parse().ok()?],
        });
    }
    #[cfg_attr(feature = "test-router", expect(unreachable_code))]
    None
}

/// A mapping the router granted: what keeps it and what takes it away.
enum Lease {
    Pmp(pmp::Lease),
    Upnp(upnp::Lease),
}

impl Lease {
    fn external_port(&self) -> u16 {
        match self {
            Self::Pmp(lease) => lease.external_port(),
            Self::Upnp(lease) => lease.external_port(),
        }
    }

    fn protocol(&self) -> Protocol {
        match self {
            Self::Pmp(lease) => lease.protocol(),
            Self::Upnp(_) => Protocol::Upnp,
        }
    }

    fn renew_in(&self) -> Duration {
        let lifetime = match self {
            Self::Pmp(lease) => lease.lifetime(),
            Self::Upnp(lease) => lease.lifetime(),
        };
        (lifetime / 2).max(RENEW_FLOOR)
    }

    fn renew(&mut self) -> bool {
        match self {
            Self::Pmp(lease) => lease.renew(),
            Self::Upnp(lease) => lease.renew(),
        }
    }

    fn remove(&self) {
        match self {
            Self::Pmp(lease) => lease.remove(),
            Self::Upnp(lease) => lease.remove(),
        }
    }
}

fn negotiate(port: u16, router: Option<Router>, lifetime: Duration) -> Option<Lease> {
    let router = router.or_else(Router::default_gateway)?;
    let local = router.local()?;
    pmp::map(&router, local, port, lifetime)
        .map(Lease::Pmp)
        .or_else(|| upnp::map(&router, local, port, lifetime).map(Lease::Upnp))
}

fn run(shared: &Shared, port: u16, router: Option<Router>, lifetime: Duration) {
    let lease = negotiate(port, router, lifetime);
    let state = lease.as_ref().map_or(State::No, |lease| State::Open {
        external_port: lease.external_port(),
        protocol: lease.protocol(),
    });
    match &lease {
        Some(lease) => log::info!(
            "router: opened UDP port {} ({})",
            lease.external_port(),
            lease.protocol()
        ),
        None => log::debug!("router: no port mapping for UDP port {port}"),
    }
    lock(&shared.held).state = state;
    shared.changed.notify_all();
    if let Some(mut lease) = lease {
        hold(shared, &mut lease);
        lease.remove();
    }
    let mut held = lock(&shared.held);
    held.done = true;
    if held.dropped {
        *lock(&REMOVING.0) -= 1;
        REMOVING.1.notify_all();
    }
}

/// Renews `lease` until the handle is dropped. A renewal that fails is tried again at the next
/// turn: the router may only be restarting.
fn hold(shared: &Shared, lease: &mut Lease) {
    loop {
        let due = Instant::now() + lease.renew_in();
        let mut held = lock(&shared.held);
        while !held.dropped {
            let left = due.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            held = shared
                .changed
                .wait_timeout(held, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        if held.dropped {
            return;
        }
        drop(held);
        if !lease.renew() {
            log::debug!("router: the port mapping was not renewed");
        }
    }
}

/// A number another device on the network cannot guess, from the seed std draws from the system.
fn random() -> u64 {
    RandomState::new().build_hasher().finish()
}
