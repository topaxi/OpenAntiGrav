//! What a host offers the lobby, and in what order: the port the router gave over IPv4, this
//! machine's own port otherwise, one move to the lobby's other address family and one plain
//! local port after a refused mapped one (`docs/networking/online-lobby.md`, part 19). The
//! menus and `--online-host` both walk this one sequence.

use std::net::IpAddr;

use oag_net::online::server::HOST_ASK_INTERVAL;
use web_time::{Duration, Instant};

/// How long an offer waits for the router. A gateway that answers nothing is given up on in
/// 1.75 s (PCP, then the UPnP search), so this covers it. **Chosen.**
pub(crate) const ROUTER_WAIT: Duration = Duration::from_secs(2);

/// Over the lobby's limit, so a second offer on one link does not arrive early. **Chosen.**
const MARGIN: Duration = Duration::from_millis(200);

/// Whether a lobby at `lobby` is out on the internet, so a router stands to be asked. A lobby on
/// this machine or this network needs no port opened.
#[must_use]
pub(crate) fn beyond_the_router(lobby: IpAddr) -> bool {
    match lobby.to_canonical() {
        IpAddr::V4(v4) => {
            let shared = matches!(v4.octets(), [100, 64..=127, ..]);
            !(v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || shared)
        }
        IpAddr::V6(v6) => {
            !(v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_unique_local()
                || v6.is_unicast_link_local())
        }
    }
}

/// What to do about a refused port check.
#[derive(Debug, PartialEq)]
pub(crate) enum Next {
    /// Dial the lobby's other address and offer there.
    OtherFamily,
    /// Offer again on this link, no sooner than the lobby takes it.
    ThisLink(Instant),
    /// Tell the player.
    GiveUp,
}

/// The offers made for one room.
#[derive(Debug, Clone, Default)]
pub(crate) struct Offers {
    /// The link to the lobby is IPv4, the only kind a mapped port is good for.
    v4: bool,
    dials: u8,
    /// The port of the last offer, and when it went.
    sent: Option<(u16, Instant)>,
    /// The router's port was offered and refused.
    mapped_refused: bool,
    /// The local port was offered over IPv4.
    local_tried_v4: bool,
    /// An offer asked for a way through the router.
    punch_asked: bool,
}

impl Offers {
    /// Offers over a link to the lobby at `lobby`.
    pub(crate) fn over(lobby: IpAddr) -> Self {
        let mut offers = Self::default();
        offers.moved(lobby);
        offers
    }

    /// The link is now to the lobby at `lobby`.
    pub(crate) fn moved(&mut self, lobby: IpAddr) {
        self.v4 = lobby.to_canonical().is_ipv4();
    }

    /// The port to offer now, with `local` listened on and `mapped` the router's port for it.
    pub(crate) fn port(&mut self, local: u16, mapped: Option<u16>) -> u16 {
        let port = match mapped {
            Some(mapped) if self.v4 && !self.mapped_refused => mapped,
            _ => local,
        };
        self.local_tried_v4 |= self.v4 && port == local;
        self.sent = Some((port, Instant::now()));
        port
    }

    /// Whether nothing is left to offer should the one just given be refused: it is then also
    /// the one to ask for a way through the router with
    /// (`docs/architecture/adr/0125-a-host-behind-a-router-is-reached-by-udp-hole-punching.md`).
    pub(crate) fn last(&self, local: u16, other: bool) -> bool {
        self.clone().plan(local, other) == Next::GiveUp
    }

    /// [`Self::last`], and the offer about to go is the one that asks.
    pub(crate) fn punch(&mut self, local: u16, other: bool) -> bool {
        let last = self.last(local, other);
        self.punch_asked |= last;
        last
    }

    /// The lobby could not reach the last offer. `local` as above, `other` whether the lobby has
    /// another address. A dial that failed is put to this again.
    pub(crate) fn refused(&mut self, local: u16, other: bool) -> Next {
        match self.plan(local, other) {
            // A dial of the other family that failed leaves the offer before it as the last,
            // and it did not ask: it goes once more, asking.
            Next::GiveUp if !self.punch_asked => match self.sent {
                Some((_, at)) => Next::ThisLink(at + HOST_ASK_INTERVAL + MARGIN),
                None => Next::GiveUp,
            },
            next => next,
        }
    }

