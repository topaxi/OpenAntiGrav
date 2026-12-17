//! A router that is not there: PCP, NAT-PMP, SSDP and the UPnP web server on localhost, each
//! behaving as told, and what the crate then asks of it.
#![cfg(not(target_arch = "wasm32"))]

use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use oag_portmap::{Mapping, Protocol, Router, State, flush, shutdown};

const HERE: Ipv4Addr = Ipv4Addr::LOCALHOST;
/// Long enough for every protocol to give up.
const WAIT: Duration = Duration::from_secs(8);
const PORT: u16 = 47_611;
const OURS: &str = "OpenAntiGrav race host";

#[derive(Clone, Copy, PartialEq, Debug)]
#[allow(clippy::enum_variant_names)]
enum Pmp {
    /// PCP grants this external port.
    Grant(u16),
    /// Speaks NAT-PMP only, and grants this external port.
    NatPmp(u16),
    Refuse,
    /// Grants, but to a request this machine did not make.
    WrongNonce,
    Oversized,
    Garbage,
    Silent,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Upnp {
    Works,
    /// Refuses any lease with an end.
    PermanentOnly,
    /// Keeps no description with an entry.
    ForgetsNames,
    /// Will not say who holds a port.
    NoLookup,
    ControlElsewhere,
    LocationElsewhere,
    /// The search is answered from an address that is not the gateway's.
    AnswerFromElsewhere,
    Oversized,
    OversizedHeader,
    Garbage,
    Hangs,
    Absent,
}

#[derive(Clone, Debug, PartialEq)]
struct Entry {
    external: u16,
    client: String,
    internal: u16,
    description: String,
    lease: u32,
}

/// An address of this machine that is not the gateway's. macOS has only 127.0.0.1 on its
/// loopback, so what needs a second one is left out there.
#[cfg(not(target_os = "macos"))]
const ELSEWHERE: Ipv4Addr = Ipv4Addr::new(127, 0, 0, 2);
#[cfg(target_os = "macos")]
const ELSEWHERE: Ipv4Addr = HERE;

/// What the fake saw.
#[derive(Default, Debug)]
struct Seen {
    /// `(lifetime, internal port, suggested external)` of each PCP or NAT-PMP mapping request.
    maps: Vec<(u32, u16, u16)>,
    /// The UPnP actions, in order.
    actions: Vec<String>,
    entries: Vec<Entry>,
}

struct Fake {
    router: Router,
    seen: Arc<Mutex<Seen>>,
    /// Connections made to the address that is not the gateway's.
    elsewhere: TcpListener,
}

impl Fake {
    fn new(pmp: Pmp, upnp: Upnp) -> Self {
        Self::with(pmp, upnp, Vec::new())
    }

    fn with(pmp: Pmp, upnp: Upnp, entries: Vec<Entry>) -> Self {
        let seen = Arc::new(Mutex::new(Seen {
            entries,
            ..Seen::default()
        }));
        let pmp_socket = UdpSocket::bind((HERE, 0)).unwrap();
        let search = UdpSocket::bind((HERE, 0)).unwrap();
        let web = TcpListener::bind((HERE, 0)).unwrap();
        // Another host: all of 127/8 is this machine on Linux, and not the gateway's address.
        let elsewhere = TcpListener::bind((ELSEWHERE, 0)).unwrap();
        elsewhere.set_nonblocking(true).unwrap();
        let router = Router {
            gateway: HERE,
            pmp: pmp_socket.local_addr().unwrap(),
            search: vec![search.local_addr().unwrap()],
        };
        let web_addr = web.local_addr().unwrap();
        let other = elsewhere.local_addr().unwrap();
        let log = Arc::clone(&seen);
        std::thread::spawn(move || serve_pmp(&pmp_socket, pmp, &log));
        if upnp != Upnp::Absent {
            let location = match upnp {
                Upnp::LocationElsewhere => format!("http://{other}/root.xml"),
                _ => format!("http://{web_addr}/root.xml"),
            };
            let from = (upnp == Upnp::AnswerFromElsewhere)
                .then(|| UdpSocket::bind((ELSEWHERE, 0)).unwrap());
            std::thread::spawn(move || serve_search(&search, from.as_ref(), &location));
            let log = Arc::clone(&seen);
            std::thread::spawn(move || {
                for stream in web.incoming().flatten() {
                    serve_web(stream, upnp, other, &log);
                }
            });
        }
        Self {
            router,
            seen,
            elsewhere,
        }
    }

