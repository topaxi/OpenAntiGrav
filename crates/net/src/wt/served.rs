//! The certificate a listener presents, swappable while it listens: a rustls resolver each new
//! handshake asks, so a renewed certificate reaches new connections and leaves open ones alone.
//! And the certificate as an operator's two PEM files, read again when they change
//! (`docs/networking/server-certificate.md`).

use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use anyhow::{Result, anyhow, bail};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::server::{ClientHello, ResolvesServerCert};
use rustls::sign::CertifiedKey;
use web_time::{Duration, Instant};

use super::{Identity, validity};

/// How often the certificate files are looked at again. Chosen: a renewal is a file rewrite a few
/// times a year, and a half-written pair is retried this soon.
pub const RELOAD_EVERY: Duration = Duration::from_secs(5);

/// The certificate hashes a lobby remembers having served: a person connected before a renewal
/// signs their hosting offer against the one they were shown. Chosen.
const REMEMBERED: usize = 4;

/// The certificate chain and key a listener presents now, and the hashes of those it has.
pub(super) struct Served {
    current: RwLock<Arc<CertifiedKey>>,
    /// Newest first.
    hashes: RwLock<Vec<[u8; 32]>>,
}

impl Served {
    pub(super) fn new(identity: &Identity) -> Result<Arc<Self>> {
        let served = Self {
            current: RwLock::new(certified(identity)?),
            hashes: RwLock::new(vec![identity.hash]),
        };
        Ok(Arc::new(served))
    }

    fn replace(&self, identity: &Identity) -> Result<()> {
        let next = certified(identity)?;
        let mut hashes = self
            .hashes
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        hashes.retain(|held| *held != identity.hash);
        hashes.insert(0, identity.hash);
        hashes.truncate(REMEMBERED);
        *self
            .current
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = next;
        Ok(())
    }

    pub(super) fn hash(&self) -> [u8; 32] {
        self.hashes()[0]
    }

    /// When the certificate being served ends, if it can be read.
    pub(super) fn ends(&self) -> Option<std::time::SystemTime> {
        let current = self
            .current
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        current
            .cert
            .first()
            .and_then(|leaf| validity::not_after(leaf))
    }

    pub(super) fn hashes(&self) -> Vec<[u8; 32]> {
        self.hashes
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

impl ResolvesServerCert for Served {
    fn resolve(&self, _hello: ClientHello<'_>) -> Option<Arc<CertifiedKey>> {
        Some(
            self.current
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone(),
        )
    }
}

impl std::fmt::Debug for Served {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Served")
    }
}

/// The identity as rustls signs with it, refused when the key is not the certificate's.
fn certified(identity: &Identity) -> Result<Arc<CertifiedKey>> {
    let provider = web_transport_quinn::crypto::default_provider()?;
    CertifiedKey::from_der(identity.chain.clone(), identity.key.clone_key(), &provider)
        .map(Arc::new)
        .map_err(|_| {
            anyhow!(
                "the private key does not belong to the certificate, or is of a kind this build \
                 cannot use (RSA, ECDSA P-256, P-384 or P-521, Ed25519)"
            )
        })
}

/// An operator's certificate chain and private key, PEM.
#[derive(Debug, Clone)]
pub struct CertificateFiles {
    /// The certificate for the server's name first, then its intermediates.
    pub chain: PathBuf,
    /// The private key of the first certificate.
    pub key: PathBuf,
    /// How often the files are looked at again ([`RELOAD_EVERY`]).
    pub reload_every: Duration,
}

impl CertificateFiles {
    /// The files, looked at every [`RELOAD_EVERY`].
    #[must_use]
    pub fn new(chain: PathBuf, key: PathBuf) -> Self {
        Self {
            chain,
            key,
            reload_every: RELOAD_EVERY,
        }
    }

