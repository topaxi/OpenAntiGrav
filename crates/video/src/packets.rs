//! Any movie container the games ship, cut into one packet per coded picture
//! for a decoder outside this crate (`oag_game::movie` hands them to
//! `libavcodec`; `docs/formats/atrac3plus.md`, "libavcodec in process").
//!
//! Each container is cut the way FFmpeg's own demuxer and parser cut it, so a
//! decoder fed these packets gives the pictures the `ffmpeg` executable gives.

use std::ops::Range;

use crate::{bik, ipf, mp4, mpeg2, pmf};

/// The picture codec a container carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Codec {
    /// `.PMF` (Annex B access units) and 2048's `.mp4` (length-prefixed NAL
    /// units, set up by `avcC`).
    H264,
    /// The PS2's `.PSS`.
    Mpeg2,
    /// The PS2's `.IPF`.
    Ipu,
    /// HD's `.bik`.
    Bink,
}

/// One coded picture's bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packet {
    /// Where in [`Packets::data`].
    pub range: Range<usize>,
    /// A keyframe, where the container says (Bink); `false` where it does not.
    pub key: bool,
}

/// A movie's pictures, cut and ready to decode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packets {
    /// What decodes them.
    pub codec: Codec,
    /// Coded width.
    pub width: u32,
    /// Coded height.
    pub height: u32,
    /// The container's codec tag: a Bink file's first four bytes, else zero.
    pub codec_tag: u32,
    /// The decoder's setup: an `.mp4`'s `avcC`, a Bink file's video flags.
    pub extradata: Vec<u8>,
    /// Every packet's bytes, end to end; the container's other streams are not
    /// kept.
    pub data: Vec<u8>,
    /// One per coded picture, in decode order.
    pub packets: Vec<Packet>,
}

impl Packets {
    /// The bytes of packet `index`.
    #[must_use]
    pub fn packet(&self, index: usize) -> Option<(&[u8], bool)> {
        let packet = self.packets.get(index)?;
        Some((&self.data[packet.range.clone()], packet.key))
    }

    fn new(codec: Codec, (width, height): (u32, u32), data: Vec<u8>, packets: Vec<Packet>) -> Self {
        Self {
            codec,
            width,
            height,
            codec_tag: 0,
            extradata: Vec::new(),
            data,
            packets,
        }
    }

    /// Copies `ranges` of `blob` end to end, so the blob can be dropped.
    fn gather(
        codec: Codec,
        size: (u32, u32),
        blob: &[u8],
        ranges: impl Iterator<Item = (Range<usize>, bool)>,
    ) -> Self {
        let mut data = Vec::new();
        let mut packets = Vec::new();
        for (range, key) in ranges {
            let start = data.len();
            data.extend_from_slice(&blob[range]);
            packets.push(Packet {
                range: start..data.len(),
                key,
            });
        }
        Self::new(codec, size, data, packets)
    }
}

/// Where a decoder takes its packets from: all of them in memory ([`Packets`]), or read as
/// they are asked for ([`Mp4Stream`]).
pub trait PacketSource: std::fmt::Debug + Send {
    /// How many coded pictures.
    fn len(&self) -> usize;

    /// Whether there are none.
    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The bytes of packet `index` and its keyframe mark, or `None` past the end.
    ///
    /// # Errors
    ///
    /// A read that fails, with why.
    fn packet(&mut self, index: usize) -> Result<Option<(&[u8], bool)>, String>;
}

impl PacketSource for Packets {
    fn len(&self) -> usize {
        self.packets.len()
    }

    fn packet(&mut self, index: usize) -> Result<Option<(&[u8], bool)>, String> {
        Ok(Self::packet(self, index))
    }
}

/// How far [`Mp4Stream`] reads ahead of the sample it was asked for.
const WINDOW: u64 = 256 << 10;

/// An `.mp4`'s video samples, read through [`mp4::ReadAt`] a window at a time.
#[derive(Debug)]
pub struct Mp4Stream {
    reader: Box<dyn mp4::ReadAt>,
    samples: Vec<Range<u64>>,
    window: Vec<u8>,
    /// The file offset of the window's first byte.
    at: u64,
}

