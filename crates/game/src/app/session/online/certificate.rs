//! What the lobby questions say when the connection fails: a refused certificate is named in the
//! player's language (`docs/networking/server-certificate.md`), anything else as it came.
//! A refusal stands alone: with "COULD NOT CONNECT" before it the note wraps onto a second line.

use oag_net::wt::CertRefusal;

use super::Session;

impl Session {
    /// `error` is `None` when the connection thread died without an answer.
    pub(super) fn online_connect_failed(&mut self, error: Option<anyhow::Error>) {
        let Some(error) = error else {
            self.online_fail("the connection thread stopped");
            return;
        };
        match error.downcast_ref::<CertRefusal>() {
            Some(refusal) => self.online_fail_saying(self.online_refusal(*refusal)),
            None => self.online_fail(&format!("{error:#}")),
        }
    }

    fn online_refusal(&self, refusal: CertRefusal) -> String {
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