    fn ask(&self) -> (Mapping, State) {
        let mapping = Mapping::start(PORT, Some(self.router.clone()));
        let state = mapping.wait(WAIT);
        (mapping, state)
    }

    fn actions(&self) -> Vec<String> {
        self.seen.lock().unwrap().actions.clone()
    }

    fn entries(&self) -> Vec<Entry> {
        self.seen.lock().unwrap().entries.clone()
    }
}

fn close(mapping: Mapping) {
    drop(mapping);
    flush(WAIT);
}

fn serve_pmp(socket: &UdpSocket, mode: Pmp, seen: &Mutex<Seen>) {
    let mut buffer = [0; 1500];
    while let Ok((length, from)) = socket.recv_from(&mut buffer) {
        let request = &buffer[..length];
        let pcp = request[0] == 2;
        if mode == Pmp::Silent {
            continue;
        }
        if mode == Pmp::Garbage {
            let _ = socket.send_to(b"not an answer of any kind", from);
            continue;
        }
        if matches!(mode, Pmp::NatPmp(_)) && pcp {
            // RFC 6886, 3.5: unsupported version.
            let _ = socket.send_to(&[0, 0x80 | request[1], 0, 1, 0, 0, 0, 1], from);
            continue;
        }
        let be16 = |at: usize| u16::from_be_bytes([request[at], request[at + 1]]);
        let be32 = |at: usize| u32::from_be_bytes(request[at..at + 4].try_into().unwrap());
        let (lifetime, internal, suggested) = if pcp {
            (be32(4), be16(40), be16(42))
        } else {
            (be32(8), be16(4), be16(6))
        };
        seen.lock()
            .unwrap()
            .maps
            .push((lifetime, internal, suggested));
        let external = match mode {
            _ if lifetime == 0 => 0,
            Pmp::Grant(port) | Pmp::NatPmp(port) => port,
            _ => internal,
        };
        let result = u8::from(mode == Pmp::Refuse) * 2;
        let mut reply = if pcp {
            let mut reply = vec![0; 60];
            reply[0] = 2;
            reply[1] = 0x81;
            reply[3] = result;
            reply[4..8].copy_from_slice(&lifetime.min(2).to_be_bytes());
            reply[24..36].copy_from_slice(&request[24..36]);
            reply[36] = request[36];
            reply[40..42].copy_from_slice(&internal.to_be_bytes());
            reply[42..44].copy_from_slice(&external.to_be_bytes());
            if mode == Pmp::WrongNonce {
                reply[24] ^= 1;
            }
            reply
        } else {
            let mut reply = vec![0, 0x81, 0, result, 0, 0, 0, 1];
            reply.extend(internal.to_be_bytes());
            reply.extend(external.to_be_bytes());
            reply.extend(lifetime.min(2).to_be_bytes());
            reply
        };
        if mode == Pmp::Oversized {
            reply.resize(1400, 0);
        }
        let _ = socket.send_to(&reply, from);
    }
}

fn serve_search(socket: &UdpSocket, answers: Option<&UdpSocket>, location: &str) {
    let mut buffer = [0; 1500];
    while let Ok((_, from)) = socket.recv_from(&mut buffer) {
        let reply = format!("HTTP/1.1 200 OK\r\nLOCATION: {location}\r\n\r\n");
        let _ = answers.unwrap_or(socket).send_to(reply.as_bytes(), from);
    }
}

fn read_request(stream: &mut TcpStream) -> String {
    let mut all = Vec::new();
    let mut buffer = [0; 2048];
    while let Ok(length) = stream.read(&mut buffer) {
        all.extend_from_slice(&buffer[..length]);
        let text = String::from_utf8_lossy(&all);
        if let Some((head, body)) = text.split_once("\r\n\r\n") {
            let wanted: usize = head
                .lines()
                .find_map(|line| line.strip_prefix("Content-Length: "))
                .and_then(|n| n.parse().ok())
                .unwrap_or(0);
            if body.len() >= wanted {
                break;
            }
        }
        if length == 0 {
            break;
        }
    }
    String::from_utf8_lossy(&all).into_owned()
}

fn field<'a>(xml: &'a str, name: &str) -> &'a str {
    xml.split_once(&format!("<{name}>"))
        .and_then(|(_, rest)| rest.split_once(&format!("</{name}>")))
        .map_or("", |(value, _)| value)
}

