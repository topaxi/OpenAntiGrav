//! What the lobby questions say when the connection fails: a refused certificate is named in the
//! player's language (`docs/networking/server-certificate.md`), anything else as it came.

use oag_net::wt::CertRefusal;

use super::Session;

impl Session {
    pub(super) fn online_why_not(&self, error: &anyhow::Error) -> String {
        let Some(refusal) = error.downcast_ref::<CertRefusal>() else {
            return format!("{error:#}");
        };
        let (id, english) = match refusal {
            CertRefusal::WrongName => (
                "OAG_ONLINE_CERT_NAME",
                "THE CERTIFICATE IS FOR ANOTHER NAME",
            ),
            CertRefusal::Expired => (
                "OAG_ONLINE_CERT_EXPIRED",
                "THE SERVER'S CERTIFICATE HAS EXPIRED",
            ),
            CertRefusal::NotYetValid => (
                "OAG_ONLINE_CERT_EARLY",
                "CERTIFICATE NOT VALID YET: CHECK YOUR CLOCK",
            ),
            CertRefusal::UnknownAuthority => (
                "OAG_ONLINE_CERT_AUTHORITY",
                "THE CERTIFICATE HAS NO TRUSTED ISSUER",
            ),
            CertRefusal::HashMismatch => (
                "OAG_ONLINE_CERT_HASH",
                "THE CERTIFICATE DOES NOT MATCH THE HASH",
            ),
            CertRefusal::Other => (
                "OAG_ONLINE_CERT_REFUSED",
                "THE SERVER'S CERTIFICATE WAS REFUSED",
            ),
        };
        self.online_say(id, english)
    }
}
