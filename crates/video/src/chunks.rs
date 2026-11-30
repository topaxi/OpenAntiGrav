//! H.264 as the chunk list a browser's WebCodecs `VideoDecoder` takes: one
//! chunk per access unit in decode order, with the codec string and, for an
//! `.mp4`, the `description` it configures with (`docs/tools/web.md`,
//! "Movies").
//!
//! Two framings, and a stream is one or the other. A `.PMF` is Annex B (start
//! codes, parameter sets in band, no description); an `.mp4` is length-prefixed
//! NAL units behind an `avcC` record, which is the description.

use std::ops::Range;

use crate::packets::{self, Error};
use crate::{mp4, pmf};

/// One `EncodedVideoChunk`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    /// Where in [`Stream::data`].
    pub range: Range<usize>,
    /// `type: "key"` rather than `"delta"`: a decoder starts at one.
    pub key: bool,
    /// Presentation time in microseconds.
    pub timestamp_us: u64,
}

/// A movie's H.264, ready for `VideoDecoder.configure` and `decode`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stream {
    /// `avc1.PPCCLL`, from the sequence parameter set.
    pub codec: String,
    /// The `AVCDecoderConfigurationRecord`, or `None` for Annex B.
    pub description: Option<Vec<u8>>,
    /// Every chunk's bytes.
    pub data: Vec<u8>,
    /// In decode order.
    pub chunks: Vec<Chunk>,
}

impl Stream {
    /// Chunk `index`'s bytes.
    #[must_use]
    pub fn bytes(&self, index: usize) -> Option<&[u8]> {
        self.data.get(self.chunks.get(index)?.range.clone())
    }

    /// A `.PMF`'s elementary stream `es`, cut at its access units. Its frames
    /// are 30000/1001 Hz and its key chunks the ones holding an IDR slice.
    ///
    /// `None` for a stream with no sequence parameter set.
    #[must_use]
    pub fn annex_b(es: Vec<u8>) -> Option<Self> {
        let codec = pmf::avc_codec(&es)?;
        let chunks = pmf::access_units(&es)
            .into_iter()
            .enumerate()
            .map(|(index, range)| Chunk {
                key: pmf::nal_units(&es[range.clone()])
                    .any(|nal| nal.first().is_some_and(|b| b & 0x1f == 5)),
                range,
                timestamp_us: microseconds(index as u64 * 1_001, 30_000),
            })
            .collect();
        Some(Self {
            codec,
            description: None,
            data: es,
            chunks,
        })
    }

    /// An `.mp4`'s video track: the samples [`packets::demux`] cuts, keyed and
    /// timed by the container's `stss` and `ctts` ([`mp4::video_timing`]).
    ///
    /// The codec string is read from the parameter set inside `avcC`, not from
    /// the record's own profile and level bytes, which disagree with it on
    /// 2048's movies (`docs/formats/mp4.md`, "What `avcC` says").
    ///
    /// # Errors
    ///
    /// A blob that is not an `.mp4` with an H.264 track and a parameter set.
    pub fn mp4(blob: &[u8]) -> Result<Self, Error> {
        let mp4_error = |e: mp4::Error| Error::Mp4(e.to_string());
        let packets = packets::demux(blob)?;
        let header = mp4::parse(blob).map_err(mp4_error)?;
        let timing = mp4::video_timing(blob).map_err(mp4_error)?;
        let codec = first_sps(&packets.extradata)
            .and_then(pmf::codec_of_sps)
            .ok_or_else(|| Error::Mp4("avcC holds no sequence parameter set".into()))?;
        if timing.sync.len() != packets.packets.len() {
            return Err(Error::Mp4("the sample tables disagree on the count".into()));
        }
        let chunks = packets
            .packets
            .into_iter()
            .zip(timing.sync)
            .zip(timing.composition)
            .map(|((packet, key), at)| Chunk {
                range: packet.range,
                key,
                timestamp_us: microseconds(at, header.timescale),
            })
            .collect();
        Ok(Self {
            codec,
            description: Some(packets.extradata),
            data: packets.data,
            chunks,
        })
    }
}

fn microseconds(ticks: u64, per_second: u32) -> u64 {
    let per_second = u64::from(per_second).max(1);
    (ticks * 1_000_000 + per_second / 2) / per_second
}

/// The first sequence parameter set in an `avcC` record (ISO/IEC 14496-15
/// §5.3.3.1): five header bytes, the count, then each set behind its 16-bit
/// length.
fn first_sps(avcc: &[u8]) -> Option<&[u8]> {
    if avcc.get(5)? & 0x1f == 0 {
        return None;
    }
    let len = usize::from(u16::from_be_bytes([*avcc.get(6)?, *avcc.get(7)?]));
    avcc.get(8..8 + len)
}
