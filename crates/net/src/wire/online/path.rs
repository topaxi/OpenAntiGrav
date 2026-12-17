//! What is said on a link that is there only to show the lobby which address a router gives a
//! socket (`docs/architecture/adr/0125-a-host-behind-a-router-is-reached-by-udp-hole-punching.md`):
//! the hosting socket of a player behind a router, kept for as long as their room lasts, and a
//! guest's, for one dial.

use std::net::{IpAddr, SocketAddr};

use oag_bytes::{Le, Reader};

use super::super::{Malformed, ReaderExt, put_string};

/// The messages of a path link, with tags of their own (`0x40..`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathMessage {
    /// To the lobby, first: whose socket this is. A host's or a joining guest's ticket, or the
    /// seat token of somebody on the way to their race.
    Open {
        /// The ticket.
        ticket: String,
    },
    /// Lobby to a host: send to `port` on the machine this link goes to, from which the lobby
    /// is about to dial the way a guest will.
    Rehearse {
        /// The port.
        port: u16,
    },
    /// Lobby to a host: send to this guest, who is about to dial.
    Punch {
        /// The guest's address, as the lobby saw it.
        to: SocketAddr,
    },
    /// Lobby to a guest: dial this host from this socket, now.
    To {
        /// The host's address, as the lobby saw it.
        to: SocketAddr,
        /// SHA-256 of the host's certificate.
        cert_hash: [u8; 32],
    },
    /// There is no way for this ticket.
    No(NoWay),
}

/// Why there is no way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoWay {
    /// The ticket is not, or no longer, good.
    Ticket,
    /// The host has an address of the other family only.
    OtherFamily,
    /// The host's link is being opened again: ask in a moment.
    Away,
}

impl PathMessage {
    /// The message as bytes.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        match self {
            Self::Open { ticket } => {
                out.push(0x40);
                put_string(&mut out, ticket);
            }
            Self::Rehearse { port } => {
                out.push(0x41);
                out.extend_from_slice(&port.to_le_bytes());
            }
            Self::Punch { to } => {
                out.push(0x42);
                put_addr(&mut out, *to);
            }
            Self::To { to, cert_hash } => {
                out.push(0x43);
                put_addr(&mut out, *to);
                out.extend_from_slice(cert_hash);
            }
            Self::No(why) => {
                out.push(0x44);
                out.push(match why {
                    NoWay::Ticket => 0,
                    NoWay::OtherFamily => 1,
                    NoWay::Away => 2,
                });
            }
        }
        out
    }

    /// Parses one message.
    ///
    /// # Errors
    ///
    /// [`Malformed`] for a truncated or unknown message, or bytes left over.
    pub fn decode(bytes: &[u8]) -> Result<Self, Malformed> {
        let mut r = Reader::new(bytes);
        let message = match r.u8()? {
            0x40 => Self::Open {
                ticket: r.string()?,
            },
            0x41 => Self::Rehearse { port: r.u16()? },
            0x42 => Self::Punch {
                to: take_addr(&mut r)?,
            },
            0x43 => Self::To {
                to: take_addr(&mut r)?,
                cert_hash: super::take_key(&mut r)?,
            },
            0x44 => Self::No(match r.u8()? {
                0 => NoWay::Ticket,
                1 => NoWay::OtherFamily,
                2 => NoWay::Away,
                _ => return Err(Malformed("unknown reason for no way")),
            }),
            _ => return Err(Malformed("unknown path message")),
        };
        r.end()?;
        Ok(message)
    }
}

fn put_addr(out: &mut Vec<u8>, addr: SocketAddr) {
    match addr.ip() {
        IpAddr::V4(ip) => {
            out.push(4);
            out.extend_from_slice(&ip.octets());
        }
        IpAddr::V6(ip) => {
            out.push(6);
            out.extend_from_slice(&ip.octets());
        }
    }
    out.extend_from_slice(&addr.port().to_le_bytes());
}

fn take_addr(r: &mut Reader<'_, Le>) -> Result<SocketAddr, Malformed> {
    let ip: IpAddr = match r.u8()? {
        4 => {
            let mut octets = [0; 4];
            octets.copy_from_slice(r.take(4)?);
            octets.into()
        }
        6 => {
            let mut octets = [0; 16];
            octets.copy_from_slice(r.take(16)?);
            octets.into()
        }
        _ => return Err(Malformed("an address of neither family")),
    };
    Ok(SocketAddr::new(ip, r.u16()?))
}

#[cfg(test)]
mod tests {
    use super::super::Message;
    use super::*;

    #[test]
    fn every_path_message_round_trips_and_none_is_a_lobby_message() {
        let addr = |text: &str| text.parse::<SocketAddr>().expect("an address");
        for message in [
            PathMessage::Open { ticket: "t".into() },
            PathMessage::Rehearse { port: 4435 },
            PathMessage::Punch {
                to: addr("192.0.2.1:9"),
            },
            PathMessage::To {
                to: addr("[2001:db8::1]:9"),
                cert_hash: [7; 32],
            },
            PathMessage::No(NoWay::Ticket),
            PathMessage::No(NoWay::OtherFamily),
            PathMessage::No(NoWay::Away),
        ] {
            let bytes = message.encode();
            assert!(Message::decode(&bytes).is_err());
            assert!(PathMessage::decode(&bytes[..bytes.len() - 1]).is_err());
            assert_eq!(PathMessage::decode(&bytes), Ok(message));
        }
        assert!(PathMessage::decode(&Message::ListRooms.encode()).is_err());
    }
}