fn answer(stream: &mut TcpStream, status: &str, headers: &str, body: &str) {
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\n{headers}Content-Length: {}\r\n\r\n{body}",
        body.len()
    );
}

fn serve_web(mut stream: TcpStream, mode: Upnp, other: SocketAddr, seen: &Mutex<Seen>) {
    let request = read_request(&mut stream);
    if mode == Upnp::Hangs {
        std::thread::sleep(Duration::from_secs(20));
        return;
    }
    if mode == Upnp::Garbage {
        let _ = stream.write_all(b"\x00\xffnot a web server");
        return;
    }
    if request.starts_with("GET /root.xml ") {
        let control = match mode {
            Upnp::ControlElsewhere => format!("http://{other}/ctl"),
            _ => "ctl".to_string(),
        };
        let mut body = format!(
            "<root><device><serviceList><service>\
             <serviceType>urn:schemas-upnp-org:service:WANIPConnection:1</serviceType>\
             <controlURL>{control}</controlURL></service></serviceList></device></root>"
        );
        let mut headers = String::new();
        if mode == Upnp::Oversized {
            body.push_str(&" ".repeat(200 << 10));
        }
        if mode == Upnp::OversizedHeader {
            headers = format!("X-Pad: {}\r\n", "a".repeat(200 << 10));
        }
        answer(&mut stream, "200 OK", &headers, &body);
        return;
    }
    let Some(action) = request
        .lines()
        .find_map(|line| line.strip_prefix("SOAPAction: \""))
        .and_then(|line| line.trim_end_matches('"').split_once('#'))
        .map(|(_, action)| action.to_string())
    else {
        return;
    };
    let fail = |stream: &mut TcpStream, code: u16| {
        answer(
            stream,
            "500 Internal Server Error",
            "",
            &format!("<s:Fault><errorCode>{code}</errorCode></s:Fault>"),
        );
    };
    let mut seen = seen.lock().unwrap();
    seen.actions.push(action.clone());
    let external: u16 = field(&request, "NewExternalPort").parse().unwrap_or(0);
    let at = seen.entries.iter().position(|e| e.external == external);
    let done = format!("<u:{action}Response/>");
    match action.as_str() {
        "GetSpecificPortMappingEntry" if mode == Upnp::NoLookup => fail(&mut stream, 401),
        "GetSpecificPortMappingEntry" => match at {
            Some(at) => {
                let e = &seen.entries[at];
                let body = format!(
                    "{done}<NewInternalPort>{}</NewInternalPort>\
                     <NewInternalClient>{}</NewInternalClient>\
                     <NewPortMappingDescription>{}</NewPortMappingDescription>",
                    e.internal, e.client, e.description
                );
                answer(&mut stream, "200 OK", "", &body);
            }
            None => fail(&mut stream, 714),
        },
        "AddPortMapping" => {
            let mut entry = Entry {
                external,
                client: field(&request, "NewInternalClient").to_string(),
                internal: field(&request, "NewInternalPort").parse().unwrap(),
                description: field(&request, "NewPortMappingDescription").to_string(),
                lease: field(&request, "NewLeaseDuration").parse().unwrap(),
            };
            if mode == Upnp::ForgetsNames {
                entry.description.clear();
            }
            if mode == Upnp::PermanentOnly && entry.lease != 0 {
                return fail(&mut stream, 725);
            }
            // As careless routers do: the same port is overwritten.
            seen.entries.retain(|e| e.external != external);
            seen.entries.push(entry);
            answer(&mut stream, "200 OK", "", &done);
        }
        "DeletePortMapping" => {
            seen.entries.retain(|e| e.external != external);
            answer(&mut stream, "200 OK", "", &done);
        }
        _ => fail(&mut stream, 401),
    }
}

