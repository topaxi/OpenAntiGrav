//! AAC out of an MP4, decoded in process: Wipeout 2048's `intro.mp4` sound
//! track.
//!
//! The only MP4 of 2048's 26 that carries audio (`docs/formats/mp4.md`, "The
//! audio is inside the container too"): stereo 48 kHz AAC, 4,666 frames.
//! [`oag_video::packets::mp4_audio`] cuts the container, `symphonia` decodes
//! the codec; the conformance against FFmpeg is on `docs/formats/mp4.md`.

use anyhow::{Context, Result, bail};
use log::debug;
use oag_video::packets::AudioPackets;
use symphonia::core::codecs::audio::AudioCodecParameters;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::codecs::audio::well_known::CODEC_ID_AAC;
use symphonia::core::packet::PacketRef;
use symphonia::core::units::{Duration, Timestamp};

use crate::at3::Pcm;

/// The PCM samples per channel an AAC-LC access unit decodes to.
const SAMPLES_PER_FRAME: u64 = 1024;

/// Decodes AAC access units to interleaved 16-bit PCM. `audio.setup` is the
/// stream's `AudioSpecificConfig`.
///
/// # Errors
///
/// A config the decoder refuses, or packets that decode to nothing at all.
pub fn decode(audio: &AudioPackets) -> Result<Pcm> {
    let mut params = AudioCodecParameters::new();
    params
        .for_codec(CODEC_ID_AAC)
        .with_extra_data(audio.setup.as_slice().into());
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(&params, &AudioDecoderOptions::default())
        .context("opening the AAC decoder")?;

    let mut samples: Vec<i16> = Vec::new();
    let mut frame: Vec<i16> = Vec::new();
    let mut shape = None;
    for data in audio.packets() {
        let packet = PacketRef::new(0, Timestamp::ZERO, Duration::new(SAMPLES_PER_FRAME), data);
        // A packet that will not decode is skipped, not fatal, as `crate::file`
        // does for a song.
        let Ok(decoded) = decoder.decode_ref(&packet) else {
            continue;
        };
        shape = Some((decoded.spec().channels().count(), decoded.spec().rate()));
        frame.clear();
        decoded.copy_to_vec_interleaved(&mut frame);
        samples.extend_from_slice(&frame);
    }
    let Some((channels, sample_rate)) = shape else {
        bail!("no AAC packet decoded");
    };
    debug!(
        "decoded {} samples of AAC in process, s16le fnv1a {:016x}",
        samples.len(),
        crate::at3::fnv1a(&samples)
    );
    Ok(Pcm {
        samples,
        channels: u16::try_from(channels).context("an implausible channel count")?,
        sample_rate,
    })
}
