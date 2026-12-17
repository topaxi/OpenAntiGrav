//! UPnP IGD: find the gateway's `WANIPConnection` (or `WANPPPConnection`) service and add one
//! port mapping to it. The entry is looked up before it is added or removed, so one that
//! somebody else holds (a rule made by hand, another machine's game) is never touched. The
//! gateway's external address is never asked for: some routers answer an empty one.

use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use super::{Router, http, random};

/// What names our entries in the router's table. A later run knows its own leftover by it.
pub(crate) const DESCRIPTION: &str = "OpenAntiGrav race host";

/// How long a search is listened to. **Chosen.**
const SEARCH: Duration = Duration::from_millis(1000);

/// Other external ports tried when the one asked for is taken. **Chosen.**
const OTHER_PORTS: usize = 3;

const SEARCH_TARGETS: [&str; 3] = [
    "urn:schemas-upnp-org:device:InternetGatewayDevice:1",
    "urn:schemas-upnp-org:device:InternetGatewayDevice:2",
    "urn:schemas-upnp-org:service:WANIPConnection:1",
];

/// The UPnP error codes acted on.
const NO_SUCH_ENTRY: u16 = 714;
const CONFLICT: u16 = 718;
const ONLY_PERMANENT: u16 = 725;

struct Service {
    server: SocketAddr,
    path: String,
    kind: String,
}

/// Why an action failed: the router's error code, or nothing usable at all.
type Failed = Option<u16>;

impl Service {
    fn call(&self, action: &str, arguments: &str) -> Result<String, Failed> {
        let kind = &self.kind;
        let body = format!(
            "<?xml version=\"1.0\"?>\r\n\
             <s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" \
             s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\"><s:Body>\
             <u:{action} xmlns:u=\"{kind}\">{arguments}</u:{action}></s:Body></s:Envelope>"
        );
        let headers = format!(
            "Content-Type: text/xml; charset=\"utf-8\"\r\nSOAPAction: \"{kind}#{action}\"\r\n"
        );
        let (status, answer) =
            http::request(self.server, "POST", &self.path, &headers, &body).ok_or(None)?;
        if status == 200 && answer.contains(&format!("{action}Response")) {
            Ok(answer)
        } else {
            Err(tag(&answer, "errorCode").and_then(|code| code.parse().ok()))
        }
    }
}

pub(crate) struct Lease {
    service: Service,
    local: Ipv4Addr,
    port: u16,
    external_port: u16,
    asked: Duration,
    /// The router takes no lease with an end, so this entry stays until it is removed.
    permanent: bool,
    /// This run added the entry. A router may shorten or drop its name, so from here on the
    /// client and port alone say it is ours.
    added: bool,
}

/// Why an external port was not taken.
enum Claim {
    Held,
    GiveUp,
}

fn key(external_port: u16) -> String {
    format!(
        "<NewRemoteHost></NewRemoteHost><NewExternalPort>{external_port}</NewExternalPort>\
         <NewProtocol>UDP</NewProtocol>"
    )
}

impl Lease {
    pub(crate) fn external_port(&self) -> u16 {
        self.external_port
    }

    pub(crate) fn lifetime(&self) -> Duration {
        self.asked
    }

    /// Whether the entry at our external port is free, or ours.
    fn look(&self) -> Result<bool, Claim> {
        match self
            .service
            .call("GetSpecificPortMappingEntry", &key(self.external_port))
        {
            Ok(entry) => {
                let ours = tag(&entry, "NewInternalClient") == Some(&self.local.to_string())
                    && tag(&entry, "NewInternalPort") == Some(&self.port.to_string())
                    && (self.added
                        || tag(&entry, "NewPortMappingDescription") == Some(DESCRIPTION));
                if ours { Ok(true) } else { Err(Claim::Held) }
            }
            Err(Some(NO_SUCH_ENTRY)) => Ok(false),
            // A router that will not say who holds a port is not written to.
            Err(code) => {
                log::debug!("router: UPnP would not say who holds a port: {code:?}");
                Err(Claim::GiveUp)
            }
        }
    }

    fn add(&self, seconds: u64) -> Result<(), Failed> {
        let arguments = format!(
            "{}<NewInternalPort>{}</NewInternalPort><NewInternalClient>{}</NewInternalClient>\
             <NewEnabled>1</NewEnabled>\
             <NewPortMappingDescription>{DESCRIPTION}</NewPortMappingDescription>\
             <NewLeaseDuration>{seconds}</NewLeaseDuration>",
            key(self.external_port),
            self.port,
            self.local,
        );
        self.service.call("AddPortMapping", &arguments).map(drop)
    }

    /// Takes the entry at our external port, if it is free or ours.
    fn claim(&mut self) -> Result<(), Claim> {
        self.look()?;
        let seconds = if self.permanent {
            0
        } else {
            self.asked.as_secs()
        };
        let mut added = self.add(seconds);
        if added == Err(Some(ONLY_PERMANENT)) {
            log::debug!("router: only permanent leases; the port is closed when hosting stops");
            self.permanent = true;
            added = self.add(0);
        }
        match added {
            Ok(()) => {
                self.added = true;
                Ok(())
            }
            Err(Some(CONFLICT)) => Err(Claim::Held),
            Err(code) => {
                log::debug!("router: UPnP refused the mapping: {code:?}");
                Err(Claim::GiveUp)
            }
        }
    }