impl Mp4Stream {
    /// The stream of `index`'s samples out of `reader`.
    #[must_use]
    pub fn new(reader: Box<dyn mp4::ReadAt>, samples: Vec<Range<u64>>) -> Self {
        Self {
            reader,
            samples,
            window: Vec::new(),
            at: 0,
        }
    }
}

impl PacketSource for Mp4Stream {
    fn len(&self) -> usize {
        self.samples.len()
    }

    fn packet(&mut self, index: usize) -> Result<Option<(&[u8], bool)>, String> {
        let Some(sample) = self.samples.get(index).cloned() else {
            return Ok(None);
        };
        let held = self.at..self.at + self.window.len() as u64;
        if sample.start < held.start || sample.end > held.end {
            let len = (sample.end - sample.start)
                .max(WINDOW)
                .min(self.reader.len().saturating_sub(sample.start));
            self.window = self.reader.read_at(sample.start, len as usize)?;
            self.at = sample.start;
        }
        let from = (sample.start - self.at) as usize;
        let to = (sample.end - self.at) as usize;
        Ok(self.window.get(from..to).map(|bytes| (bytes, false)))
    }
}

/// Whole-stream ranges as packets with no keyframe mark.
fn unmarked(ranges: Vec<Range<usize>>) -> Vec<Packet> {
    ranges
        .into_iter()
        .map(|range| Packet { range, key: false })
        .collect()
}

/// One audio track's packets, copied end to end so the container can be
/// dropped.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct AudioPackets {
    /// The decoder's setup: a Bink file's first four bytes, an `.mp4`'s
    /// `AudioSpecificConfig`.
    pub setup: Vec<u8>,
    data: Vec<u8>,
    /// Where each packet ends in `data`; it starts where the last one ended.
    ends: Vec<usize>,
}

// Written out so a `{:?}` says how much there is rather than printing it.
impl std::fmt::Debug for AudioPackets {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AudioPackets")
            .field("packets", &self.ends.len())
            .field("bytes", &self.data.len())
            .finish()
    }
}

impl AudioPackets {
    /// `packets` copied, behind `setup`.
    fn gather<'a>(setup: Vec<u8>, packets: impl Iterator<Item = &'a [u8]>) -> Self {
        let mut data = Vec::new();
        let mut ends = Vec::new();
        for packet in packets {
            data.extend_from_slice(packet);
            ends.push(data.len());
        }
        data.shrink_to_fit();
        Self { setup, data, ends }
    }

    /// Each packet, in decode order.
    pub fn packets(&self) -> impl Iterator<Item = &[u8]> {
        let starts = std::iter::once(0).chain(self.ends.iter().copied());
        starts
            .zip(&self.ends)
            .map(|(start, &end)| &self.data[start..end])
    }
}

/// Audio track `track` of the Bink file `blob`
/// ([`bik::audio_packets`]).
///
/// # Errors
///
/// A blob that is not Bink, or a track it does not declare.
pub fn bink_audio(blob: &[u8], track: usize) -> Result<AudioPackets, Error> {
    let bink = |e: bik::Error| Error::Bink(e.to_string());
    let header = bik::parse(blob).map_err(bink)?;
    let packets = bik::audio_packets(blob, &header, track).map_err(bink)?;
    Ok(AudioPackets::gather(
        blob[..4].to_vec(),
        packets.into_iter(),
    ))
}

/// The sound track of the MP4 file `blob` ([`mp4::audio_samples`]), or `None`
/// where it has none.
///
/// # Errors
///
/// A sample table or `esds` that will not read.
pub fn mp4_audio(blob: &[u8]) -> Result<Option<AudioPackets>, Error> {
    let samples = mp4::audio_samples(blob).map_err(|e| Error::Mp4(e.to_string()))?;
    Ok(samples.map(|audio| {
        AudioPackets::gather(audio.config, audio.samples.into_iter().map(|r| &blob[r]))
    }))
}

