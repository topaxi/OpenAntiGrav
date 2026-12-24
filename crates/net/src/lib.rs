//! Network play.
//!
//! Server-authoritative, tick-based, clients predicting every craft and
//! correcting on a threshold: the decisions in `docs/networking/README.md` and
//! [ADR-0069](../../../docs/architecture/adr/0069-remote-craft-are-predicted-in-one-timeline-and-corrected-on-a-threshold.md),
//! over the transport of
//! [ADR-0070](../../../docs/architecture/adr/0070-the-network-transport-is-webtransport.md).
//!
//! - [`wire`]: the messages and their bytes.
//! - [`link`]: the transport as the protocol sees it ([`link::Link`]), an
//!   in-process pair and a latency and loss shim.
//! - `wt`: [`link::Link`] over WebTransport, native only.
//! - [`race`]: the one way the server and a client build the same race.
//! - [`race_mods`]: the race-changing mods a room lists, and their overall hash.
//! - [`server_mods`]: the mods an `oag-server` races, from its `--mods` folder.
//! - [`discovery`]: finding a LAN host (a UDP query and its answer).
//! - [`lobby`]: the connections waiting for a LAN host's START.
//! - `mod_share`: a LAN host's race mods sent to a joiner that lacks them.
//! - [`serve`]: the race phase of a server, shared by `oag-server` and a hosting game.
//! - `lan`: a game hosting a race in-process, native only.
//! - [`host`]: the authoritative race and each person's input buffer.
//! - [`stats`]: what a race reports about itself, for the overlay and the log.
//! - [`client`]: prediction, the confirmed timeline and the threshold correction.
//!
//! **No gameplay crate depends on this one** (rule 1 of `just check-deps`): the
//! simulation never knows the network exists. What reaches it is an
//! `InputSnapshot` per slot per tick, the same as from a pad.

#[cfg(feature = "client")]
pub mod client;
pub mod discovery;
pub mod ended;
#[cfg(not(target_arch = "wasm32"))]
pub mod extract;
#[cfg(not(target_arch = "wasm32"))]
pub mod fair;
pub mod host;
#[cfg(not(target_arch = "wasm32"))]
pub mod lan;
pub mod limits;
pub mod link;
pub mod lobby;
#[cfg(all(feature = "mod-share", not(target_arch = "wasm32")))]
pub mod mod_share;
pub mod online;
pub mod race;
pub mod race_mods;
#[cfg(feature = "client")]
pub mod redial;
pub mod sentences;
pub mod series;
pub mod serve;
pub mod server_mods;
pub mod stats;
pub mod venue;
#[cfg(feature = "client")]
pub mod weapon_sync;
pub mod wire;
#[cfg(not(target_arch = "wasm32"))]
pub mod wt;

/// The short commit hash this build was made from (`OAG_GIT_HASH`, or `git`'s answer, or
/// `unknown`); see `build.rs`.
pub const GIT_HASH: &str = env!("OAG_GIT_HASH");

/// The date of the commit this build was made from, `YYYY-MM-DD`, or empty when unknown
/// (`OAG_BUILD_DATE`, `SOURCE_DATE_EPOCH`, or `git`; see `build.rs`). Display only: never
/// compared by a handshake or stored in a header.
pub const BUILD_DATE: &str = env!("OAG_BUILD_DATE");

/// The submodules this build's commit pins, `path=short hash` joined by `;` (`assets/mods/official`
/// and the like), or empty when the build had no `git` or was given its hash (see `build.rs`).
/// `oag-game` warns when a checkout's submodule is at another commit.
pub const SUBMODULE_PINS: &str = env!("OAG_SUBMODULE_PINS");

/// The version suffix the build was given (`OAG_VERSION_SUFFIX`), empty for a release.
pub const VERSION_SUFFIX: &str = env!("OAG_VERSION_SUFFIX");

/// The version of a build made from a release tag (`0.5.0`, `0.5.0-rc.1`), empty for a nightly
/// and every local build (`OAG_RELEASE`; see `build.rs`). Display only, like [`BUILD_DATE`].
pub const RELEASE_VERSION: &str = env!("OAG_RELEASE_VERSION");

/// The version a build reports: the crate version, `OAG_VERSION_SUFFIX` if the
/// build was given one (the nightly workflow passes `-nightly`), and the commit.
/// A tagged release leaves the suffix empty. What a LAN host and an online lobby compare
/// ([`discovery::differs`]) and what `oag-game --version` and `oag-server --version` print.
pub const BUILD_VERSION: &str = concat!(
    env!("CARGO_PKG_VERSION"),
    env!("OAG_VERSION_SUFFIX"),
    " (",
    env!("OAG_GIT_HASH"),
    ")"
);

#[cfg(test)]
mod build_version_tests {
    use super::{BUILD_VERSION, GIT_HASH, VERSION_SUFFIX};

    #[test]
    fn the_build_version_carries_suffix_and_commit() {
        let expected = format!("{}{VERSION_SUFFIX} ({GIT_HASH})", env!("CARGO_PKG_VERSION"));
        assert_eq!(BUILD_VERSION, expected);
        assert!(BUILD_VERSION.contains(VERSION_SUFFIX));
    }
}
