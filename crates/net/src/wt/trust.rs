//! How a client decides it is talking to the server it asked for: the certificate's SHA-256 it
//! was told ([`Trust::Pinned`]), or a certificate authority's word for the name it dialled
//! ([`Trust::Authority`]). A refusal is named ([`CertRefusal`]) so a player reads why.
//!
//! The authorities are Mozilla's roots, built into the binary (`webpki-root-certs`), on every
//! native target: the platform's own store needs a Kotlin component on Android that this app does
//! not package, and one list everywhere is what the tests exercise
//! (`docs/architecture/adr/0122-a-lobby-may-present-a-certificate-authoritys-certificate.md`).

use std::sync::{Arc, Mutex};

use anyhow::{Context, Result};
use rustls::client::WebPkiServerVerifier;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::CryptoProvider;
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{CertificateError, DigitallySignedStruct, RootCertStore, SignatureScheme};

/// What a client accepts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trust {
    /// Only the certificate with this SHA-256, whatever name it carries.
    Pinned([u8; 32]),
    /// A certificate for the dialled name, issued by a trusted certificate authority.
    Authority {
        /// Roots trusted beside the built-in ones: a private authority, or a test's.
        extra_roots: Vec<CertificateDer<'static>>,
    },
}

impl Trust {
    /// The built-in authorities alone.
    #[must_use]
    pub fn authority() -> Self {
        Self::Authority {
            extra_roots: Vec::new(),
        }
    }

    /// What a certificate field means: empty asks for an authority's certificate, anything else
    /// is a hash to pin.
    ///
    /// # Errors
    ///
    /// The text is neither empty nor 64 hex digits.
    pub fn from_field(text: &str) -> Result<Self> {
        let text = text.trim();
        if text.is_empty() {
            return Ok(Self::authority());
        }
        super::parse_hash(text).map(Self::Pinned)
    }

    /// The field [`Self::from_field`] reads back, without the extra roots.
    #[must_use]
    pub fn to_field(&self) -> String {
        match self {
            Self::Pinned(hash) => super::hex(hash),
            Self::Authority { .. } => String::new(),
        }
    }

    /// Trust with every certificate of the PEM file at `path` as an extra root.
    ///
    /// # Errors
    ///
    /// The file cannot be read or holds no certificate.
    pub fn with_roots_from(path: &std::path::Path) -> Result<Self> {
        use rustls::pki_types::pem::PemObject;
        let extra_roots: Vec<CertificateDer<'static>> = CertificateDer::pem_file_iter(path)
            .and_then(Iterator::collect)
            .map_err(|e| anyhow::anyhow!("reading {}: {e}", path.display()))?;
        anyhow::ensure!(
            !extra_roots.is_empty(),
            "{} holds no certificate",
            path.display()
        );
        Ok(Self::Authority { extra_roots })
    }
}

/// Why a server's certificate was refused. [`Display`](std::fmt::Display) is what a player reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CertRefusal {
    /// The certificate is for other names than the one dialled.
    #[error("the certificate is not for this server's name")]
    WrongName,
    /// The certificate's validity has ended.
    #[error("the server's certificate has expired")]
    Expired,
    /// The certificate's validity has not begun: most often this machine's clock.
    #[error("the server's certificate is not valid yet: check this device's clock")]
    NotYetValid,
    /// No trusted authority signed it.
    #[error("the certificate is not from a trusted authority")]
    UnknownAuthority,
    /// It is not the certificate the hash names.
    #[error("the certificate does not match the hash")]
    HashMismatch,
    /// Anything else wrong with it.
    #[error("the server's certificate was refused")]
    Other,
}

impl CertRefusal {
    fn of(error: &rustls::Error) -> Self {
        let rustls::Error::InvalidCertificate(why) = error else {
            return Self::Other;
        };
        match why {
            CertificateError::NotValidForName | CertificateError::NotValidForNameContext { .. } => {
                Self::WrongName
            }
            CertificateError::Expired | CertificateError::ExpiredContext { .. } => Self::Expired,
            CertificateError::NotValidYet | CertificateError::NotValidYetContext { .. } => {
                Self::NotYetValid
            }
            // A trusted root with the issuer's name and another key fails on the signature.
            CertificateError::UnknownIssuer | CertificateError::BadSignature => {
                Self::UnknownAuthority
            }
            _ => Self::Other,
        }
    }
}

#[derive(Debug)]
enum Check {
    Pinned([u8; 32]),
    Authority(Arc<WebPkiServerVerifier>),
}

/// Does the check [`Trust`] asks for and keeps the reason it refused, which quinn's handshake
/// error carries only as text.
#[derive(Debug)]
struct Verifier {
    check: Check,
    provider: Arc<CryptoProvider>,
    refused: Arc<Mutex<Option<CertRefusal>>>,
}

impl Verifier {
    fn refuse(&self, why: CertRefusal) {
        *self
            .refused
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(why);
    }
}

impl ServerCertVerifier for Verifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        match &self.check {
            Check::Pinned(hash) => {
                if super::sha256(end_entity) == *hash {
                    Ok(ServerCertVerified::assertion())
                } else {
                    self.refuse(CertRefusal::HashMismatch);
                    Err(CertificateError::ApplicationVerificationFailure.into())
                }
            }
            Check::Authority(inner) => inner
                .verify_server_cert(end_entity, intermediates, server_name, ocsp_response, now)
                .inspect_err(|e| self.refuse(CertRefusal::of(e))),
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

/// A client configuration that accepts what `trust` says, and where it says why it did not.
pub(super) fn client(
    trust: &Trust,
) -> Result<(
    web_transport_quinn::quinn::ClientConfig,
    Arc<Mutex<Option<CertRefusal>>>,
)> {
    let provider = web_transport_quinn::crypto::default_provider()?;
    let refused = Arc::new(Mutex::new(None));
    let check = match trust {
        Trust::Pinned(hash) => Check::Pinned(*hash),
        Trust::Authority { extra_roots } => {
            let mut roots = RootCertStore::empty();
            roots.add_parsable_certificates(
                webpki_root_certs::TLS_SERVER_ROOT_CERTS.iter().cloned(),
            );
            for root in extra_roots {
                roots
                    .add(root.clone())
                    .context("an extra root certificate cannot be used")?;
            }
            let inner =
                WebPkiServerVerifier::builder_with_provider(Arc::new(roots), provider.clone())
                    .build()?;
            Check::Authority(inner)
        }
    };
    let verifier = Verifier {
        check,
        provider: provider.clone(),
        refused: refused.clone(),
    };
    let mut tls = rustls::ClientConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(verifier))
        .with_no_client_auth();
    tls.alpn_protocols = vec![web_transport_quinn::ALPN.as_bytes().to_vec()];
    let tls = web_transport_quinn::crypto::QuicClientConfig::try_from(tls)?;
    let config = web_transport_quinn::quinn::ClientConfig::new(Arc::new(tls));
    Ok((config, refused))
}
