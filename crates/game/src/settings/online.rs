//! The `[online]` section: the lobby the ONLINE page last connected to and the name it went
//! by. Remembered automatically once a connection succeeds (modern saves: no save slot).

use serde::{Deserialize, Serialize};

/// What the ONLINE page asks for, kept so the next visit is OK, OK, OK.
///
/// Omega's PSN login has no counterpart here: a lobby is a server address, a name and, for some
/// lobbies, the SHA-256 of its certificate. An empty hash asks for a certificate authority's
/// certificate for the address; a hash pins one certificate, such as the one `oag-server lobby`
/// mints at each start and prints (`docs/networking/server-certificate.md`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Online {
    /// `host` or `host:port` of the lobby; port 60000 is added when none is given. The on-screen
    /// keyboard has no colon (its grid is four rows), so another port is written here.
    #[serde(default)]
    pub address: String,
    /// The lobby certificate's SHA-256 as 64 hex digits, or empty to check the certificate
    /// against the address's name.
    #[serde(default)]
    pub hash: String,
    /// The name to go by in rooms; empty means the login name.
    #[serde(default)]
    pub name: String,
    /// The UDP port HOST GAME listens on, the one to open or forward to this machine; 0 is the
    /// game's own (`oag_net::lan::DEFAULT_PORT`).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub host_port: u16,
}

#[allow(clippy::trivially_copy_pass_by_ref, reason = "serde's signature")]
fn is_zero(port: &u16) -> bool {
    *port == 0
}