    fn plan(&mut self, local: u16, other: bool) -> Next {
        let Some((port, at)) = self.sent else {
            return Next::GiveUp;
        };
        self.mapped_refused |= port != local;
        let local_owed = self.mapped_refused && !self.local_tried_v4;
        if other && (self.dials == 0 || (local_owed && !self.v4 && self.dials == 1)) {
            self.dials += 1;
            Next::OtherFamily
        } else if local_owed && self.v4 {
            Next::ThisLink(at + HOST_ASK_INTERVAL + MARGIN)
        } else {
            Next::GiveUp
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOCAL: u16 = 4435;
    const V4: &str = "203.0.113.1";
    const V6: &str = "2001:db8::1";

    /// Walks a sequence in which every offer is refused: each offer as `(family, port)`, and
    /// whether it waited on its link.
    fn walk(start: &str, other: Option<&str>, mapped: Option<u16>) -> Vec<(bool, u16, bool)> {
        let mut here: IpAddr = start.parse().unwrap();
        let mut there: Option<IpAddr> = other.map(|a| a.parse().unwrap());
        let mut offers = Offers::over(here);
        let mut waited = false;
        let mut seen = Vec::new();
        let mut lasts = 0;
        loop {
            seen.push((here.is_ipv4(), offers.port(LOCAL, mapped), waited));
            lasts += u32::from(offers.punch(LOCAL, there.is_some()));
            assert!(seen.len() < 6, "it does not end: {seen:?}");
            waited = false;
            match offers.refused(LOCAL, there.is_some()) {
                Next::OtherFamily => {
                    let other = there.replace(here).unwrap();
                    here = other;
                    offers.moved(here);
                }
                Next::ThisLink(_) => waited = true,
                Next::GiveUp => {
                    assert_eq!(lasts, 1, "only the last offer says it is");
                    assert!(offers.last(LOCAL, there.is_some()));
                    return seen;
                }
            }
        }
    }

    #[test]
    fn with_no_mapping_or_the_same_port_it_is_one_try_a_family() {
        for mapped in [None, Some(LOCAL)] {
            assert_eq!(walk(V4, None, mapped), [(true, LOCAL, false)]);
            assert_eq!(
                walk(V4, Some(V6), mapped),
                [(true, LOCAL, false), (false, LOCAL, false)]
            );
            assert_eq!(
                walk(V6, Some(V4), mapped),
                [(false, LOCAL, false), (true, LOCAL, false)]
            );
        }
    }

    #[test]
    fn a_refused_router_port_is_followed_by_the_local_one_once() {
        const MAPPED: u16 = 50_000;
        assert_eq!(
            walk(V4, None, Some(MAPPED)),
            [(true, MAPPED, false), (true, LOCAL, true)]
        );
        assert_eq!(
            walk(V4, Some(V6), Some(MAPPED)),
            [
                (true, MAPPED, false),
                (false, LOCAL, false),
                (true, LOCAL, false)
            ]
        );
        assert_eq!(
            walk(V6, Some(V4), Some(MAPPED)),
            [
                (false, LOCAL, false),
                (true, MAPPED, false),
                (true, LOCAL, true)
            ]
        );
    }

    #[test]
    fn a_dial_that_fails_falls_back_to_this_link() {
        let mut offers = Offers::over(V4.parse().unwrap());
        offers.port(LOCAL, Some(50_000));
        assert!(!offers.punch(LOCAL, true));
        assert_eq!(offers.refused(LOCAL, true), Next::OtherFamily);
        assert!(matches!(offers.refused(LOCAL, true), Next::ThisLink(_)));
        offers.port(LOCAL, Some(50_000));
        assert!(
            offers.punch(LOCAL, true),
            "the last offer asks for the router to be opened"
        );
        assert_eq!(offers.refused(LOCAL, true), Next::GiveUp);
    }

    /// The other family's dial fails after an offer that did not ask: it goes again, asking.
    #[test]
    fn an_offer_that_did_not_ask_goes_once_more_when_the_other_family_fails() {
        let mut offers = Offers::over(V4.parse().unwrap());
        offers.port(LOCAL, None);
        assert!(!offers.punch(LOCAL, true));
        assert_eq!(offers.refused(LOCAL, true), Next::OtherFamily);
        assert!(matches!(offers.refused(LOCAL, true), Next::ThisLink(_)));
        offers.port(LOCAL, None);
        assert!(offers.punch(LOCAL, true));
        assert_eq!(offers.refused(LOCAL, true), Next::GiveUp);
    }

    #[test]
    fn only_a_lobby_on_the_internet_has_the_router_asked() {
        for home in [
            "127.0.0.1",
            "10.1.2.3",
            "192.168.1.5",
            "172.20.0.1",
            "169.254.3.4",
            "100.64.0.1",
            "0.0.0.0",
            "::1",
            "fd00::1",
            "fe80::1",
            "::ffff:192.168.1.5",
        ] {
            assert!(!beyond_the_router(home.parse().unwrap()), "{home}");
        }
        for away in ["203.0.113.1", "8.8.8.8", "100.128.0.1", "2001:db8::1"] {
            assert!(beyond_the_router(away.parse().unwrap()), "{away}");
        }
    }
}