    pub(crate) fn renew(&mut self) -> bool {
        self.claim().is_ok()
    }

    pub(crate) fn remove(&self) {
        if matches!(self.look(), Ok(true))
            && let Err(code) = self
                .service
                .call("DeletePortMapping", &key(self.external_port))
        {
            log::debug!("router: UPnP did not remove the mapping: {code:?}");
        }
    }
}

/// Asks the gateway's UPnP service for `port`, or another external port when somebody holds it.
pub(crate) fn map(router: &Router, local: Ipv4Addr, port: u16, asked: Duration) -> Option<Lease> {
    let mut lease = Lease {
        service: find(router)?,
        local,
        port,
        external_port: port,
        asked,
        permanent: false,
        added: false,
    };
    for _ in 0..=OTHER_PORTS {
        match lease.claim() {
            Ok(()) => return Some(lease),
            Err(Claim::GiveUp) => return None,
            Err(Claim::Held) => {
                log::debug!("router: external port {} is taken", lease.external_port);
                lease.external_port = 49152 + (random() % 16384) as u16;
            }
        }
    }
    None
}

/// Searches for the gateway and reads its description for the service that maps ports.
fn find(router: &Router) -> Option<Service> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    for target in &router.search {
        for kind in SEARCH_TARGETS {
            let search = format!(
                "M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\n\
                 MAN: \"ssdp:discover\"\r\nMX: 1\r\nST: {kind}\r\n\r\n"
            );
            if let Err(why) = socket.send_to(search.as_bytes(), target) {
                log::debug!("router: UPnP search not sent: {why}");
            }
        }
    }
    let until = Instant::now() + SEARCH;
    let mut asked = Vec::new();
    let mut buffer = [0; 2048];
    loop {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return None;
        }
        socket.set_read_timeout(Some(left)).ok()?;
        let Ok((length, from)) = socket.recv_from(&mut buffer) else {
            continue;
        };
        if from.ip() != IpAddr::V4(router.gateway) {
            continue;
        }
        let answer = String::from_utf8_lossy(&buffer[..length]);
        let Some(location) = answer.lines().find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case("location").then(|| value.trim())
        }) else {
            continue;
        };
        // A few descriptions at most: a gateway answers once for each thing searched for.
        if asked.len() == 4 || asked.iter().any(|seen| seen == location) {
            continue;
        }
        asked.push(location.to_string());
        if let Some(service) = describe(router.gateway, location) {
            return Some(service);
        }
    }
}

/// The port-mapping service the description at `location` names, if both it and its control URL
/// are on `gateway`.
fn describe(gateway: Ipv4Addr, location: &str) -> Option<Service> {
    let (server, path) = on_gateway(gateway, location)?;
    let (status, description) = http::request(server, "GET", &path, "", "")?;
    if status != 200 {
        return None;
    }
    description.split("<service>").skip(1).find_map(|chunk| {
        let service = chunk.split("</service>").next()?;
        let kind = tag(service, "serviceType")?;
        if !(kind.starts_with("urn:schemas-upnp-org:service:WANIPConnection:")
            || kind.starts_with("urn:schemas-upnp-org:service:WANPPPConnection:"))
            || !kind
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b":-".contains(&b))
        {
            return None;
        }
        let control = tag(service, "controlURL")?.replace("&amp;", "&");
        let (server, path) = if control.contains("://") {
            on_gateway(gateway, &control)?
        } else {
            let base = if control.starts_with('/') {
                ""
            } else {
                path.rsplit_once('/').map_or("", |(directory, _)| directory)
            };
            let slash = if control.starts_with('/') { "" } else { "/" };
            (server, clean_path(format!("{base}{slash}{control}"))?)
        };
        Some(Service {
            server,
            path,
            kind: kind.to_string(),
        })
    })
}

/// `url` as a server and a path, only if it is plain HTTP on the gateway's own address: a
/// device on the network must not send this game to another host.
fn on_gateway(gateway: Ipv4Addr, url: &str) -> Option<(SocketAddr, String)> {
    let rest = url.strip_prefix("http://")?;
    let (authority, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let (host, port) = match authority.split_once(':') {
        Some((host, port)) => (host, port.parse().ok()?),
        None => (authority, 80),
    };
    if host.parse::<Ipv4Addr>().ok()? != gateway {
        log::debug!("router: a UPnP address is not the gateway's; not followed");
        return None;
    }
    let path = if path.is_empty() { "/" } else { path };
    Some((
        SocketAddr::new(gateway.into(), port),
        clean_path(path.to_string())?,
    ))
}

/// A path that can go into a request line as it is.
fn clean_path(path: String) -> Option<String> {
    path.bytes().all(|b| b.is_ascii_graphic()).then_some(path)
}

/// The text of the first `<name>` element of `xml`.
fn tag<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let after = xml.split_once(&format!("<{name}>"))?.1;
    Some(after.split_once(&format!("</{name}>"))?.0.trim())
}
