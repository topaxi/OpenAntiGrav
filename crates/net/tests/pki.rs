//! A certificate authority made for a test, and the server certificates it issues, written as the
//! PEM files an operator would have. Clients take its root as an extra root
//! (`oag_net::wt::Trust::Authority`); nothing here turns verification off.

use std::net::{IpAddr, ToSocketAddrs};
use std::path::{Path, PathBuf};

use oag_net::wt::{CertificateFiles, Trust};
use web_time::Duration;

/// The address a client dialling `localhost` tries first, which is the IPv4 one
/// (`oag_net::wt`). A listener for a test that dials by name binds it: on the other family,
/// the same port over IPv4 is free for any other test's server, and the client reaches that
/// one and is refused by its certificate.
pub(crate) fn localhost() -> IpAddr {
    ("localhost", 0u16)
        .to_socket_addrs()
        .expect("localhost resolves")
        .map(|addr| addr.ip())
        .find(IpAddr::is_ipv4)
        .expect("localhost has an IPv4 address")
}

pub(crate) fn pem(label: &str, der: &[u8]) -> String {
    const DIGITS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::new();
    for chunk in der.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..4 {
            text.push(if i <= chunk.len() {
                DIGITS[(n >> (18 - 6 * i) & 63) as usize] as char
            } else {
                '='
            });
        }
    }
    let lines: Vec<&str> = text
        .as_bytes()
        .chunks(64)
        .map(|line| std::str::from_utf8(line).expect("ascii"))
        .collect();
    format!(
        "-----BEGIN {label}-----\n{}\n-----END {label}-----\n",
        lines.join("\n")
    )
}

pub(crate) struct Authority {
    root: rcgen::Certificate,
    issuer: rcgen::Issuer<'static, rcgen::KeyPair>,
}

impl Authority {
    pub(crate) fn new() -> Self {
        let key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).expect("a key");
        let mut params = rcgen::CertificateParams::new(Vec::new()).expect("parameters");
        params.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
        params.key_usages = vec![rcgen::KeyUsagePurpose::KeyCertSign];
        params
            .distinguished_name
            .push(rcgen::DnType::CommonName, "oag test authority");
        let root = params.self_signed(&key).expect("the root");
        Self {
            root,
            issuer: rcgen::Issuer::new(params, key),
        }
    }

    /// A client that trusts this authority beside the built-in ones.
    pub(crate) fn trust(&self) -> Trust {
        Trust::Authority {
            extra_roots: vec![self.root.der().clone()],
        }
    }

    /// The root as a PEM file in `dir`.
    pub(crate) fn root_file(&self, dir: &Path) -> PathBuf {
        let path = dir.join("root.pem");
        std::fs::write(&path, pem("CERTIFICATE", self.root.der())).expect("writes the root");
        path
    }

    /// Writes a certificate for `name`, valid from `from` hours to `to` hours from now, and its
    /// key over `dir`'s pair. Each call makes a new key.
    pub(crate) fn issue_between(
        &self,
        dir: &Path,
        name: &str,
        from: i64,
        to: i64,
    ) -> CertificateFiles {
        let key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).expect("a key");
        let mut params = rcgen::CertificateParams::new(vec![name.to_string()]).expect("parameters");
        let at = |hours: i64| {
            let offset = std::time::Duration::from_secs(hours.unsigned_abs() * 3_600);
            let now = std::time::SystemTime::now();
            if hours < 0 {
                now - offset
            } else {
                now + offset
            }
        };
        params.not_before = at(from).into();
        params.not_after = at(to).into();
        let cert = params.signed_by(&key, &self.issuer).expect("issues");
        let files = CertificateFiles {
            reload_every: Duration::from_millis(20),
            ..CertificateFiles::new(dir.join("chain.pem"), dir.join("key.pem"))
        };
        std::fs::write(&files.chain, pem("CERTIFICATE", cert.der())).expect("writes the chain");
        std::fs::write(&files.key, pem("PRIVATE KEY", &key.serialize_der()))
            .expect("writes the key");
        files
    }

    pub(crate) fn issue(&self, dir: &Path, name: &str) -> CertificateFiles {
        self.issue_between(dir, name, -1, 24)
    }
}
