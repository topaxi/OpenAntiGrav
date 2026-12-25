//! Which of a server name's two addresses a client reaches (`oag_net::wt`), over real sockets on
//! both loopbacks, with the addresses given rather than looked up.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};

use oag_net::wt::{CertRefusal, Identity, LinkLimits, Listener, Trust, connect_to};

use crate::pki::Authority;

const V4: Ipv4Addr = Ipv4Addr::LOCALHOST;
const V6: Ipv6Addr = Ipv6Addr::LOCALHOST;

fn listener(addr: SocketAddr, identity: &Identity) -> Listener {
    Listener::bind(addr, identity, LinkLimits::LOBBY).expect("binds")
}

/// A server that answers on one family only, both ways round: the client is on it soon, and
/// still knows the other address.
#[test]
fn a_server_that_answers_one_family_only_is_reached_either_way() {
    let identity = Identity::self_signed(&[]).expect("certificate");
    let trust = Trust::Pinned(identity.hash());
    for (up, down) in [(IpAddr::from(V4), IpAddr::from(V6)), (V6.into(), V4.into())] {
        // Its port on the other family is held and silent, so no other test's server answers there.
        let (server, _held) =
            std::iter::repeat_with(|| listener(SocketAddr::new(up, 0), &identity))
                .find_map(|server| {
                    let held = UdpSocket::bind((down, server.local_addr().port())).ok()?;
                    Some((server, held))
                })
                .expect("a port free on both families");
        let port = server.local_addr().port();
        let (up, down) = (SocketAddr::new(up, port), SocketAddr::new(down, port));
        let started = std::time::Instant::now();
        let link = connect_to("localhost", &[down, up], &trust).expect("one family answers");
        let took = started.elapsed();
        assert_eq!(link.peer(), up);
        assert_eq!(link.alternate(), Some(down));
        assert!(took < std::time::Duration::from_secs(3), "{up}: {took:?}");
    }
}

/// Where both answer, the link is the IPv4 one whatever order the name lists them in.
#[test]
fn ipv4_is_the_link_where_both_families_answer() {
    let identity = Identity::self_signed(&[]).expect("certificate");
    // `[::]` takes IPv4 too where the system has `net.ipv6.bindv6only=0`, Linux's default.
    let server = listener(SocketAddr::new(Ipv6Addr::UNSPECIFIED.into(), 0), &identity);
    let port = server.local_addr().port();
    let both = [
        SocketAddr::new(V6.into(), port),
        SocketAddr::new(V4.into(), port),
    ];
    let link = connect_to("localhost", &both, &Trust::Pinned(identity.hash())).expect("connects");
    assert_eq!(link.peer(), both[1]);
    assert_eq!(link.alternate(), Some(both[0]));
    let alone =
        connect_to("localhost", &both[..1], &Trust::Pinned(identity.hash())).expect("connects");
    assert_eq!(alone.alternate(), None);
}

/// A certificate authority's certificate is judged against the name over either family.
#[test]
fn the_certificate_is_checked_by_name_on_both_families() {
    let dir = oag_testdata::scratch::dir("net-dial");
    let authority = Authority::new();
    let trust = authority.trust();
    let files = authority.issue(dir.path(), "localhost");
    for ip in [V4.into(), V6.into()] {
        let server =
            Listener::bind_with_files(SocketAddr::new(ip, 0), files.clone(), LinkLimits::LOBBY)
                .expect("binds");
        let addr = [server.local_addr()];
        connect_to("localhost", &addr, &trust).expect("the name is the certificate's");
        let refused = connect_to("other.example", &addr, &trust).expect_err("another name");
        assert_eq!(
            refused.downcast_ref::<CertRefusal>(),
            Some(&CertRefusal::WrongName),
            "{ip}: {refused:#}"
        );
    }
}
