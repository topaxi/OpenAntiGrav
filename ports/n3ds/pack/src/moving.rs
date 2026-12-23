//! What moves in a packed circuit: the animated nodes and texture transforms the file
//! authors, as plain data, and which of them each draw hangs on. A file of its own beside
//! the pack; the console rebuilds the engine's types from it and samples those.
//!
//! Little-endian: `OAGM`, then the draws, the nodes and the tracks, each a count and its
//! entries.

use alloc::vec::Vec;

const MAGIC: [u8; 4] = *b"OAGM";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Channel {
    pub times: Vec<u16>,
    pub values: Vec<[f32; 3]>,
    pub w: Vec<f32>,
    pub wide: bool,
}

/// One `Anim Transform` node, a parent always before its children.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub parent: Option<u16>,
    pub above: [f32; 16],
    pub translation: Channel,
    pub quantum: [f32; 3],
    pub base: [f32; 3],
    pub rotation: Channel,
    pub scale: Channel,
    pub seconds_per_key: f32,
    pub flags: u32,
    pub rate_denominator: f32,
    pub loop_seconds: f32,
    pub step: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Keys {
    pub times: Vec<u16>,
    pub values: Vec<(i16, i16)>,
}

/// One texture transform.
#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    pub offset: Keys,
    pub scale: Keys,
    pub seconds_per_key: f32,
    pub loop_seconds: f32,
    pub step: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Moving {
    /// For each draw of the pack: its node and its track, each the index plus one, 0 none.
    pub draws: Vec<(u16, u16)>,
    pub nodes: Vec<Node>,
    pub tracks: Vec<Track>,
}

fn put_floats(out: &mut Vec<u8>, values: &[f32]) {
    for value in values {
        out.extend_from_slice(&value.to_le_bytes());
    }
}

fn put_count(out: &mut Vec<u8>, count: usize) {
    out.extend_from_slice(&(count as u32).to_le_bytes());
}

fn put_channel(out: &mut Vec<u8>, channel: &Channel) {
    put_count(out, channel.times.len());
    for time in &channel.times {
        out.extend_from_slice(&time.to_le_bytes());
    }
    put_count(out, channel.values.len());
    for value in &channel.values {
        put_floats(out, value);
    }
    put_count(out, channel.w.len());
    put_floats(out, &channel.w);
    out.push(u8::from(channel.wide));
}

fn put_keys(out: &mut Vec<u8>, keys: &Keys) {
    put_count(out, keys.times.len());
    for time in &keys.times {
        out.extend_from_slice(&time.to_le_bytes());
    }
    put_count(out, keys.values.len());
    for (u, v) in &keys.values {
        out.extend_from_slice(&u.to_le_bytes());
        out.extend_from_slice(&v.to_le_bytes());
    }
}

#[must_use]
pub fn write(moving: &Moving) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    put_count(&mut out, moving.draws.len());
    for (node, track) in &moving.draws {
        out.extend_from_slice(&node.to_le_bytes());
        out.extend_from_slice(&track.to_le_bytes());
    }
    put_count(&mut out, moving.nodes.len());
    for node in &moving.nodes {
        out.extend_from_slice(&node.parent.map_or(u16::MAX, |p| p).to_le_bytes());
        put_floats(&mut out, &node.above);
        put_channel(&mut out, &node.translation);
        put_floats(&mut out, &node.quantum);
        put_floats(&mut out, &node.base);
        put_channel(&mut out, &node.rotation);
        put_channel(&mut out, &node.scale);
        put_floats(&mut out, &[node.seconds_per_key]);
        out.extend_from_slice(&node.flags.to_le_bytes());
        put_floats(&mut out, &[node.rate_denominator, node.loop_seconds]);
        out.push(u8::from(node.step));
    }
    put_count(&mut out, moving.tracks.len());
    for track in &moving.tracks {
        put_keys(&mut out, &track.offset);
        put_keys(&mut out, &track.scale);
        put_floats(&mut out, &[track.seconds_per_key, track.loop_seconds]);
        out.push(u8::from(track.step));
    }
    out
}

/// The bytes left to read; every read is `None` past the end.
struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (head, rest) = self.0.split_first_chunk::<N>()?;
        self.0 = rest;
        Some(*head)
    }

    fn u8(&mut self) -> Option<u8> {
        self.take::<1>().map(|b| b[0])
    }

    fn u16(&mut self) -> Option<u16> {
        self.take().map(u16::from_le_bytes)
    }

    fn u32(&mut self) -> Option<u32> {
        self.take().map(u32::from_le_bytes)
    }

    fn f32(&mut self) -> Option<f32> {
        self.take().map(f32::from_le_bytes)
    }

    fn floats<const N: usize>(&mut self) -> Option<[f32; N]> {
        let mut out = [0.0; N];
        for value in &mut out {
            *value = self.f32()?;
        }
        Some(out)
    }

    /// A counted list of entries of at least one byte each.
    fn list<T>(&mut self, read: impl Fn(&mut Self) -> Option<T>) -> Option<Vec<T>> {
        let count = self.u32()? as usize;
        if count > self.0.len() {
            return None;
        }
        (0..count).map(|_| read(self)).collect()
    }

    fn channel(&mut self) -> Option<Channel> {
        Some(Channel {
            times: self.list(Self::u16)?,
            values: self.list(Self::floats::<3>)?,
            w: self.list(Self::f32)?,
            wide: self.u8()? != 0,
        })
    }

    fn keys(&mut self) -> Option<Keys> {
        Some(Keys {
            times: self.list(Self::u16)?,
            values: self.list(|r| Some((r.u16()? as i16, r.u16()? as i16)))?,
        })
    }
}

/// `None` when the bytes are not a whole file of this.
#[must_use]
pub fn read(bytes: &[u8]) -> Option<Moving> {
    let mut reader = Reader(bytes.strip_prefix(&MAGIC)?);
    let r = &mut reader;
    let draws = r.list(|r| Some((r.u16()?, r.u16()?)))?;
    let nodes = r.list(|r| {
        Some(Node {
            parent: Some(r.u16()?).filter(|&p| p != u16::MAX),
            above: r.floats()?,
            translation: r.channel()?,
            quantum: r.floats()?,
            base: r.floats()?,
            rotation: r.channel()?,
            scale: r.channel()?,
            seconds_per_key: r.f32()?,
            flags: r.u32()?,
            rate_denominator: r.f32()?,
            loop_seconds: r.f32()?,
            step: r.u8()? != 0,
        })
    })?;
    let tracks = r.list(|r| {
        Some(Track {
            offset: r.keys()?,
            scale: r.keys()?,
            seconds_per_key: r.f32()?,
            loop_seconds: r.f32()?,
            step: r.u8()? != 0,
        })
    })?;
    Some(Moving {
        draws,
        nodes,
        tracks,
    })
}
