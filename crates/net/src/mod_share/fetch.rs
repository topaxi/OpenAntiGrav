//! The receiving half, a joiner's: both calls block, so they run on a thread of their own.
//! Nothing a host says is taken on trust: sizes are checked before a byte is asked for, a
//! chunk past its package's size ends the transfer, and nothing is written until the whole
//! package has passed [`Cache::store`](super::Cache).

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use oag_mod::Mod;
use oag_mod::share::Limits;
use oag_replay::ContentHash;
use web_time::{Duration, Instant};

use super::wire::{Message, Offered, TAG};
use super::{Cache, MAX_TOTAL};
use crate::link::Link;
use crate::wire::Control;

/// How long a host may send nothing before the joiner gives up. It packs its mods before it
/// answers. **Chosen.**
const IDLE: Duration = Duration::from_secs(30);

/// The most characters of a host's strings the joiner shows. **Chosen.**
const SHOWN: usize = 48;

/// What a transfer under way says of itself, shared with the screen that shows it.
#[derive(Debug, Default)]
pub struct Progress {
    /// Bytes received.
    pub received: AtomicU64,
    /// Bytes on offer.
    pub total: AtomicU64,
    /// Set to give up.
    pub cancel: AtomicBool,
}

impl Progress {
    /// How far along, `0..=100`.
    #[must_use]
    pub fn percent(&self) -> u64 {
        let total = self.total.load(Ordering::Relaxed).max(1);
        (self.received.load(Ordering::Relaxed) * 100 / total).min(100)
    }
}

/// Why a transfer ended without the mods.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum Error {
    /// The link closed, or the host said no.
    #[error("{0}")]
    Host(String),
    /// What the host sent is not what it may send.
    #[error("the host's mods are refused: {0}")]
    Refused(String),
    /// The joiner backed out.
    #[error("stopped")]
    Cancelled,
}

fn refused(why: impl Into<String>) -> Error {
    Error::Refused(why.into())
}

/// The next message of the exchange, waiting up to [`IDLE`].
fn next(link: &mut dyn Link, progress: &Progress) -> Result<Message, Error> {
    let since = Instant::now();
    loop {
        if progress.cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        if let Some(bytes) = link.recv_reliable() {
            if bytes.first() == Some(&TAG) {
                return Message::decode(&bytes).map_err(|e| refused(e.to_string()));
            }
            return Err(match Control::decode(&bytes) {
                Ok(Control::Reject { reason } | Control::End { reason, .. }) => {
                    Error::Host(plain(&reason))
                }
                _ => refused("not an answer to what was asked"),
            });
        }
        if let Some(why) = link.closed() {
            return Err(Error::Host(format!("the host went away: {why}")));
        }
        if since.elapsed() > IDLE {
            return Err(Error::Host("the host stopped sending".into()));
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// A host's string as this machine shows it: no control characters, at most [`SHOWN`].
fn plain(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .take(SHOWN * 2)
        .collect()
}

/// Asks the host for `wanted` and returns its offer, one entry for each. Nothing else has
/// crossed the link when this returns.
///
/// # Errors
///
/// [`Error`]: an offer that leaves a mod out, adds one, or is larger than a transfer takes.
pub fn ask(
    link: &mut dyn Link,
    wanted: &[ContentHash],
    progress: &Progress,
) -> Result<Vec<Offered>, Error> {
    link.send_reliable(Message::Ask(wanted.to_vec()).encode());
    let Message::Offer(offers) = next(link, progress)? else {
        return Err(refused("not an offer"));
    };
    check_offer(wanted, &offers)?;
    Ok(offers)
}

fn check_offer(wanted: &[ContentHash], offers: &[Offered]) -> Result<(), Error> {
    let mut left = wanted.to_vec();
    let mut total = 0u64;
    for offer in offers {
        let Some(at) = left.iter().position(|h| *h == offer.hash) else {
            return Err(refused("it offers a mod that was not asked for"));
        };
        left.remove(at);
        if let Ok(package) = offer.package {
            if package.size > Limits::LAN.package {
                return Err(refused("a mod is too large"));
            }
            total = total.saturating_add(package.size);
        }
    }
    if !left.is_empty() {
        return Err(refused("it leaves out a mod that was asked for"));
    }
    if total > MAX_TOTAL {
        return Err(refused("the mods are too large"));
    }
    Ok(())
}

/// Takes every package of `offers` that is one, checks each and keeps it in `cache`.
///
/// # Errors
///
/// [`Error`]. The package that failed is not written; those before it stay.
pub fn receive(
    link: &mut dyn Link,
    offers: &[Offered],
    cache: &Cache,
    progress: &Progress,
) -> Result<Vec<Mod>, Error> {
    let keep: Vec<ContentHash> = offers.iter().map(|o| o.hash).collect();
    let total = offers
        .iter()
        .filter_map(|o| o.package.ok())
        .map(|p| p.size)
        .sum();
    progress.total.store(total, Ordering::Relaxed);
    let mut mods = Vec::new();
    for offer in offers {
        let Ok(package) = offer.package else {
            continue;
        };
        if package.size > Limits::LAN.package {
            return Err(refused("a mod is too large"));
        }
        link.send_reliable(Message::Take(offer.hash).encode());
        // Grown as bytes arrive: the declared size allocates nothing.
        let mut bytes = Vec::new();
        while (bytes.len() as u64) < package.size {
            let Message::Chunk { hash, offset, data } = next(link, progress)? else {
                return Err(refused("not the package asked for"));
            };
            if hash != offer.hash || offset != bytes.len() as u64 || data.is_empty() {
                return Err(refused("the package came out of order"));
            }
            if (bytes.len() + data.len()) as u64 > package.size {
                return Err(refused("the package is longer than offered"));
            }
            progress
                .received
                .fetch_add(data.len() as u64, Ordering::Relaxed);
            bytes.extend_from_slice(&data);
        }
        mods.push(cache.store(offer, bytes, &keep).map_err(Error::Refused)?);
    }
    Ok(mods)
}