#[test]
fn pcp_grants_renews_and_removes() {
    let fake = Fake::new(Pmp::Grant(PORT), Upnp::Absent);
    let (mapping, state) = fake.ask();
    assert_eq!(
        state,
        State::Open {
            external_port: PORT,
            protocol: Protocol::Pcp
        }
    );
    // The fake grants two seconds, so a renewal is due after one.
    std::thread::sleep(Duration::from_millis(1600));
    close(mapping);
    let maps = fake.seen.lock().unwrap().maps.clone();
    assert!(maps.len() >= 3, "asked, renewed, removed: {maps:?}");
    assert_eq!(maps[0], (120, PORT, PORT));
    assert_eq!(maps[1], (120, PORT, PORT), "the renewal");
    assert_eq!(maps.last(), Some(&(0, PORT, 0)), "the removal");
}

#[test]
fn another_external_port_is_reported() {
    for (pmp, protocol) in [
        (Pmp::Grant(50_000), Protocol::Pcp),
        (Pmp::NatPmp(50_000), Protocol::NatPmp),
    ] {
        let fake = Fake::new(pmp, Upnp::Absent);
        let (mapping, state) = fake.ask();
        assert_eq!(
            state,
            State::Open {
                external_port: 50_000,
                protocol
            }
        );
        close(mapping);
        let maps = fake.seen.lock().unwrap().maps.clone();
        assert_eq!(maps.last(), Some(&(0, PORT, 0)), "{protocol}: {maps:?}");
    }
}

#[test]
fn no_usable_pcp_answer_ends_in_no_mapping() {
    for mode in [
        Pmp::Refuse,
        Pmp::Silent,
        Pmp::Garbage,
        Pmp::Oversized,
        Pmp::WrongNonce,
    ] {
        let fake = Fake::new(mode, Upnp::Absent);
        let started = Instant::now();
        let (mapping, state) = fake.ask();
        assert_eq!(state, State::No, "{mode:?}");
        assert!(started.elapsed() < Duration::from_secs(4), "{mode:?}");
        close(mapping);
    }
}

#[test]
fn upnp_grants_and_removes() {
    let fake = Fake::new(Pmp::Silent, Upnp::Works);
    let (mapping, state) = fake.ask();
    assert_eq!(
        state,
        State::Open {
            external_port: PORT,
            protocol: Protocol::Upnp
        }
    );
    assert_eq!(
        fake.entries(),
        [Entry {
            external: PORT,
            client: HERE.to_string(),
            internal: PORT,
            description: OURS.to_string(),
            lease: 120,
        }]
    );
    close(mapping);
    assert!(fake.entries().is_empty(), "{:?}", fake.entries());
}

#[test]
fn a_port_somebody_else_holds_is_neither_overwritten_nor_deleted() {
    let theirs = Entry {
        external: PORT,
        client: "192.0.2.9".to_string(),
        internal: PORT,
        description: "set by hand".to_string(),
        lease: 0,
    };
    let fake = Fake::with(Pmp::Silent, Upnp::Works, vec![theirs.clone()]);
    let (mapping, state) = fake.ask();
    let State::Open { external_port, .. } = state else {
        panic!("{state:?}");
    };
    assert_ne!(external_port, PORT);
    close(mapping);
    assert_eq!(fake.entries(), [theirs]);
}

/// This machine's own manual rule for the port reads as somebody else's: it has another name.
#[test]
fn a_rule_made_by_hand_for_this_machine_is_left_alone() {
    let by_hand = Entry {
        external: PORT,
        client: HERE.to_string(),
        internal: PORT,
        description: "games".to_string(),
        lease: 0,
    };
    let fake = Fake::with(Pmp::Silent, Upnp::Works, vec![by_hand.clone()]);
    let (mapping, _) = fake.ask();
    close(mapping);
    assert_eq!(fake.entries(), [by_hand]);
}

