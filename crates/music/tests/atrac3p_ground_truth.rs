//! The in-process `atrac3p` the game decodes with against the `ffmpeg`
//! executable, sample for sample, on every ATRAC3+ stream the four PSP discs ship
//! (`docs/formats/atrac3plus.md`, "libavcodec in process"), and the game's own
//! decode with no `ffmpeg` to be found. The executable is this test's reference
//! only: the game runs none.
//!
//! **`#[ignore]`d and never run in CI.** Needs a disc image and an `ffmpeg`.
//! Empty on a build without `libavcodec` (`oag_music::inprocess::AVAILABLE`).
#![cfg(oag_libavcodec)]

use std::path::Path;
use std::process::Command;

use oag_assets::Archive;
use oag_disc::DiscImage;
use oag_music::{at3, inprocess};
use oag_testdata::scratch;
use oag_video::pmf;

/// The reference decode: the `ffmpeg` executable on the RIFF, read back as
/// interleaved `s16le`.
fn decode_with_ffmpeg(riff: &[u8], dir: &Path) -> at3::Pcm {
    let format = at3::describe(riff).expect("a RIFF").format;
    let input = dir.join("reference.at3");
    let output = dir.join("reference.s16le");
    std::fs::write(&input, riff).expect("writes the RIFF");
    let done = Command::new("ffmpeg")
        .args(["-hide_banner", "-loglevel", "error", "-y", "-i"])
        .arg(&input)
        .args(["-vn", "-acodec", "pcm_s16le"])
        .args(["-ar", &format.sample_rate.to_string()])
        .args(["-ac", &format.channels.to_string()])
        .args(["-f", "s16le"])
        .arg(&output)
        .output()
        .expect("ffmpeg runs");
    assert!(
        done.status.success(),
        "{}",
        String::from_utf8_lossy(&done.stderr)
    );
    let bytes = std::fs::read(&output).expect("ffmpeg wrote the samples");
    at3::Pcm {
        samples: bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| i16::from_le_bytes(*b))
            .collect(),
        channels: format.channels,
        sample_rate: format.sample_rate,
    }
}

/// Sample counts, geometry and then every sample equal. Bit-identity on x86-64
/// needs the assembly an `ffmpeg` is built with: a build without NASM is held
/// to 1 LSB and says so.
pub(crate) fn assert_matches_child(label: &str, ours: &at3::Pcm, theirs: &at3::Pcm) {
    assert_eq!(
        (ours.channels, ours.sample_rate),
        (theirs.channels, theirs.sample_rate),
        "{label}: geometry"
    );
    assert_eq!(
        ours.samples.len(),
        theirs.samples.len(),
        "{label}: sample count"
    );
    let pairs = ours.samples.iter().zip(&theirs.samples);
    let differing = pairs.clone().filter(|(a, b)| a != b).count();
    let max = pairs
        .map(|(a, b)| (i32::from(*a) - i32::from(*b)).abs())
        .max()
        .unwrap_or(0);
    println!(
        "{label}: {} samples, {differing} differ, max {max}",
        ours.samples.len()
    );
    if inprocess::HAS_ASSEMBLY || !cfg!(target_arch = "x86_64") {
        assert_eq!(differing, 0, "{label}: not bit-identical (max {max})");
    } else {
        println!("{label}: built without NASM, so held to 1 LSB only");
        assert!(max <= 1, "{label}: max {max}");
    }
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

fn compare(label: &str, blocks: &[u8], format: at3::Format, theirs: &at3::Pcm) {
    // For measuring how much of a difference is SIMD: `ffmpeg -cpuflags 0`'s paths.
    if std::env::var_os("OAG_AVCODEC_C_PATHS").is_some() {
        oag_avcodec::force_c_paths();
    }
    let ours = inprocess::atrac3p(blocks, format).unwrap_or_else(|e| panic!("{label}: {e:#}"));
    dump(label, blocks, format, theirs);
    assert_matches_child(label, &ours, theirs);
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
    let theirs = decode_with_ffmpeg(riff, cache.path());
    let data = at3::data_chunk(riff).expect("a data chunk");
    assert!(
        at3::is_atrac3plus(riff),
        "{label}: not told apart as ATRAC3+"
    );
    compare(&format!("{label} [riff]"), data, format, &theirs);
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
    let theirs = decode_with_ffmpeg(&at3::riff(&blocks, format), cache.path());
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

/// Set in the copy of this binary that runs with no `ffmpeg` to be found.
const NO_FFMPEG: &str = "OAG_TEST_NO_FFMPEG";

/// `SND0.AT3` and `Intro.PMF`'s track through `at3`'s own entry points, in a
/// process whose `PATH` holds nothing: the cache is fresh, so only the
/// in-process decoder can answer, and unwiring it turns this red.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_game_path_decodes_atrac3plus_with_no_ffmpeg() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-eu.chd") else {
        return;
    };
    if std::env::var_os(NO_FFMPEG).is_none() {
        let empty = scratch::dir("avcodec-no-ffmpeg-path");
        let name = std::thread::current()
            .name()
            .expect("a test thread has a name")
            .to_string();
        let status = Command::new(std::env::current_exe().expect("this binary"))
            .args(["--exact", &name, "--include-ignored", "--nocapture"])
            .env("PATH", empty.path())
            .env(NO_FFMPEG, "1")
            .status()
            .expect("running this test again");
        assert!(status.success(), "the decode without ffmpeg failed");
        return;
    }

    assert!(
        Command::new("ffmpeg").arg("-version").output().is_err(),
        "an ffmpeg is still reachable"
    );
    let mut disc = DiscImage::open(&image).expect("the disc opens");
    let snd = disc
        .entries()
        .expect("the file list")
        .iter()
        .find(|e| e.path.to_ascii_uppercase().ends_with("SND0.AT3"))
        .expect("SND0.AT3")
        .clone();
    let riff = disc.read_entry(&snd).expect("reads");
    let cache = scratch::dir("avcodec-no-ffmpeg");
    let pcm = at3::decode(&riff, cache.path()).expect("decodes with no ffmpeg");
    assert!(pcm.samples.iter().any(|&s| s != 0), "not silence");

    let spec = format!("{}:PSP_GAME/USRDIR/Data.wad", image.display());
    let mut data = Archive::open(&spec).expect("opening Data.wad");
    let movie = data.read_name(r"Data\Movies\Intro.PMF").expect("Intro.PMF");
    let header = pmf::Header::parse(&movie).expect("a PSMF header");
    let stream = header.audio.expect("an audio track");
    let (blocks, block_align) = pmf_blocks(&pmf::demux(&movie).expect("demuxes"));
    let format = at3::Format {
        channels: u16::from(stream.channels),
        sample_rate: stream.frequency_hz().expect("a known rate"),
        block_align,
    };
    let pcm = at3::decode_frames(&blocks, format, cache.path()).expect("the movie track decodes");
    assert_eq!(
        pcm.samples.len(),
        3_543_040,
        "interleaved samples of Intro.PMF's audio"
    );
}
