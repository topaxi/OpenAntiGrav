//! A LAN host's race mods sent to a joiner that lacks them
//! (`docs/architecture/adr/0118-a-lan-host-sends-its-race-mods.md`).
//!
//! The exchange runs on a joiner's link **before its hello**, which is what keeps it to a
//! LAN lobby: only a [`crate::lobby::Lobby`] given a [`Shelf`] answers it. Every other
//! host, `oag-server` and a player-hosted online room included, takes a first message that
//! is not a hello as a refusal ([`crate::host::Host::poll`]).
//!
//! 1. The joiner asks for the content hashes it lacks ([`wire::Message::Ask`]).
//! 2. The host offers each as a package of a stated size and hash, or says why it will not
//!    send it ([`wire::Message::Offer`]). Nothing else has crossed yet.
//! 3. Once the player has said yes, the joiner takes them one at a time
//!    ([`wire::Message::Take`], answered in [`wire::Message::Chunk`]s).
//! 4. Each is checked and kept in the joiner's [`Cache`], then the joiner says hello.

mod cache;
mod fetch;
mod host;
pub mod wire;

pub use cache::Cache;
pub use fetch::{Error, Progress, ask, receive};
pub(crate) use host::Session;
pub use host::Shelf;
pub use wire::Offered;

/// The bytes of one [`wire::Message::Chunk`]'s data: half of what a reliable message may be
/// ([`crate::wt`]). **Chosen.**
pub const CHUNK: usize = 128 << 10;

/// The most bytes one transfer may offer a joiner, all mods together. **Chosen.**
pub const MAX_TOTAL: u64 = 128 << 20;
