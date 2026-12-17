//! PCP's `MAP` (RFC 6887) and NAT-PMP's UDP mapping (RFC 6886), which share the gateway's port.
//! The socket is connected to the gateway, so the kernel drops everybody else's answers.

use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use super::{Protocol, Router, random};

/// The wait for each send of a request: two tries, under a second together. **Chosen**: the
/// gateway is one hop away.
const TRIES: [Duration; 2] = [Duration::from_millis(250), Duration::from_millis(500)];

const UDP: u8 = 17;

/// What a request came back with.
enum Reply {
    Granted {
        external_port: u16,
        lifetime: Duration,
    },
    Refused(u16),
    /// A PCP request answered in NAT-PMP's version.
    OnlyNatPmp,
}

pub(crate) struct Lease {
    server: SocketAddr,
    local: Ipv4Addr,
    port: u16,
    protocol: Protocol,
    /// PCP's: what ties a renewal or a removal to the request that made the mapping.
    nonce: [u8; 12],
    asked: Duration,
    external_port: u16,
    lifetime: Duration,
}

impl Lease {
    pub(crate) fn external_port(&self) -> u16 {
        self.external_port
    }

    pub(crate) fn protocol(&self) -> Protocol {
        self.protocol
    }

    pub(crate) fn lifetime(&self) -> Duration {
        self.lifetime
    }

    pub(crate) fn renew(&mut self) -> bool {
        let Some(Reply::Granted {
            external_port,
            lifetime,
        }) = self.ask(self.external_port, self.asked)
        else {
            return false;
        };
        self.external_port = external_port;
        self.lifetime = lifetime;
        true
    }

    /// A lifetime of zero removes what this machine made for this port, and nothing else.
    pub(crate) fn remove(&self) {
        if self.ask(0, Duration::ZERO).is_none() {
            log::debug!("router: no answer to the removal; the lease runs out by itself");
        }
    }

    fn ask(&self, external_port: u16, lifetime: Duration) -> Option<Reply> {
        let seconds = u32::try_from(lifetime.as_secs()).unwrap_or(u32::MAX);
        if self.protocol == Protocol::Pcp {
            let mut request = vec![2, 1, 0, 0];
            request.extend(seconds.to_be_bytes());
            request.extend(self.local.to_ipv6_mapped().octets());
            request.extend(self.nonce);
            request.extend([UDP, 0, 0, 0]);
            request.extend(self.port.to_be_bytes());
            request.extend(external_port.to_be_bytes());
            request.extend(Ipv4Addr::UNSPECIFIED.to_ipv6_mapped().octets());
            exchange(self.server, &request, |reply| self.read_pcp(reply, seconds))
        } else {
            let mut request = vec![0, 1, 0, 0];
            request.extend(self.port.to_be_bytes());
            request.extend(external_port.to_be_bytes());
            request.extend(seconds.to_be_bytes());
            exchange(self.server, &request, |reply| {
                self.read_nat_pmp(reply, seconds)
            })
        }
    }

    fn read_pcp(&self, reply: &[u8], asked: u32) -> Option<Reply> {
        if reply.len() >= 4 && reply[0] == 0 {
            return Some(Reply::OnlyNatPmp);
        }
        // A response is 60 bytes before options and at most 1100 (RFC 6887, 7).
        if reply.len() < 60 || reply.len() > 1100 || reply[0] != 2 || reply[1] != 0x81 {
            return None;
        }
        if reply[24..36] != self.nonce || reply[36] != UDP || be16(reply, 40) != self.port {
            return None;
        }
        let result = u16::from(reply[3]);
        Some(granted(result, be16(reply, 42), be32(reply, 4), asked))
    }

    fn read_nat_pmp(&self, reply: &[u8], asked: u32) -> Option<Reply> {
        if reply.len() != 16 || reply[0] != 0 || reply[1] != 0x81 || be16(reply, 8) != self.port {
            return None;
        }
        Some(granted(
            be16(reply, 2),
            be16(reply, 10),
            be32(reply, 12),
            asked,
        ))
    }
}

/// A success that opens no port, or none for any time, is a refusal. A removal (`asked` 0)
/// is answered with both zero.
fn granted(result: u16, external_port: u16, lifetime: u32, asked: u32) -> Reply {
    if result != 0 || (asked != 0 && (external_port == 0 || lifetime == 0)) {
        return Reply::Refused(result);
    }
    Reply::Granted {
        external_port,
        lifetime: Duration::from_secs(u64::from(lifetime)),
    }
}

fn be16(bytes: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([bytes[at], bytes[at + 1]])
}

fn be32(bytes: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

/// Sends `request` until `read` accepts an answer or the tries run out.
fn exchange(
    server: SocketAddr,
    request: &[u8],
    read: impl Fn(&[u8]) -> Option<Reply>,
) -> Option<Reply> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect(server).ok()?;
    let mut buffer = [0; 1101];
    for wait in TRIES {
        socket.send(request).ok()?;
        let until = Instant::now() + wait;
        loop {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            socket.set_read_timeout(Some(left)).ok()?;
            // An error other than the timeout is the gateway saying nothing listens there.
            match socket.recv(&mut buffer) {
                Ok(length) => {
                    if let Some(reply) = read(&buffer[..length]) {
                        return Some(reply);
                    }
                }
                Err(why) if matches!(why.kind(), std::io::ErrorKind::ConnectionRefused) => {
                    return None;
                }
                Err(_) => break,
            }
        }
    }
    None
}

/// Asks for `port` over PCP, and over NAT-PMP when the gateway answers that it speaks only that.
pub(crate) fn map(router: &Router, local: Ipv4Addr, port: u16, asked: Duration) -> Option<Lease> {
    let mut nonce = [0; 12];
    nonce[..8].copy_from_slice(&random().to_le_bytes());
    nonce[8..].copy_from_slice(&random().to_le_bytes()[..4]);
    let mut lease = Lease {
        server: router.pmp,
        local,
        port,
        protocol: Protocol::Pcp,
        nonce,
        asked,
        external_port: port,
        lifetime: asked,
    };
    let mut reply = lease.ask(port, asked)?;
    if matches!(reply, Reply::OnlyNatPmp) {
        lease.protocol = Protocol::NatPmp;
        reply = lease.ask(port, asked)?;
    }
    match reply {
        Reply::Granted {
            external_port,
            lifetime,
        } => {
            lease.external_port = external_port;
            lease.lifetime = lifetime;
            Some(lease)
        }
        Reply::Refused(result) => {
            log::debug!("router: {} refused, result {result}", lease.protocol);
            None
        }
        Reply::OnlyNatPmp => None,
    }
}
