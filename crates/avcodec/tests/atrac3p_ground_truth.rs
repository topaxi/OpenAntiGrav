//! The in-process `atrac3p` against today's `ffmpeg` child process, sample for
//! sample, on every ATRAC3+ stream the four PSP discs ship
//! (`docs/formats/atrac3plus.md`, "libavcodec in process").
//!
//! **`#[ignore]`d and never run in CI.** Needs a disc image and an `ffmpeg`.
#![cfg(feature = "libavcodec")]

use oag_assets::Archive;
use oag_avcodec::{decode_atrac3p, force_c_paths, to_s16};
use oag_disc::DiscImage;
use oag_music::at3;
use oag_testdata::scratch;
use oag_video::pmf;

/// The `data` chunk's body of a RIFF file.
fn riff_data(riff: &[u8]) -> &[u8] {
    let mut at = 12;
    while at + 8 <= riff.len() {
        let len = u32::from_le_bytes(riff[at + 4..at + 8].try_into().unwrap()) as usize;
        if &riff[at..at + 4] == b"data" {
            return &riff[at + 8..(at + 8 + len).min(riff.len())];
        }
        at += 8 + len + (len & 1);
    }
    panic!("no data chunk");
}

/// A `.PMF`'s ATRAC3+ blocks with both container layers off, as
/// `oag_game::movie`'s `movie_audio` takes them off: four bytes a packet, eight
/// a frame.
fn pmf_blocks(demuxed: &pmf::Demuxed) -> (Vec<u8>, u16) {
    let first = &demuxed.audio[0];
    let start = usize::from(u16::from_be_bytes(first[2..4].try_into().unwrap()));
    let mut bytes = Vec::new();
    for packet in &demuxed.audio {
        bytes.extend_from_slice(&packet[4..]);
    }
    let body = &bytes[start..];
    assert_eq!(&body[..2], &[0x0f, 0xd0], "first frame's sync word");
    let stride = (8..body.len() - 1)
        .step_by(8)
        .find(|&at| body[at..at + 2] == [0x0f, 0xd0])
        .expect("a second frame");
    let mut blocks = Vec::new();
    for frame in body.chunks_exact(stride) {
        assert_eq!(&frame[..2], &[0x0f, 0xd0], "framing holds");
        blocks.extend_from_slice(&frame[8..]);
    }
    (blocks, u16::try_from(stride - 8).unwrap())
}

/// Sample counts equal, then every sample equal; the message says how far off.
fn assert_identical(label: &str, ours: &[i16], theirs: &[i16]) {
    assert_eq!(ours.len(), theirs.len(), "{label}: sample count");
    let differing = ours.iter().zip(theirs).filter(|(a, b)| a != b).count();
    let max = ours
        .iter()
        .zip(theirs)
        .map(|(a, b)| (i32::from(*a) - i32::from(*b)).abs())
        .max()
        .unwrap_or(0);
    println!(
        "{label}: {} samples, {differing} differ, max {max}",
        ours.len()
    );
    assert_eq!(differing, 0, "{label}: not bit-identical (max {max})");
}

fn compare(label: &str, blocks: &[u8], format: at3::Format, theirs: &at3::Pcm) {
    // For measuring how much of a difference is SIMD: `ffmpeg -cpuflags 0`'s paths.
    if std::env::var_os("OAG_AVCODEC_C_PATHS").is_some() {
        force_c_paths();
    }
    let ours = decode_atrac3p(
        blocks,
        format.channels,
        format.sample_rate,
        format.block_align,
    )
    .unwrap_or_else(|e| panic!("{label}: {e}"));
    let ours: Vec<i16> = ours.into_iter().map(to_s16).collect();
    assert_eq!(
        (theirs.channels, theirs.sample_rate),
        (format.channels, format.sample_rate),
        "{label}"
    );
    dump(label, blocks, format, theirs);
    assert_identical(label, &ours, &theirs.samples);
}

/// With `OAG_AVCODEC_DUMP=<dir>`, writes each stream's bare blocks and the
/// child's PCM, named with the geometry the `decode_blocks` example takes.
fn dump(label: &str, blocks: &[u8], format: at3::Format, theirs: &at3::Pcm) {
    let Some(dir) = std::env::var_os("OAG_AVCODEC_DUMP") else {
        return;
    };
    let stem: String = label
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let stem = format!(
        "{stem}.{}.{}.{}",
        format.channels, format.sample_rate, format.block_align
    );
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dir).expect("the dump directory");
    std::fs::write(dir.join(format!("{stem}.blocks")), blocks).expect("writes the blocks");
    let pcm: Vec<u8> = theirs
        .samples
        .iter()
        .flat_map(|s| s.to_le_bytes())
        .collect();
    std::fs::write(dir.join(format!("{stem}.s16")), pcm).expect("writes the PCM");
}

