//! What moves in a packed circuit: the animated nodes and texture transforms the file
//! authors, as plain data, and which of them each draw hangs on. A file of its own beside
//! the pack; the console rebuilds the engine's types from it and samples those.
//!
//! Little-endian: `OAGM`, then the draws, the nodes and the tracks, each a count and its
//! entries, then the hidden sets, each draw's place in the blended queue, the card, and the circuit's lights.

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

/// The draws a board leaves out, by its clock in seconds (`oag_raceplay::gantry`'s
/// `PanelCull` with the draws named by their place in the pack).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Hidden {
    /// Left out before `from`.
    pub before: Vec<u16>,
    pub from: f32,
    pub first_frame: u32,
    /// Left out at each 60 Hz frame from `first_frame`; empty for a model without a panel.
    pub frames: Vec<Vec<u16>>,
}

/// What a blended draw is queued by (`oag_mesh`'s `Model::blended_order`): its layer, and
/// where it authors one the point whose view depth joins the key.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Queue {
    pub layer: u32,
    pub depth_point: Option<[f32; 3]>,
}

/// A card: a billboard slot's picture, the start gantry's (slot 8, `oag_raceplay::gantry`)
/// or an advert's (`oag_raceplay::adverts`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Card {
    /// A card model's: the camera it is drawn by into the card, column-major, into a clip space
    /// of depth 0 to 1.
    pub view: Option<[f32; 16]>,
    /// A circuit's: each draw that shows a card, and the slot whose card it is.
    pub draws: Vec<(u16, u16)>,
}

/// The circuit's own lights as the craft are drawn under them
/// (`oag_mesh::hull_lights::HullLights`), at the bare colour bytes: a light that is
/// not there is black. Written by the converter; the console lights its craft from the
/// disc's track instead (`oag_raceplay::craft_light`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rig {
    pub ambient: [f32; 3],
    /// Unit vectors towards the four directional lights, in world space.
    pub towards: [[f32; 3]; 4],
    pub diffuse: [[f32; 3]; 4],
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Moving {
    /// For each draw of the pack: its node and its track, each the index plus one, 0 none.
    pub draws: Vec<(u16, u16)>,
    pub nodes: Vec<Node>,
    pub tracks: Vec<Track>,
    pub hidden: Hidden,
    /// One per draw.
    pub queue: Vec<Queue>,
    pub card: Card,
    pub rig: Option<Rig>,
    /// Each draw of a weapon pad, and which pad of the race it is.
    pub pads: Vec<(u16, u16)>,
}

fn put_indices(out: &mut Vec<u8>, indices: &[u16]) {
    put_count(out, indices.len());
    for index in indices {
        out.extend_from_slice(&index.to_le_bytes());
    }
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
        out.extend_from_slice(&node.parent.unwrap_or(u16::MAX).to_le_bytes());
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
    put_indices(&mut out, &moving.hidden.before);
    put_floats(&mut out, &[moving.hidden.from]);
    out.extend_from_slice(&moving.hidden.first_frame.to_le_bytes());
    put_count(&mut out, moving.hidden.frames.len());
    for frame in &moving.hidden.frames {
        put_indices(&mut out, frame);
    }
    put_count(&mut out, moving.queue.len());
    for queue in &moving.queue {
        out.extend_from_slice(&queue.layer.to_le_bytes());
        out.push(u8::from(queue.depth_point.is_some()));
        put_floats(&mut out, &queue.depth_point.unwrap_or_default());
    }
    out.push(u8::from(moving.card.view.is_some()));
    put_floats(&mut out, &moving.card.view.unwrap_or_default());
    put_count(&mut out, moving.card.draws.len());
    for (draw, slot) in &moving.card.draws {
        out.extend_from_slice(&draw.to_le_bytes());
        out.extend_from_slice(&slot.to_le_bytes());
    }
    out.push(u8::from(moving.rig.is_some()));
    let rig = moving.rig.unwrap_or_default();
    put_floats(&mut out, &rig.ambient);
    for (towards, diffuse) in rig.towards.iter().zip(&rig.diffuse) {
        put_floats(&mut out, towards);
        put_floats(&mut out, diffuse);
    }
    put_count(&mut out, moving.pads.len());
    for (draw, pad) in &moving.pads {
        out.extend_from_slice(&draw.to_le_bytes());
        out.extend_from_slice(&pad.to_le_bytes());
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
    let hidden = Hidden {
        before: r.list(Reader::u16)?,
        from: r.f32()?,
        first_frame: r.u32()?,
        frames: r.list(|r| r.list(Reader::u16))?,
    };
    let queue = r.list(|r| {
        let layer = r.u32()?;
        let has = r.u8()? != 0;
        let point = [r.f32()?, r.f32()?, r.f32()?];
        Some(Queue {
            layer,
            depth_point: has.then_some(point),
        })
    })?;
    let has = r.u8()? != 0;
    let mut view = [0.0; 16];
    for value in &mut view {
        *value = r.f32()?;
    }
    let card = Card {
        view: has.then_some(view),
        draws: r.list(|r| Some((r.u16()?, r.u16()?)))?,
    };
    let has = r.u8()? != 0;
    let mut floats = [0.0; 3 + 4 * 6];
    for value in &mut floats {
        *value = r.f32()?;
    }
    let three = |at: usize| [floats[at], floats[at + 1], floats[at + 2]];
    let rig = has.then(|| Rig {
        ambient: three(0),
        towards: [0, 1, 2, 3].map(|i| three(3 + i * 6)),
        diffuse: [0, 1, 2, 3].map(|i| three(6 + i * 6)),
    });
    let pads = r.list(|r| Some((r.u16()?, r.u16()?)))?;
    Some(Moving {
        pads,
        rig,
        card,
        queue,
        draws,
        nodes,
        tracks,
        hidden,
    })
}
