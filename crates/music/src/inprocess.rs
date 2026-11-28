//! The disc codecs FFmpeg's `libavcodec` decodes in process: ATRAC3+ and Bink
//! audio ([ADR-0101](../../../docs/architecture/adr/0101-libavcodec-decodes-every-disc-codec-in-process.md)).
//!
//! Linux, Android and Windows (MinGW) builds link it. Web, iOS, macOS and
//! Windows built with MSVC do not, and there [`AVAILABLE`] is `false`, both
//! functions are an error, and callers go on to the `ffmpeg` executable. The
//! `cfg` below is the one `Cargo.toml` gates the dependency on.

use anyhow::Result;

use crate::at3::{Format, Pcm};

/// Whether this build decodes ATRAC3+ and Bink audio itself.
pub const AVAILABLE: bool = cfg!(any(
    target_os = "linux",
    target_os = "android",
    all(target_os = "windows", target_env = "gnu")
));

#[cfg(any(
    target_os = "linux",
    target_os = "android",
    all(target_os = "windows", target_env = "gnu")
))]
mod libav {
    use anyhow::{Context, Result, ensure};
    use oag_avcodec::{decode_atrac3p, decode_bink_audio, to_s16};

    use super::{Format, Pcm};

    fn pcm(samples: Vec<f32>, channels: u16, sample_rate: u32) -> Result<Pcm> {
        ensure!(!samples.is_empty(), "libavcodec decoded no samples");
        Ok(Pcm {
            samples: samples.into_iter().map(to_s16).collect(),
            channels,
            sample_rate,
        })
    }

    pub(super) fn atrac3p(blocks: &[u8], format: Format) -> Result<Pcm> {
        // A trailing partial block holds no whole frame.
        let size = usize::from(format.block_align);
        ensure!(size != 0, "a block size of zero");
        let whole = &blocks[..blocks.len() / size * size];
        let samples = decode_atrac3p(
            whole,
            format.channels,
            format.sample_rate,
            format.block_align,
        )
        .context("decoding ATRAC3+")?;
        pcm(samples, format.channels, format.sample_rate)
    }

    pub(super) fn bink(
        dct: bool,
        channels: u16,
        sample_rate: u32,
        extradata: &[u8],
        packets: &[&[u8]],
    ) -> Result<Pcm> {
        let samples = decode_bink_audio(
            dct,
            channels,
            sample_rate,
            extradata,
            packets.iter().copied(),
        )
        .context("decoding Bink audio")?;
        pcm(samples, channels, sample_rate)
    }
}

/// Whether the linked FFmpeg has its assembly: `false` only for an x86-64
/// build made without NASM, whose PCM differs from the executable's by 1 LSB.
#[cfg(any(
    target_os = "linux",
    target_os = "android",
    all(target_os = "windows", target_env = "gnu")
))]
pub const HAS_ASSEMBLY: bool = oag_avcodec::HAS_ASSEMBLY;

/// Decodes bare ATRAC3+ blocks (no RIFF, no `.PMF` frame headers).
///
/// # Errors
///
/// A stream the decoder refuses, or a build without it ([`AVAILABLE`]).
pub fn atrac3p(blocks: &[u8], format: Format) -> Result<Pcm> {
    #[cfg(any(
        target_os = "linux",
        target_os = "android",
        all(target_os = "windows", target_env = "gnu")
    ))]
    {
        libav::atrac3p(blocks, format)
    }
    #[cfg(not(any(
        target_os = "linux",
        target_os = "android",
        all(target_os = "windows", target_env = "gnu")
    )))]
    {
        let _ = (blocks, format);
        anyhow::bail!("this build has no libavcodec")
    }
}

/// Decodes one Bink audio track's packets
/// ([`oag_video::bik::audio_packets`]); `extradata` is the file's first four
/// bytes.
///
/// # Errors
///
/// As [`atrac3p`].
pub fn bink_packets(
    dct: bool,
    channels: u16,
    sample_rate: u32,
    extradata: &[u8],
    packets: &[&[u8]],
) -> Result<Pcm> {
    #[cfg(any(
        target_os = "linux",
        target_os = "android",
        all(target_os = "windows", target_env = "gnu")
    ))]
    {
        libav::bink(dct, channels, sample_rate, extradata, packets)
    }
    #[cfg(not(any(
        target_os = "linux",
        target_os = "android",
        all(target_os = "windows", target_env = "gnu")
    )))]
    {
        let _ = (dct, channels, sample_rate, extradata, packets);
        anyhow::bail!("this build has no libavcodec")
    }
}

/// Decodes audio track `track` of a whole Bink file.
///
/// # Errors
///
/// A blob that is not Bink, a track it does not declare, or as [`atrac3p`].
pub fn bink_file(blob: &[u8], track: usize) -> Result<Pcm> {
    let header = oag_video::bik::parse(blob)?;
    let packets = oag_video::bik::audio_packets(blob, &header, track)?;
    let audio = header.audio[track];
    bink_packets(
        audio.is_dct(),
        audio.channels(),
        audio.sample_rate,
        &blob[..4],
        &packets,
    )
}
