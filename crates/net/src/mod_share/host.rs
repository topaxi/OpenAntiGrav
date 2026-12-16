//! The sending half, a LAN host's: its race mods packed once on a thread of their own
//! ([`Shelf`]), and each joiner's exchange ([`Session`]), stepped from the lobby's poll and
//! never blocking it.

use std::sync::{Arc, OnceLock};

use oag_mod::share::{Limits, NotShareable, has_code, not_shareable, package};
use oag_raceplay::race_mods::mounting::whole_hash;
use oag_replay::{ContentHash, RaceMod};

use super::CHUNK;
use super::wire::{Message, Offered, Package};
use crate::link::Link;

/// How many bytes may be queued for one joiner before the next chunk waits. **Chosen.**
const IN_FLIGHT: usize = 512 << 10;

/// The most chunks one joiner is sent in one poll, for a link that does not say what it has
/// queued. **Chosen.**
const PER_POLL: usize = 4;

#[derive(Debug)]
struct Stock {
    offer: Offered,
    /// The package, when the offer is one.
    bytes: Vec<u8>,
}

/// The listed race mods of a host, as it would send them.
#[derive(Debug, Clone)]
pub struct Shelf {
    stock: Arc<OnceLock<Vec<Arc<Stock>>>>,
}

impl Shelf {
    /// Starts packing `listed`, each found among `installed` by whole-mod hash. An entry with
    /// none installed is not offered.
    #[must_use]
    pub fn new(listed: Vec<RaceMod>, installed: Vec<oag_mod::Mod>) -> Self {
        let stock: Arc<OnceLock<Vec<Arc<Stock>>>> = Arc::new(OnceLock::new());
        let shared = Arc::clone(&stock);
        let spawned = std::thread::Builder::new()
            .name("lan-mod-pack".into())
            .spawn(move || {
                let _ = shared.set(pack(&listed, &installed));
            });
        if let Err(e) = spawned {
            log::warn!("lan: cannot pack the mods to send: {e}");
            let _ = stock.set(Vec::new());
        }
        Self { stock }
    }

    fn ready(&self) -> Option<&[Arc<Stock>]> {
        self.stock.get().map(Vec::as_slice)
    }
}

fn pack(listed: &[RaceMod], installed: &[oag_mod::Mod]) -> Vec<Arc<Stock>> {
    let hashes: Vec<ContentHash> = installed.iter().map(whole_hash).collect();
    listed
        .iter()
        .filter_map(|entry| {
            let at = hashes.iter().position(|h| *h == entry.whole)?;
            let module = &installed[at];
            let (package, bytes) = match stock_of(module, entry.whole) {
                Ok(bytes) => {
                    let package = Package {
                        size: bytes.len() as u64,
                        sha: sha256(&bytes),
                        code: has_code(module),
                    };
                    (Ok(package), bytes)
                }
                Err(why) => {
                    log::info!(
                        "lan: {} will not be sent to a joiner: {why:?}",
                        module.manifest.id
                    );
                    (Err(why), Vec::new())
                }
            };
            Some(Arc::new(Stock {
                offer: Offered {
                    whole: entry.whole,
                    name: module.manifest.name.clone(),
                    version: module.manifest.version.to_string(),
                    authors: module.manifest.authors.clone(),
                    package,
                },
                bytes,
            }))
        })
        .collect()
}

/// The package of `module`, proven to hash as the entry the host lists.
fn stock_of(module: &oag_mod::Mod, listed: ContentHash) -> Result<Vec<u8>, NotShareable> {
    if let Some(why) = not_shareable(module) {
        return Err(why);
    }
    let bytes = package(module, Limits::LAN)?;
    // A label of its own: hashes are cached by label, and the folder's must stay.
    let label = format!("{}#package", module.label());
    let packed = oag_mod::Mod::from_zip_bytes(&label, bytes.as_slice().into())
        .map_err(|_| NotShareable::Unreadable)?;
    if whole_hash(&packed) != listed {
        return Err(NotShareable::Unreadable);
    }
    Ok(bytes)
}

pub(super) fn sha256(bytes: &[u8]) -> [u8; 32] {
    let digest = ring::digest::digest(&ring::digest::SHA256, bytes);
    let mut out = [0; 32];
    out.copy_from_slice(digest.as_ref());
    out
}

/// One joiner's exchange.
#[derive(Debug, Default)]
pub(crate) struct Session {
    asked: Option<Vec<ContentHash>>,
    offered: bool,
    sending: Option<(Arc<Stock>, usize)>,
    taken: Vec<ContentHash>,
}

impl Session {
    /// Takes one message from the joiner.
    ///
    /// # Errors
    ///
    /// Why the joiner is refused.
    pub(crate) fn take(&mut self, message: Message, listed: &Shelf) -> Result<(), String> {
        match message {
            Message::Ask(hashes) => {
                if self.asked.is_some() {
                    return Err("the mods were asked for twice".into());
                }
                let mut distinct = hashes.clone();
                distinct.sort_unstable();
                distinct.dedup();
                if distinct.len() != hashes.len() {
                    return Err("one mod was asked for twice".into());
                }
                self.asked = Some(hashes);
                Ok(())
            }
            Message::Take(hash) => {
                if !self.offered || self.sending.is_some() || self.taken.contains(&hash) {
                    return Err("that mod was not on offer".into());
                }
                let stock = listed
                    .ready()
                    .into_iter()
                    .flatten()
                    .find(|s| s.offer.whole == hash && s.offer.package.is_ok())
                    .filter(|_| self.asked.iter().flatten().any(|h| *h == hash))
                    .ok_or("that mod was not on offer")?;
                self.taken.push(hash);
                self.sending = Some((Arc::clone(stock), 0));
                Ok(())
            }
            Message::Offer(_) | Message::Chunk { .. } => {
                Err("a host's message from a joiner".into())
            }
        }
    }

    /// Sends what is due: the offer once the mods are packed, then the package being taken.
    ///
    /// # Errors
    ///
    /// Why the joiner is refused: it asked for a mod the host does not list.
    pub(crate) fn pump(&mut self, link: &mut dyn Link, listed: &Shelf) -> Result<(), String> {
        let Some(stock) = listed.ready() else {
            return Ok(());
        };
        if let Some(asked) = self.asked.as_ref().filter(|_| !self.offered) {
            let offers = asked
                .iter()
                .map(|hash| {
                    stock
                        .iter()
                        .find(|s| s.offer.whole == *hash)
                        .map(|s| s.offer.clone())
                        .ok_or_else(|| "the host does not list that mod".to_string())
                })
                .collect::<Result<Vec<_>, _>>()?;
            link.send_reliable(Message::Offer(offers).encode());
            self.offered = true;
        }
        for _ in 0..PER_POLL {
            let Some((stock, offset)) = &mut self.sending else {
                break;
            };
            if link.unsent().is_some_and(|queued| queued >= IN_FLIGHT) {
                break;
            }
            let end = (*offset + CHUNK).min(stock.bytes.len());
            link.send_reliable(
                Message::Chunk {
                    whole: stock.offer.whole,
                    offset: *offset as u64,
                    data: stock.bytes[*offset..end].to_vec(),
                }
                .encode(),
            );
            *offset = end;
            if end == stock.bytes.len() {
                self.sending = None;
            }
        }
        Ok(())
    }
}