#[test]
fn a_leftover_of_ours_is_taken_over_and_removed() {
    let leftover = Entry {
        external: PORT,
        client: HERE.to_string(),
        internal: PORT,
        description: OURS.to_string(),
        lease: 0,
    };
    let fake = Fake::with(Pmp::Silent, Upnp::Works, vec![leftover]);
    let (mapping, state) = fake.ask();
    assert!(
        matches!(
            state,
            State::Open {
                external_port: PORT,
                ..
            }
        ),
        "{state:?}"
    );
    close(mapping);
    assert!(fake.entries().is_empty());
}

#[test]
fn our_entry_stays_ours_on_a_router_that_drops_its_name() {
    let fake = Fake::new(Pmp::Silent, Upnp::ForgetsNames);
    let mapping = Mapping::start_leased(PORT, Some(fake.router.clone()), Duration::from_secs(2));
    assert!(matches!(mapping.wait(WAIT), State::Open { .. }));
    std::thread::sleep(Duration::from_millis(2600));
    let adds = fake
        .actions()
        .iter()
        .filter(|a| *a == "AddPortMapping")
        .count();
    assert!(adds >= 3, "two renewals after the first add: {adds}");
    close(mapping);
    assert!(fake.entries().is_empty(), "{:?}", fake.entries());
}

#[test]
fn a_router_with_permanent_leases_only_gets_one_and_loses_it_on_drop() {
    let fake = Fake::new(Pmp::Silent, Upnp::PermanentOnly);
    let (mapping, state) = fake.ask();
    assert!(matches!(state, State::Open { .. }), "{state:?}");
    assert_eq!(fake.entries()[0].lease, 0);
    close(mapping);
    assert!(fake.entries().is_empty());
}

#[test]
fn a_router_that_will_not_say_who_holds_a_port_is_not_written_to() {
    let fake = Fake::new(Pmp::Silent, Upnp::NoLookup);
    let (mapping, state) = fake.ask();
    assert_eq!(state, State::No);
    close(mapping);
    assert_eq!(fake.actions(), ["GetSpecificPortMappingEntry"]);
}

/// Asks a fake behaving as `mode` and expects nothing: no mapping, no action, no connection
/// to another address, within a few seconds.
fn upnp_answer_is_not_used(mode: Upnp) {
    let fake = Fake::new(Pmp::Silent, mode);
    let started = Instant::now();
    let (mapping, state) = fake.ask();
    assert_eq!(state, State::No, "{mode:?}");
    assert!(started.elapsed() < Duration::from_secs(5), "{mode:?}");
    assert!(fake.actions().is_empty(), "{mode:?}");
    assert!(
        fake.elsewhere.accept().is_err(),
        "{mode:?}: followed to another host"
    );
    close(mapping);
}

#[test]
fn no_usable_upnp_answer_ends_in_no_mapping() {
    for mode in [
        Upnp::Oversized,
        Upnp::OversizedHeader,
        Upnp::Garbage,
        Upnp::Hangs,
        Upnp::Absent,
    ] {
        upnp_answer_is_not_used(mode);
    }
}

#[cfg(not(target_os = "macos"))]
#[test]
fn a_upnp_answer_naming_another_host_is_not_followed() {
    for mode in [
        Upnp::ControlElsewhere,
        Upnp::LocationElsewhere,
        Upnp::AnswerFromElsewhere,
    ] {
        upnp_answer_is_not_used(mode);
    }
}

/// What a quit does for a mapping some thread still holds: gone by the time it returns.
#[test]
fn shutdown_removes_a_mapping_nobody_dropped() {
    let fake = Fake::new(Pmp::Silent, Upnp::Works);
    let (mapping, state) = fake.ask();
    assert!(matches!(state, State::Open { .. }), "{state:?}");
    shutdown(WAIT);
    assert!(fake.entries().is_empty(), "{:?}", fake.entries());
    drop(mapping);
}

#[test]
fn a_caller_that_stops_waiting_still_has_the_port_removed() {
    let fake = Fake::new(Pmp::Silent, Upnp::Works);
    let mapping = Mapping::start(PORT, Some(fake.router.clone()));
    assert_eq!(mapping.wait(Duration::from_millis(50)), State::Asking);
    close(mapping);
    assert_eq!(fake.actions().last().unwrap(), "DeletePortMapping");
    assert!(fake.entries().is_empty());
}