    /// The certificate and key as they are on disk now.
    ///
    /// Nothing of the key file's content reaches an error: the message says which file and what
    /// was wrong with it, never what a parser read in it.
    ///
    /// # Errors
    ///
    /// A file cannot be read, holds no certificate or no private key, or the two do not belong
    /// together.
    pub fn load(&self) -> Result<Identity> {
        let read = |path: &Path| {
            std::fs::read(path).map_err(|e| anyhow!("reading {}: {}", path.display(), e.kind()))
        };
        let chain: Vec<CertificateDer<'static>> =
            CertificateDer::pem_slice_iter(&read(&self.chain)?)
                .collect::<Result<_, _>>()
                .map_err(|_| anyhow!("{} is not PEM certificates", self.chain.display()))?;
        if chain.is_empty() {
            bail!("{} holds no certificate", self.chain.display());
        }
        let key = PrivateKeyDer::from_pem_slice(&read(&self.key)?)
            .map_err(|_| anyhow!("{} holds no PEM private key", self.key.display()))?;
        let identity = Identity::from_parts(chain, key)?;
        certified(&identity)
            .map_err(|e| anyhow!("{} and {}: {e}", self.chain.display(), self.key.display()))?;
        Ok(identity)
    }

    /// Warns when every user of this machine can read the key.
    pub(crate) fn warn_if_world_readable(&self) {
        if readable_by_everyone(&self.key) {
            log::warn!(
                "net: {} is readable by every user of this machine: limit it to this server's",
                self.key.display()
            );
        }
    }

    /// When each file was last written and how long it is.
    fn stamp(&self) -> Stamp {
        [&self.chain, &self.key].map(|path| {
            std::fs::metadata(path)
                .and_then(|meta| Ok((meta.modified()?, meta.len())))
                .ok()
        })
    }
}

/// Whether the file's mode lets every user read it; never on a system without such modes.
fn readable_by_everyone(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path).is_ok_and(|meta| meta.permissions().mode() & 0o004 != 0)
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        false
    }
}

type Stamp = [Option<(std::time::SystemTime, u64)>; 2];

/// The files a listener's certificate came from, and what was read of them.
#[derive(Debug)]
pub(super) struct Watch {
    files: CertificateFiles,
    looked: Instant,
    /// The files as they were when last read into the listener.
    served: Stamp,
    /// The files as they were when last found unusable, so one bad pair is warned about once.
    refused: Option<Stamp>,
}

impl Watch {
    /// Loads the files and starts watching them.
    pub(super) fn start(files: CertificateFiles) -> Result<(Self, Identity)> {
        let served = files.stamp();
        let identity = files.load()?;
        files.warn_if_world_readable();
        let watch = Self {
            files,
            looked: Instant::now(),
            served,
            refused: None,
        };
        Ok((watch, identity))
    }

    /// Reads the files again when they changed since they were last served. A pair that cannot be
    /// used keeps the certificate being served and is tried again at the next look.
    pub(super) fn refresh(&mut self, served: &Served) {
        if self.looked.elapsed() < self.files.reload_every {
            return;
        }
        self.looked = Instant::now();
        let now = self.files.stamp();
        if now == self.served {
            return;
        }
        match self.files.load().and_then(|identity| {
            served.replace(&identity)?;
            Ok(identity)
        }) {
            Ok(identity) => {
                self.served = now;
                self.refused = None;
                self.files.warn_if_world_readable();
                log::info!(
                    "net: serving a new certificate, SHA-256 {}",
                    identity.hash_hex()
                );
            }
            Err(e) => {
                if self.refused != Some(now) {
                    log::warn!("net: keeping the certificate in use: {e:#}");
                    self.refused = Some(now);
                }
            }
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn a_key_every_user_can_read_is_noticed() {
        let dir = oag_testdata::scratch::dir("net-key-mode");
        let key = dir.path().join("key.pem");
        std::fs::write(&key, "").expect("writes");
        for (mode, open) in [(0o644, true), (0o604, true), (0o640, false), (0o600, false)] {
            std::fs::set_permissions(&key, std::fs::Permissions::from_mode(mode)).expect("chmod");
            assert_eq!(readable_by_everyone(&key), open, "{mode:o}");
        }
    }
}
