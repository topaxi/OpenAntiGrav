//! The bytes of the mod exchange. A first byte of [`TAG`] sets them apart from
//! [`crate::wire::Control`], which every host that sends no mods decodes and so refuses them.

use oag_bytes::{Le, Reader};
use oag_mod::share::NotShareable;
use oag_replay::ContentHash;

use crate::race_mods::MAX_MODS;
use crate::wire::{Malformed, ReaderExt, put_string};

/// The first byte of every message here.
pub const TAG: u8 = 0x40;

/// The most authors one offer carries. **Chosen.**
const MAX_AUTHORS: usize = 8;

/// One mod a host was asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offered {
    /// Its whole-mod hash, as asked.
    pub whole: ContentHash,
    /// Its name.
    pub name: String,
    /// Its version.
    pub version: String,
    /// Who made it.
    pub authors: Vec<String>,
    /// The package, or why the host will not send it.
    pub package: Result<Package, NotShareable>,
}

/// What a host would send for one mod.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Package {
    /// The package's bytes.
    pub size: u64,
    /// SHA-256 over them.
    pub sha: [u8; 32],
    /// Whether the mod holds code.
    pub code: bool,
}

/// One message of the exchange.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// Joiner to host: the whole-mod hashes it lacks.
    Ask(Vec<ContentHash>),
    /// Host to joiner: one entry for each asked.
    Offer(Vec<Offered>),
    /// Joiner to host: send this package.
    Take(ContentHash),
    /// Host to joiner: the package's bytes from `offset`.
    Chunk {
        /// Which package.
        whole: ContentHash,
        /// Where `data` starts in it.
        offset: u64,
        /// At most [`super::CHUNK`] bytes.
        data: Vec<u8>,
    },
}

fn hash(r: &mut Reader<'_, Le>) -> Result<[u8; 32], Malformed> {
    let mut out = [0; 32];
    out.copy_from_slice(r.take(32)?);
    Ok(out)
}

fn why_byte(why: NotShareable) -> u8 {
    match why {
        NotShareable::Licence => 1,
        NotShareable::TexturePack => 2,
        NotShareable::BuiltIn => 3,
        NotShareable::TooLarge => 4,
        NotShareable::Unreadable => 5,
    }
}

impl Message {
    /// The message's bytes.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = vec![TAG];
        match self {
            Self::Ask(hashes) => {
                out.push(1);
                let count = hashes.len().min(MAX_MODS);
                out.push(u8::try_from(count).unwrap_or(u8::MAX));
                for hash in &hashes[..count] {
                    out.extend_from_slice(hash);
                }
            }
            Self::Offer(offers) => {
                out.push(2);
                let count = offers.len().min(MAX_MODS);
                out.push(u8::try_from(count).unwrap_or(u8::MAX));
                for offer in &offers[..count] {
                    out.extend_from_slice(&offer.whole);
                    put_string(&mut out, &offer.name);
                    put_string(&mut out, &offer.version);
                    let authors = &offer.authors[..offer.authors.len().min(MAX_AUTHORS)];
                    out.push(u8::try_from(authors.len()).unwrap_or(u8::MAX));
                    for author in authors {
                        put_string(&mut out, author);
                    }
                    match offer.package {
                        Ok(package) => {
                            out.push(0);
                            out.extend_from_slice(&package.size.to_le_bytes());
                            out.extend_from_slice(&package.sha);
                            out.push(u8::from(package.code));
                        }
                        Err(why) => out.push(why_byte(why)),
                    }
                }
            }
            Self::Take(hash) => {
                out.push(3);
                out.extend_from_slice(hash);
            }
            Self::Chunk {
                whole,
                offset,
                data,
            } => {
                out.push(4);
                out.extend_from_slice(whole);
                out.extend_from_slice(&offset.to_le_bytes());
                out.extend_from_slice(data);
            }
        }
        out
    }

    /// Parses a message.
    ///
    /// # Errors
    ///
    /// [`Malformed`].
    pub fn decode(bytes: &[u8]) -> Result<Self, Malformed> {
        let mut r = Reader::new(bytes);
        if r.u8()? != TAG {
            return Err(Malformed("not a mod message"));
        }
        let message = match r.u8()? {
            1 => {
                let count = usize::from(r.u8()?);
                if count > MAX_MODS {
                    return Err(Malformed("too many mods asked"));
                }
                Self::Ask((0..count).map(|_| hash(&mut r)).collect::<Result<_, _>>()?)
            }
            2 => {
                let count = usize::from(r.u8()?);
                if count > MAX_MODS {
                    return Err(Malformed("too many mods offered"));
                }
                let mut offers = Vec::new();
                for _ in 0..count {
                    let whole = hash(&mut r)?;
                    let name = r.string()?;
                    let version = r.string()?;
                    let authors = (0..r.u8()?).map(|_| r.string()).collect::<Result<_, _>>()?;
                    let package = match r.u8()? {
                        0 => {
                            let size = r.u64()?;
                            let mut sha = [0; 32];
                            sha.copy_from_slice(r.take(32)?);
                            let code = r.u8()? != 0;
                            Ok(Package { size, sha, code })
                        }
                        1 => Err(NotShareable::Licence),
                        2 => Err(NotShareable::TexturePack),
                        3 => Err(NotShareable::BuiltIn),
                        4 => Err(NotShareable::TooLarge),
                        5 => Err(NotShareable::Unreadable),
                        _ => return Err(Malformed("unknown refusal")),
                    };
                    offers.push(Offered {
                        whole,
                        name,
                        version,
                        authors,
                        package,
                    });
                }
                Self::Offer(offers)
            }
            3 => Self::Take(hash(&mut r)?),
            4 => {
                let whole = hash(&mut r)?;
                let offset = r.u64()?;
                let data = bytes[bytes.len() - r.remaining()..].to_vec();
                if data.len() > super::CHUNK {
                    return Err(Malformed("chunk too large"));
                }
                return Ok(Self::Chunk {
                    whole,
                    offset,
                    data,
                });
            }
            _ => return Err(Malformed("unknown mod message")),
        };
        r.end()?;
        Ok(message)
    }
}
