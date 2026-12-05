//! Valve's binary VDF, the format of `shortcuts.vdf`.
//!
//! A file is a sequence of `(type byte, NUL-terminated key, payload)` entries
//! ended by `0x08`; a map's payload is a nested sequence. The tree keeps order,
//! duplicate keys and every value it does not interpret, so a file this crate
//! only passes through is written back byte for byte. A type byte it does not
//! know is an error: guessing its length would corrupt the rest of the file.

use std::fmt;

const MAP: u8 = 0x00;
const STRING: u8 = 0x01;
const INT: u8 = 0x02;
const END: u8 = 0x08;

/// One value of a map.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// A nested map (type `0x00`).
    Map(Map),
    /// A UTF-8 string (type `0x01`).
    Str(String),
    /// A 32-bit integer (type `0x02`), the bits as stored.
    Int(u32),
    /// A fixed-size type this crate does not interpret: `0x03` float, `0x04`
    /// pointer, `0x06` colour (4 bytes), `0x07` u64 and `0x0A` i64 (8 bytes).
    Raw {
        /// The type byte.
        tag: u8,
        /// The payload as stored.
        bytes: Vec<u8>,
    },
}

/// An ordered list of entries; keys may repeat.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Map(pub Vec<(String, Value)>);

impl Map {
    /// The first entry whose key equals `key`, ignoring ASCII case.
    ///
    /// Steam has written `AppName` and `appname` for the same field in different
    /// versions, so a lookup must not care.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.0
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v)
    }

    /// The string at `key`, if there is one.
    #[must_use]
    pub fn str(&self, key: &str) -> Option<&str> {
        match self.get(key) {
            Some(Value::Str(s)) => Some(s),
            _ => None,
        }
    }

    /// The integer at `key`, if there is one.
    #[must_use]
    pub fn int(&self, key: &str) -> Option<u32> {
        match self.get(key) {
            Some(Value::Int(i)) => Some(*i),
            _ => None,
        }
    }

    /// Replaces the value at `key` (matched ignoring case, keeping the file's
    /// own spelling) or appends `key`.
    pub fn set(&mut self, key: &str, value: Value) {
        match self.0.iter_mut().find(|(k, _)| k.eq_ignore_ascii_case(key)) {
            Some((_, slot)) => *slot = value,
            None => self.0.push((key.to_string(), value)),
        }
    }
}

/// Why a file is not a binary VDF this crate will rewrite.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The data stops inside an entry.
    Truncated,
    /// A type byte that has no known payload size.
    UnknownType {
        /// The byte.
        tag: u8,
        /// Where it is.
        at: usize,
    },
    /// A key or string that is not UTF-8.
    NotUtf8 {
        /// Where it starts.
        at: usize,
    },
    /// Bytes remain after the root map ends.
    Trailing {
        /// Where they start.
        at: usize,
    },
    /// A string to write holds a NUL, which would end it early.
    EmbeddedNul,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated => write!(f, "the file ends inside an entry"),
            Self::UnknownType { tag, at } => {
                write!(f, "unknown value type {tag:#04x} at byte {at}")
            }
            Self::NotUtf8 { at } => write!(f, "text that is not UTF-8 at byte {at}"),
            Self::Trailing { at } => write!(f, "unexpected data after the end, at byte {at}"),
            Self::EmbeddedNul => write!(f, "a string contains a NUL byte"),
        }
    }
}

impl std::error::Error for Error {}

/// Parses a whole file into its root map.
///
/// # Errors
/// The data is truncated, holds a type this crate cannot size, or text that is
/// not UTF-8, or has bytes after the root.
pub fn parse(bytes: &[u8]) -> Result<Map, Error> {
    let mut at = 0;
    let root = parse_map(bytes, &mut at)?;
    if at != bytes.len() {
        return Err(Error::Trailing { at });
    }
    Ok(root)
}

fn parse_map(bytes: &[u8], at: &mut usize) -> Result<Map, Error> {
    let mut entries = Vec::new();
    loop {
        let tag = *bytes.get(*at).ok_or(Error::Truncated)?;
        let tag_at = *at;
        *at += 1;
        if tag == END {
            return Ok(Map(entries));
        }
        if !matches!(tag, MAP | STRING | INT | 0x03 | 0x04 | 0x06 | 0x07 | 0x0A) {
            return Err(Error::UnknownType { tag, at: tag_at });
        }
        let key = read_string(bytes, at)?;
        let value = match tag {
            MAP => Value::Map(parse_map(bytes, at)?),
            STRING => Value::Str(read_string(bytes, at)?),
            INT => Value::Int(u32::from_le_bytes(take(bytes, at)?)),
            0x03 | 0x04 | 0x06 => Value::Raw {
                tag,
                bytes: take::<4>(bytes, at)?.to_vec(),
            },
            _ => Value::Raw {
                tag,
                bytes: take::<8>(bytes, at)?.to_vec(),
            },
        };
        entries.push((key, value));
    }
}