/// The `WAVE_FORMAT_EXTENSIBLE` subformat that means ATRAC3+.
const ATRAC3PLUS_GUID: [u8; 16] = [
    0xbf, 0xaa, 0x23, 0xe9, 0x58, 0xcb, 0x71, 0x44, 0xa1, 0x19, 0xff, 0xfa, 0x01, 0xe4, 0xce, 0x62,
];

/// What one stream's check counted.
#[derive(Debug, Default, PartialEq, Eq)]
struct Census {
    riff: usize,
    movies_with_audio: usize,
    /// Per-channel samples over every stream.
    frames: usize,
}

fn check_riff(label: &str, riff: &[u8], census: &mut Census) {
    let format = at3::describe(riff).expect("a RIFF").format;
    let cache = scratch::dir("avcodec-census");
    let theirs = at3::decode(riff, cache.path()).expect("the ffmpeg child decodes");
    compare(&format!("{label} [riff]"), riff_data(riff), format, &theirs);
    census.riff += 1;
    census.frames += theirs.samples.len() / usize::from(theirs.channels);
}

fn check_pmf(label: &str, movie: &[u8], census: &mut Census) {
    let header = pmf::Header::parse(movie).expect("a PSMF header");
    let Some(stream) = header.audio else { return };
    let (blocks, block_align) = pmf_blocks(&pmf::demux(movie).expect("demuxes"));
    let format = at3::Format {
        channels: u16::from(stream.channels),
        sample_rate: stream.frequency_hz().expect("a known rate"),
        block_align,
    };
    let cache = scratch::dir("avcodec-census");
    let theirs =
        at3::decode_frames(&blocks, format, cache.path()).expect("the ffmpeg child decodes");
    let label = format!("{label} [movie {block_align}]");
    compare(&label, &blocks, format, &theirs);
    census.movies_with_audio += 1;
    census.frames += theirs.samples.len() / usize::from(theirs.channels);
}

/// Every `.wad` entry, `SND0.AT3` and `ICON1.PMF` of one disc.
fn census(image: &str) -> Option<Census> {
    let image = oag_testdata::image(&format!("data/images/{image}"))?;
    let mut disc = DiscImage::open(&image).expect("the disc opens");
    let entries = disc.entries().expect("the file list").to_vec();
    let mut census = Census::default();
    for entry in &entries {
        let path = entry.path.to_ascii_uppercase();
        if path.ends_with(".AT3") {
            let riff = disc.read_entry(entry).expect("reads");
            check_riff(&entry.path, &riff, &mut census);
        } else if path.ends_with(".PMF") {
            let movie = disc.read_entry(entry).expect("reads");
            check_pmf(&entry.path, &movie, &mut census);
        } else if path.ends_with(".WAD") {
            let spec = format!("{}:{}", image.display(), entry.path);
            let mut wad = Archive::open(&spec).expect("opens");
            for index in 0..wad.directory().entries.len() {
                let head = wad.peek(index, 128).expect("peeks");
                let label = format!("{} entry {index}", entry.path);
                if head.starts_with(b"PSMF") {
                    let movie = wad.read(index).expect("reads");
                    check_pmf(&label, &movie, &mut census);
                } else if head.starts_with(b"RIFF")
                    && head.windows(16).any(|w| w == ATRAC3PLUS_GUID)
                {
                    let riff = wad.read(index).expect("reads");
                    check_riff(&label, &riff, &mut census);
                }
            }
        }
    }
    println!("{census:?}");
    Some(census)
}

#[test]
#[ignore = "needs a disc image in data/images/ and an ffmpeg"]
fn every_pulse_eu_stream_matches() {
    let Some(found) = census("pulse-psp-eu.chd") else {
        return;
    };
    assert_eq!(
        found,
        Census {
            riff: 94,
            movies_with_audio: 10,
            frames: 195_694_592,
        }
    );
}

#[test]
#[ignore = "needs a disc image in data/images/ and an ffmpeg"]
fn every_pulse_usa_stream_matches() {
    let Some(found) = census("pulse-psp-usa.chd") else {
        return;
    };
    assert_eq!(
        found,
        Census {
            riff: 94,
            movies_with_audio: 10,
            frames: 195_694_592,
        }
    );
}

#[test]
#[ignore = "needs a disc image in data/images/ and an ffmpeg"]
fn every_pure_eu_stream_matches() {
    let Some(found) = census("pure-psp-eu.chd") else {
        return;
    };
    assert_eq!(
        found,
        Census {
            riff: 26,
            movies_with_audio: 10,
            frames: 213_741_568,
        }
    );
}

#[test]
#[ignore = "needs a disc image in data/images/ and an ffmpeg"]
fn every_pure_usa_stream_matches() {
    let Some(found) = census("pure-psp-usa.chd") else {
        return;
    };
    assert_eq!(
        found,
        Census {
            riff: 26,
            movies_with_audio: 8,
            frames: 209_078_272,
        }
    );
}
