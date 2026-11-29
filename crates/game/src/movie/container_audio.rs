//! An audio track that lives inside its own movie container - Bink's
//! `binkaudio_dct`/`_rdft` and MP4's AAC - rather than beside the picture the
//! way a `.PMF`'s ATRAC3+ frames or a `.PSS`'s PCM samples do.
//!
//! The track's own packets are cut out of the movie when it opens
//! ([`oag_video::packets::AudioPackets`]) and decoded from memory: Bink through
//! FFmpeg's `libavcodec` (`oag_music::inprocess`, ADR-0101), AAC through
//! `oag_music::aac`. Nothing is written to disk and the container is not kept.

use anyhow::{Result, bail};
use log::{debug, error};

use oag_music::at3::Pcm;
use oag_video::packets::AudioPackets;

/// One audio stream inside a movie's own video container.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct ContainerTrack {
    /// The name this movie was opened with ([`crate::movie::open`]), for logs.
    pub key: String,
    /// The chosen track's packets and its decoder's setup. The audio alone, so
    /// a movie that never plays its sound holds none of its picture twice.
    pub audio: AudioPackets,
    /// What [`super::track::MovieAudio::codec_clause`] reports for this
    /// track - the codec name and, when the container declared more than one
    /// candidate track, which one was picked and on what basis. Composed once
    /// at construction (`super::track::bink_audio`/`super::track::mp4_audio`)
    /// rather than out of raw fields here, because composing it is exactly as
    /// much container-specific knowledge as reading the header was.
    pub descriptor: String,
    /// This track's own duration in seconds, for
    /// [`super::track::MovieAudio::seconds`].
    ///
    /// **Exact for MP4**: `frame_count * frame_delta / sample_rate` off the
    /// audio `trak`'s own `stsz` and `stts` boxes - see
    /// [`oag_video::mp4::AudioTrack::frame_delta`]'s own doc for why a tick of
    /// that box's timescale is a PCM sample on this file.
    ///
    /// **An approximation for Bink**: [`oag_video::bik::Header`] carries no
    /// audio sample count at all, only a per-track sample rate and the
    /// largest single decoded frame's byte size, so this is the *video*
    /// track's own measured duration standing in until the audio is actually
    /// decoded - see `super::track::bink_audio`.
    pub seconds: f64,
    /// Which codec the track carries, which decides where it decodes.
    pub codec: ContainerCodec,
}

/// A container track's codec, as its container header names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ContainerCodec {
    /// MP4's `mp4a`: [`oag_music::aac`].
    Aac,
    /// Bink audio, DCT or RDFT: [`oag_music::inprocess`].
    Bink {
        /// The DCT codec rather than the RDFT one.
        dct: bool,
    },
}

/// Decodes one audio stream cut out of a container.
///
/// `channels` and `sample_rate` come from the caller
/// ([`super::track::MovieAudio::decode`]) rather than from `track` itself,
/// the same split [`oag_music::at3::decode_frames`] makes: they are properties of
/// the *stream*, already read off the container header when [`ContainerTrack`]
/// was built, and handing them in here rather than storing a third copy on
/// this struct keeps one place answering "what does this track sound like".
///
/// # Errors
///
/// A decode that fails, or one whose shape is not the header's.
pub(super) fn decode(track: &ContainerTrack, channels: u16, sample_rate: u32) -> Result<Pcm> {
    decode_packets(track, channels, sample_rate).inspect_err(|e| {
        error!(
            "{}'s audio will not decode, so the movie is silent: {e:#}",
            track.key
        );
    })
}

fn decode_packets(track: &ContainerTrack, channels: u16, sample_rate: u32) -> Result<Pcm> {
    let pcm = match track.codec {
        ContainerCodec::Aac => oag_music::aac::decode(&track.audio)?,
        ContainerCodec::Bink { dct } => {
            let packets: Vec<&[u8]> = track.audio.packets().collect();
            oag_music::inprocess::bink_packets(
                dct,
                channels,
                sample_rate,
                &track.audio.setup,
                &packets,
            )?
        }
    };
    if (pcm.channels, pcm.sample_rate) != (channels, sample_rate) {
        bail!(
            "decoded to {} channel(s) at {} Hz; the header says {channels} at {sample_rate}",
            pcm.channels,
            pcm.sample_rate
        );
    }
    debug!(
        "decoded {}'s audio ({} samples) from memory",
        track.key,
        pcm.samples.len()
    );
    Ok(pcm)
}
