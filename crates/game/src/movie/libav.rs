//! Every movie's picture decoded in process by `libavcodec` as it plays
//! ([ADR-0101](../../../../docs/architecture/adr/0101-libavcodec-decodes-every-disc-codec-in-process.md),
//! decision 8): no transcode, no cache file.
//!
//! [`oag_video::packets`] cuts the container into one packet per picture, as
//! FFmpeg's own demuxers do, and [`Libav`] feeds them to the decoder in order.
//! A movie decodes at hundreds of frames a second on a phone
//! (`docs/formats/atrac3plus.md`, "Video decode speed"), so one thread
//! decodes, and the [`super::Feed`]'s worker is that thread.

use std::path::PathBuf;

use anyhow::{Context, Result, anyhow, bail};
use log::debug;
use oag_avcodec::{Picture, Received, VideoCodec, VideoParams};
use oag_video::packets::{self, Codec, PacketSource};

use super::{FrameStore, Geometry, PixelFormat, VideoDecoder, VideoFrame};

/// What [`VideoDecoder::label`] says for this decoder.
pub const LABEL: &str = "libavcodec";

/// One movie's packets and the decoder they go through, a picture at a time.
#[derive(Debug)]
struct Libav {
    key: String,
    packets: Box<dyn PacketSource>,
    decoder: oag_avcodec::VideoDecoder,
    codec_name: &'static str,
    geometry: Geometry,
    /// Pictures this movie plays: at most as many as it has packets.
    len: usize,
    /// The next packet to send.
    next_packet: usize,
    /// The index the next picture out of the decoder has.
    next_picture: usize,
    /// The empty packet that drains the decoder has been sent.
    draining: bool,
    picture: Picture,
}

fn codec(codec: Codec) -> VideoCodec {
    match codec {
        Codec::H264 => VideoCodec::H264,
        Codec::Mpeg2 => VideoCodec::Mpeg2,
        Codec::Ipu => VideoCodec::Ipu,
        Codec::Bink => VideoCodec::Bink,
    }
}

/// The codec's name on the `dev` overlay.
fn name(codec: Codec) -> &'static str {
    match codec {
        Codec::H264 => "h264",
        Codec::Mpeg2 => "mpeg2",
        Codec::Ipu => "ipu",
        Codec::Bink => "bink",
    }
}

impl Libav {
    /// Decodes up to the next picture into `self.picture`.
    fn advance(&mut self) -> Result<()> {
        loop {
            match self.decoder.receive(&mut self.picture)? {
                Received::Picture => {
                    self.next_picture += 1;
                    return Ok(());
                }
                Received::Drained => bail!(
                    "{} ran out after {} picture(s) of {}",
                    self.key,
                    self.next_picture,
                    self.len
                ),
                Received::NeedsInput => {}
            }
            if let Some((packet, key)) = self
                .packets
                .packet(self.next_packet)
                .map_err(|e| anyhow!("{}: {e}", self.key))?
            {
                // `false` is a full decoder: the picture it holds comes out on
                // the next turn round, and this packet goes again.
                if self.decoder.send(packet, key)? {
                    self.next_packet += 1;
                }
            } else if !self.draining {
                self.decoder.send(&[], false)?;
                self.draining = true;
            } else {
                bail!("{}: the decoder wants input after draining", self.key);
            }
        }
    }
}

impl VideoDecoder for Libav {
    fn label(&self) -> &'static str {
        LABEL
    }

    fn geometry(&self) -> Geometry {
        self.geometry
    }

    fn codec(&self) -> Option<&'static str> {
        Some(self.codec_name)
    }

    fn len(&self) -> usize {
        self.len
    }

    fn frame(&mut self, index: usize, out: &mut VideoFrame) -> Result<()> {
        out.format = PixelFormat::I420;
        out.width = self.geometry.width;
        out.height = self.geometry.height;
        out.chroma_width = self.geometry.chroma_width;
        out.chroma_height = self.geometry.chroma_height;
        if index >= self.len {
            bail!(
                "{} plays {} picture(s), not {}",
                self.key,
                self.len,
                index + 1
            );
        }
        if index < self.next_picture {
            self.rewind();
        }
        while self.next_picture <= index {
            self.advance()?;
        }
        let (width, height) = (self.picture.width, self.picture.height);
        if (width, height) != (self.geometry.width, self.geometry.height) {
            bail!(
                "{} decoded a {width}x{height} picture where it declares {}x{}",
                self.key,
                self.geometry.width,
                self.geometry.height
            );
        }
        out.bytes.clear();
        out.bytes.extend_from_slice(&self.picture.planes);
        Ok(())
    }

    fn rewind(&mut self) {
        self.decoder.flush();
        self.next_packet = 0;
        self.next_picture = 0;
        self.draining = false;
    }
}

/// A [`FrameStore`] decoding `blob` in process, playing its first `wanted`
/// pictures.
///
/// # Errors
///
/// A container [`packets::demux`] cannot cut, or a decoder that will not open.
pub fn frame_store(blob: &[u8], key: &str, wanted: usize) -> Result<FrameStore> {
    let packets = packets::demux(blob).with_context(|| format!("cutting {key} into packets"))?;
    let setup = Setup {
        codec: packets.codec,
        width: packets.width,
        height: packets.height,
        codec_tag: packets.codec_tag,
        extradata: packets.extradata.clone(),
    };
    frame_store_from(Box::new(packets), &setup, key, wanted)
}

/// What a decoder is opened with.
#[derive(Debug)]
pub struct Setup {
    pub codec: Codec,
    pub width: u32,
    pub height: u32,
    pub codec_tag: u32,
    pub extradata: Vec<u8>,
}

/// [`frame_store`] over packets from wherever `packets` takes them.
///
/// # Errors
///
/// A decoder that will not open, or no pictures.
pub fn frame_store_from(
    packets: Box<dyn PacketSource>,
    setup: &Setup,
    key: &str,
    wanted: usize,
) -> Result<FrameStore> {
    let decoder = oag_avcodec::VideoDecoder::open(
        codec(setup.codec),
        &VideoParams {
            width: setup.width,
            height: setup.height,
            codec_tag: setup.codec_tag,
            extradata: &setup.extradata,
            threads: 1,
        },
    )
    .map_err(|e| anyhow!("{key}: {e}"))?;
    let len = wanted.min(packets.len());
    if len == 0 {
        bail!("{key} holds no pictures");
    }
    let geometry = Geometry::new(setup.width, setup.height);
    debug!(
        "movie: {key} ({:?}, {}x{}, {len} picture(s)) decodes in process",
        setup.codec, setup.width, setup.height
    );
    Ok(FrameStore {
        path: PathBuf::from(format!("{key}-{LABEL}")),
        len,
        luma_len: geometry.luma_len(),
        chroma_len: geometry.chroma_len(),
        chroma_width: geometry.chroma_width,
        chroma_height: geometry.chroma_height,
        source: Box::new(Libav {
            key: key.to_string(),
            packets,
            decoder,
            codec_name: name(setup.codec),
            geometry,
            len,
            next_packet: 0,
            next_picture: 0,
            draining: false,
            picture: Picture::default(),
        }),
    })
}