fn take<const N: usize>(bytes: &[u8], at: &mut usize) -> Result<[u8; N], Error> {
    let slice = bytes.get(*at..*at + N).ok_or(Error::Truncated)?;
    *at += N;
    Ok(slice.try_into().expect("slice of N"))
}

fn read_string(bytes: &[u8], at: &mut usize) -> Result<String, Error> {
    let start = *at;
    let len = bytes[start..]
        .iter()
        .position(|&b| b == 0)
        .ok_or(Error::Truncated)?;
    let text = std::str::from_utf8(&bytes[start..start + len])
        .map_err(|_| Error::NotUtf8 { at: start })?;
    *at = start + len + 1;
    Ok(text.to_string())
}

/// Serialises `root` as a whole file.
///
/// # Errors
/// A key or string holds a NUL byte.
pub fn write(root: &Map) -> Result<Vec<u8>, Error> {
    let mut out = Vec::new();
    write_map(root, &mut out)?;
    Ok(out)
}

fn write_map(map: &Map, out: &mut Vec<u8>) -> Result<(), Error> {
    for (key, value) in &map.0 {
        let tag = match value {
            Value::Map(_) => MAP,
            Value::Str(_) => STRING,
            Value::Int(_) => INT,
            Value::Raw { tag, .. } => *tag,
        };
        out.push(tag);
        write_string(key, out)?;
        match value {
            Value::Map(inner) => write_map(inner, out)?,
            Value::Str(s) => write_string(s, out)?,
            Value::Int(i) => out.extend_from_slice(&i.to_le_bytes()),
            Value::Raw { bytes, .. } => out.extend_from_slice(bytes),
        }
    }
    out.push(END);
    Ok(())
}

fn write_string(s: &str, out: &mut Vec<u8>) -> Result<(), Error> {
    if s.as_bytes().contains(&0) {
        return Err(Error::EmbeddedNul);
    }
    out.extend_from_slice(s.as_bytes());
    out.push(0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut b = vec![MAP];
        b.extend(b"shortcuts\0");
        b.push(MAP);
        b.extend(b"0\0");
        b.push(INT);
        b.extend(b"appid\0");
        b.extend(0x8000_0001_u32.to_le_bytes());
        b.push(STRING);
        b.extend(b"AppName\0Game\0");
        b.push(0x07);
        b.extend(b"big\0");
        b.extend([1, 2, 3, 4, 5, 6, 7, 8]);
        b.extend([END, END, END]);
        b
    }

    #[test]
    fn a_file_round_trips_byte_for_byte() {
        let bytes = sample();
        assert_eq!(write(&parse(&bytes).unwrap()).unwrap(), bytes);
    }

    #[test]
    fn lookups_ignore_case_and_keep_the_files_spelling() {
        let mut root = parse(&sample()).unwrap();
        let Some(Value::Map(shortcuts)) = root.0.first_mut().map(|e| &mut e.1) else {
            panic!()
        };
        let Value::Map(entry) = &mut shortcuts.0[0].1 else {
            panic!()
        };
        assert_eq!(entry.str("appname"), Some("Game"));
        entry.set("APPNAME", Value::Str("Other".into()));
        assert_eq!(entry.0[1].0, "AppName");
        assert_eq!(entry.int("appid"), Some(0x8000_0001));
    }

    #[test]
    fn damage_is_refused_not_guessed() {
        let bytes = sample();
        assert_eq!(parse(&bytes[..bytes.len() - 1]), Err(Error::Truncated));
        let mut unknown = bytes.clone();
        unknown[0] = 0x05;
        assert!(matches!(
            parse(&unknown),
            Err(Error::UnknownType { tag: 5, at: 0 })
        ));
        let mut trailing = bytes.clone();
        trailing.push(0);
        assert!(matches!(parse(&trailing), Err(Error::Trailing { .. })));
        let mut bad = bytes;
        bad[1] = 0xFF;
        assert!(matches!(parse(&bad), Err(Error::NotUtf8 { .. })));
    }

    #[test]
    fn a_nul_in_a_string_is_refused() {
        let root = Map(vec![("k".into(), Value::Str("a\0b".into()))]);
        assert_eq!(write(&root), Err(Error::EmbeddedNul));
    }
}