/// Why a blob gave no packets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Not a container this crate reads.
    NotAMovie,
    /// A `.PMF` that declares no video stream, or one that would not demux.
    Pmf(String),
    /// An `.IPF` that would not parse.
    Ipf(String),
    /// A `.bik` that would not parse.
    Bink(String),
    /// An `.mp4` whose video sample table would not read.
    Mp4(String),
    /// A program stream whose video carries no sequence header.
    NoSequenceHeader,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotAMovie => write!(f, "not a movie container"),
            Self::Pmf(e) => write!(f, "PSMF: {e}"),
            Self::Ipf(e) => write!(f, "IPF: {e}"),
            Self::Bink(e) => write!(f, "Bink: {e}"),
            Self::Mp4(e) => write!(f, "MP4: {e}"),
            Self::NoSequenceHeader => write!(f, "the MPEG video stream has no sequence header"),
        }
    }
}

impl std::error::Error for Error {}

/// The start code every MPEG program stream pack begins with, which is all a
/// PS2 `.PSS` begins with.
const PACK_START: [u8; 4] = [0x00, 0x00, 0x01, 0xba];

/// Cuts `blob` into picture packets, by its own magic.
///
/// # Errors
///
/// A blob that is not a movie, or whose video does not demux.
pub fn demux(blob: &[u8]) -> Result<Packets, Error> {
    if blob.starts_with(pmf::MAGIC) {
        pmf_packets(blob)
    } else if blob.starts_with(&PACK_START) {
        pss_packets(blob)
    } else if blob.starts_with(&ipf::MAGIC) {
        ipf_packets(blob)
    } else if bik::is_bink(blob) {
        bink_packets(blob)
    } else if mp4::is_mp4(blob) {
        mp4_packets(blob)
    } else {
        Err(Error::NotAMovie)
    }
}

fn pmf_packets(blob: &[u8]) -> Result<Packets, Error> {
    let header = pmf::Header::parse(blob).map_err(|e| Error::Pmf(e.to_string()))?;
    let video = header
        .video
        .ok_or_else(|| Error::Pmf("no video stream".into()))?;
    let es = pmf::demux(blob)
        .map_err(|e| Error::Pmf(e.to_string()))?
        .video;
    let units = unmarked(pmf::access_units(&es));
    Ok(Packets::new(
        Codec::H264,
        (u32::from(video.width), u32::from(video.height)),
        es,
        units,
    ))
}

fn pss_packets(blob: &[u8]) -> Result<Packets, Error> {
    let es = pmf::demux_payload(blob).video;
    let sequence = mpeg2::sequence(&es).ok_or(Error::NoSequenceHeader)?;
    let pictures = unmarked(mpeg2::pictures(&es));
    Ok(Packets::new(
        Codec::Mpeg2,
        (sequence.width, sequence.height),
        es,
        pictures,
    ))
}

fn ipf_packets(blob: &[u8]) -> Result<Packets, Error> {
    let parsed = ipf::parse(blob).map_err(|e| Error::Ipf(e.to_string()))?;
    let mut data = Vec::new();
    let mut packets = Vec::with_capacity(parsed.len());
    for frame in &parsed.frames {
        let start = data.len();
        data.extend_from_slice(frame);
        packets.push(Packet {
            range: start..data.len(),
            key: true,
        });
    }
    Ok(Packets::new(
        Codec::Ipu,
        (parsed.header.width, parsed.header.height),
        data,
        packets,
    ))
}

fn bink_packets(blob: &[u8]) -> Result<Packets, Error> {
    let header = bik::parse(blob).map_err(|e| Error::Bink(e.to_string()))?;
    let cut = bik::video_packets(blob, &header).map_err(|e| Error::Bink(e.to_string()))?;
    let mut packets = Packets::gather(
        Codec::Bink,
        (header.width, header.height),
        blob,
        cut.into_iter().map(|p| (p.range, p.key)),
    );
    packets.codec_tag = u32::from_le_bytes([blob[0], blob[1], blob[2], blob[3]]);
    packets.extradata = header.video_flags.to_le_bytes().to_vec();
    Ok(packets)
}

fn mp4_packets(blob: &[u8]) -> Result<Packets, Error> {
    let header = mp4::parse(blob).map_err(|e| Error::Mp4(e.to_string()))?;
    let samples = mp4::video_samples(blob).map_err(|e| Error::Mp4(e.to_string()))?;
    let mut packets = Packets::gather(
        Codec::H264,
        (header.width, header.height),
        blob,
        samples.samples.into_iter().map(|range| (range, false)),
    );
    packets.extradata = samples.avcc;
    Ok(packets)
}
