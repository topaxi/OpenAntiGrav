//! The PS2's loose `.PSS` movies: a raw MPEG-2 program stream, handed to
//! `ffmpeg` whole.
//!
//! Split out of `movie.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py`; a move, with no behaviour change, and the
//! renames are the two below. What holds it together is the thing that makes
//! this container different from the other three: **`ffmpeg` reads it by
//! itself**. A `.PMF` and an `.IPF` are demuxed here first - by
//! [`oag_video::pmf`] and [`oag_video::ipf`] - and only their elementary
//! streams reach the transcoder, so those paths stay in `movie.rs` beside the
//! machinery they share. This one and [`super::bink`] hand the video over
//! unaltered, container and all - but not the audio: `ffmpeg`'s own `mpegps`
//! demuxer never reports a track on this container, so [`oag_video::pss`]
//! demuxes `private_stream_1` here first, the same split `.PMF` draws between
//! `ffmpeg` for the picture and this crate for the sound.
//!
//! Two names are shorter here than they were in `movie.rs`, and both shadow
//! something in the parent that `use super::*` brings in: [`open`] against
//! [`super::open`], which is the dispatcher that calls this one, and
//! [`transcode`] against [`super::transcode`], which is the H.264 path. The
//! module qualifies them at every call site, which is why they can afford to
//! be short.

use oag_video::pss;

use super::*;

/// The start code every MPEG program stream pack begins with: `00 00 01 BA`.
///
/// A raw MPEG-2 program stream - the PS2's loose `.PSS` files - has no header
/// of its own the way a `.PMF` does, so this is what tells the two apart. See
/// `docs/ps2/pulse-disc-layout.md`.
pub(super) const START_CODE: [u8; 4] = [0x00, 0x00, 0x01, 0xba];

/// Makes a raw MPEG-2 program stream's frames available, transcoding if it
/// must.
///
/// This is the PS2's loose `.PSS` movies: no PSMF wrapper, no separate video
/// demux step - `ffmpeg` reads the whole program stream itself, container and
/// all. The audio is a separate walk: see [`pss_track_audio`]. Width, height
/// and frame rate come from `ffprobe` (see [`probe`]) rather than a header,
/// because there is no header to read them from.
pub(super) fn open(
    blob: &[u8],
    key: &str,
    cache_dir: &Path,
    extent: Extent,
    how: Decode,
    watch: Watch<'_>,
) -> Result<Movie> {
    let probed = probe(blob, key)?;
    // Read before the `no_video` branch below, and unconditionally: a movie's
    // audio is not a function of whether its picture is wanted, the same way
    // `open_psmf` reads a `.PMF`'s track before its own `no_video` check.
    let audio = pss_track_audio(blob, key);

    if how.no_video {
        return Ok(Movie {
            header: None,
            frame_count: probed.frame_count,
            width: probed.width,
            height: probed.height,
            frame_rate: probed.frame_rate,
            display_aspect: PS2_DISPLAY_ASPECT,
            frames: None,
            no_picture_reason: Some("--no-video was given".to_string()),
            audio,
        });
    }

    let (frames, no_picture_reason) = match pictures(
        blob,
        key,
        cache_dir,
        extent.limit(probed.frame_count),
        watch,
    ) {
        Ok(frames) => (Some(frames), None),
        Err(reason) => (None, Some(format!("{reason:#}"))),
    };
    Ok(Movie {
        header: None,
        frame_count: probed.frame_count,
        width: probed.width,
        height: probed.height,
        frame_rate: probed.frame_rate,
        display_aspect: PS2_DISPLAY_ASPECT,
        frames,
        no_picture_reason,
        audio,
    })
}

/// Demuxes and reads this movie's own audio track, if it has one this build
/// can play.
///
/// Never an error out of `open`: a demux failure, a `format` code this build
/// has not measured, or a channel layout it does not know are all silence
/// rather than a failed load - see [`oag_video::pss`]'s module docs and
/// `track::pss_audio` for what each of those means and why. The two `.PSS`
/// files measured on this disc (`INTRO512.PSS`, `INTRO640.PSS`) both carry a
/// track; a `.PSS` with none at all - no `private_stream_1` packets - is the
/// same silence, logged the same way.
fn pss_track_audio(blob: &[u8], key: &str) -> Option<MovieAudio> {
    match pss::demux(blob) {
        Ok(demuxed) => track::pss_audio(&demuxed, key),
        Err(error) => {
            warn!("{key}'s private_stream_1 did not demux ({error}), so it stays silent");
            None
        }
    }
}

/// What [`probe`] reads off a raw MPEG-2 program stream's video.
///
/// **No display aspect.** The stream declares `4:3` on both cuts and the
/// picture does not agree with it; a PS2 movie is drawn at
/// [`PS2_DISPLAY_ASPECT`] instead, which is measured rather than declared.
struct Probed {
    width: u32,
    height: u32,
    frame_rate: (u64, u64),
    frame_count: usize,
}

/// Reads a raw MPEG-2 program stream's size and rate off its first sequence
/// header and counts its pictures, without decoding one.
///
/// A `.PMF`'s PSMF header gives this for free; a PS2 `.PSS` has no header of
/// its own, so its video elementary stream is demuxed and read
/// ([`oag_video::mpeg2`]).
fn probe(blob: &[u8], key: &str) -> Result<Probed> {
    let es = oag_video::pmf::demux_payload(blob).video;
    let sequence = oag_video::mpeg2::sequence(&es)
        .with_context(|| format!("{key}'s video carries no sequence header"))?;
    Ok(Probed {
        width: sequence.width,
        height: sequence.height,
        frame_rate: sequence.frame_rate,
        frame_count: oag_video::mpeg2::pictures(&es).len(),
    })
}
