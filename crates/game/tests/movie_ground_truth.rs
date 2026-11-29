//! Every movie of every disc, decoded in process the way the game plays it,
//! against the `ffmpeg` executable's own decode, picture for picture
//! (ADR-0101, decision 8; `docs/formats/atrac3plus.md`, "Video against the
//! executable").
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this
//! project does not ship, and it needs `ffmpeg` on `PATH`. See
//! `docs/architecture/adr/0006-no-copyrighted-content.md`.
//!
//! ```sh
//! just test-data
//! ```
//!
//! One test per source: a PSP disc walks its loose `.PMF` files and every
//! `PSMF` entry of its `.wad` archives, the PS2 disc its `.PSS` and `.IPF`
//! files, HD's its 37 `.bik`, 2048's package its `.mp4`. Each movie goes
//! through [`movie::open`] with the whole extent, must be served by
//! [`movie::libav`], and every picture must equal the executable's
//! (`-fps_mode passthrough`, so it neither drops nor repeats one), the count
//! included. Omega ships no movie.
//!
//! `the_ffmpeg_pipe_plays_the_pictures_libavcodec_does` holds [`movie::child`]
//! (the executable piping pictures, for builds without `libavcodec`) to the
//! in-process pictures. The rest are the Pulse intro through the boot: a
//! rewind, a [`movie::Feed`]
//! and the geometry the renderer is handed.

use std::io::Read as _;
use std::path::PathBuf;
use std::process::Command;

use oag_game::boot;
use oag_game::movie;
use oag_pulse as pulse;

fn image() -> Option<PathBuf> {
    oag_testdata::image("data/images/pulse-psp-usa.chd")
}

fn have_ffmpeg() -> bool {
    let ok = Command::new("ffmpeg")
        .arg("-version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if !ok {
        println!("skipping: ffmpeg is not on PATH");
    }
    ok
}

/// The frames this test converts. Small enough to keep the encode quick, big
/// enough to span more than one keyframe interval.
const FRAMES: usize = 48;

fn cache_dir() -> PathBuf {
    oag_testdata::scratch::cache("movie-ground-truth")
}

fn load() -> Option<boot::Boot> {
    let image = image()?;
    if !have_ffmpeg() {
        return None;
    }
    let options = boot::Options {
        // No saved language: these boot a fresh install every time.
        language: None,
        source: image.display().to_string(),
        // No downloadable content either: a pack carries no movies.
        dlc: Vec::new(),
        leg: oag_ui::frontend::Leg::LogoFmv,
        movie: Some(pulse::names::INTRO_MOVIE.to_string()),
        cache: cache_dir(),
        audio_cache: oag_source::cache::default_audio_cache_dir(),
        extent: movie::Extent::Frames(FRAMES),
        no_video: false,
        find_texture_packs: None,
    };
    Some(boot::load(&options).expect("loading the boot sequence"))
}

/// What `ffmpeg` reads a movie as, when its own bytes are not enough.
enum Input<'a> {
    /// The file as it is: a program stream, a Bink file, an MP4.
    Whole(&'a [u8]),
    /// A bare elementary stream and the demuxer to name for it.
    Raw(Vec<u8>, &'static str),
}

/// The input `ffmpeg` decodes `blob` from: a `.PMF`'s H.264 is demuxed by us
/// (the executable has no PSMF demuxer) and an `.IPF` is rewrapped as `ipum`,
/// as the movie path used to hand them over.
fn reference_input(blob: &[u8]) -> Input<'_> {
    if blob.starts_with(oag_video::pmf::MAGIC) {
        let video = oag_video::pmf::demux(blob).expect("the PSMF demuxes").video;
        Input::Raw(video, "h264")
    } else if blob.starts_with(&oag_video::ipf::MAGIC) {
        let parsed = oag_video::ipf::parse(blob).expect("the IPF parses");
        let bitstream = parsed.bitstream();
        let (width, height) = (parsed.header.width, parsed.header.height);
        Input::Raw(
            oag_video::ipf::ipum(&bitstream, width, height, parsed.len()),
            "ipu",
        )
    } else {
        Input::Whole(blob)
    }
}

/// What one source's walk found.
#[derive(Debug, Default)]
struct Census {
    movies: usize,
    pictures: usize,
}

/// Decodes `blob` through the game's movie path and the executable side by
/// side and fails at the first picture that differs.
fn check_movie(label: &str, blob: &[u8], census: &mut Census) {
    let scratch = oag_testdata::scratch::dir("movie-ground-truth");
    let key: String = label
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let mut opened = movie::open(
        blob,
        &key,
        scratch.path(),
        movie::Extent::Whole,
        movie::Decode::default(),
        None,
    )
    .unwrap_or_else(|e| panic!("{label}: {e:#}"));
    let frames = opened
        .frames
        .as_mut()
        .unwrap_or_else(|| panic!("{label}: no picture: {:?}", opened.no_picture_reason));
    assert_eq!(
        frames.decoder_label(),
        movie::libav::LABEL,
        "{label} is not decoded in process"
    );

    let input = scratch.path().join("input");
    let mut command = Command::new("ffmpeg");
    command.args(["-hide_banner", "-loglevel", "error", "-nostdin"]);
    match reference_input(blob) {
        Input::Whole(bytes) => std::fs::write(&input, bytes),
        Input::Raw(bytes, format) => {
            command.args(["-f", format]);
            std::fs::write(&input, bytes)
        }
    }
    .expect("writing the reference input");
    let mut child = command
        .arg("-i")
        .arg(&input)
        .args(["-map", "0:v:0", "-fps_mode", "passthrough"])
        .args(["-pix_fmt", "yuv420p", "-f", "rawvideo", "pipe:1"])
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("running ffmpeg");
    let mut theirs = std::io::BufReader::new(child.stdout.take().expect("piped"));

    let frame_len = frames.luma_len + 2 * frames.chroma_len;
    let mut want = vec![0u8; frame_len];
    let mut ours = movie::VideoFrame::default();
    let mut count = 0;
    while theirs.read_exact(&mut want).is_ok() {
        assert!(
            count < frames.len,
            "{label}: ffmpeg decodes more than our {} picture(s)",
            frames.len
        );
        frames
            .read_frame(count, &mut ours)
            .unwrap_or_else(|e| panic!("{label}: {e:#}"));
        if ours.bytes != want {
            let differing = ours.bytes.iter().zip(&want).filter(|(a, b)| a != b).count();
            let largest = ours
                .bytes
                .iter()
                .zip(&want)
                .map(|(a, b)| a.abs_diff(*b))
                .max()
                .unwrap_or(0);
            panic!(
                "{label}: picture {count} differs from ffmpeg's in {differing} of {frame_len} \
                 bytes, by up to {largest}"
            );
        }
        count += 1;
    }
    assert!(
        child.wait().expect("ffmpeg exits").success(),
        "{label}: ffmpeg failed"
    );
    assert_eq!(
        count, frames.len,
        "{label}: ffmpeg decodes {count} picture(s) and the game plays {}",
        frames.len
    );
    census.movies += 1;
    census.pictures += count;
}

/// Every loose `.PMF` and every `PSMF` entry of every `.wad` on a PSP disc.
fn walk_psp(image: &str) -> Option<Census> {
    let image = oag_testdata::image(&format!("data/images/{image}"))?;
    if !have_ffmpeg() {
        return None;
    }
    let mut disc = oag_disc::DiscImage::open(&image).expect("the disc opens");
    let entries = disc.entries().expect("the file list").to_vec();
    let mut census = Census::default();
    for entry in &entries {
        let path = entry.path.to_ascii_uppercase();
        if path.ends_with(".PMF") {
            let blob = disc.read_entry(entry).expect("reads");
            check_movie(&entry.path, &blob, &mut census);
        } else if path.ends_with(".WAD") {
            let spec = format!("{}:{}", image.display(), entry.path);
            let mut wad = oag_assets::Archive::open(&spec).expect("opens");
            for index in 0..wad.directory().entries.len() {
                if wad.peek(index, 4).expect("peeks").starts_with(b"PSMF") {
                    let blob = wad.read(index).expect("reads");
                    check_movie(&format!("{} entry {index}", entry.path), &blob, &mut census);
                }
            }
        }
    }
    println!("{census:?}");
    Some(census)
}

/// Every `.PSS` and `.IPF` on the PS2 disc.
fn walk_ps2() -> Option<Census> {
    let image = oag_testdata::image("data/images/pulse-ps2-eu.chd")?;
    if !have_ffmpeg() {
        return None;
    }
    let mut disc = oag_disc::DiscImage::open(&image).expect("the disc opens");
    let entries = disc.entries().expect("the file list").to_vec();
    let mut census = Census::default();
    for entry in &entries {
        let path = entry.path.to_ascii_uppercase();
        if path.ends_with(".PSS") || path.ends_with(".IPF") {
            let blob = disc.read_entry(entry).expect("reads");
            check_movie(&entry.path, &blob, &mut census);
        }
    }
    println!("{census:?}");
    Some(census)
}

/// Every movie in the given PSARC archives whose path ends with `extension`,
/// or with `shard` = `(at, of)` every `of`-th one from the `at`-th.
fn walk_psarcs(archives: &[PathBuf], extension: &str, shard: Option<(usize, usize)>) -> Census {
    let mut census = Census::default();
    let mut seen = 0usize;
    for archive in archives {
        let mut open = oag_assets::psarc::Archive::open_file(archive)
            .unwrap_or_else(|e| panic!("opening {}: {e}", archive.display()));
        let mut paths: Vec<String> = open
            .paths()
            .iter()
            .filter(|p| p.to_ascii_lowercase().ends_with(extension))
            .cloned()
            .collect();
        paths.sort();
        for path in paths {
            seen += 1;
            if shard.is_some_and(|(at, of)| (seen - 1) % of != at) {
                continue;
            }
            let blob = open.read_path(&path).expect("reads");
            check_movie(&path, &blob, &mut census);
        }
    }
    println!("{census:?}");
    census
}

/// Every `.bik` in HD's seven archives.
fn walk_hd() -> Option<Census> {
    let image = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso")?;
    if !have_ffmpeg() {
        return None;
    }
    let mut census = Census::default();
    for index in 0..7 {
        let spec = format!("{}:PS3_GAME/USRDIR/DATA0{index}.PSARC", image.display());
        let mut open = oag_assets::psarc::Archive::open(&spec).expect("the archive opens");
        let mut paths: Vec<String> = open
            .paths()
            .iter()
            .filter(|p| p.to_ascii_lowercase().ends_with(".bik"))
            .cloned()
            .collect();
        paths.sort();
        for path in paths {
            let blob = open.read_path(&path).expect("reads");
            check_movie(&format!("DATA0{index} {path}"), &blob, &mut census);
        }
    }
    println!("{census:?}");
    Some(census)
}

#[test]
#[ignore = "needs data/images/ and ffmpeg"]
fn every_pulse_psp_eu_movie_decodes_as_ffmpeg_does() {
    if let Some(census) = walk_psp("pulse-psp-eu.chd") {
        assert_eq!((census.movies, census.pictures), (23, 13840));
    }
}

#[test]
#[ignore = "needs data/images/ and ffmpeg"]
fn every_pulse_psp_usa_movie_decodes_as_ffmpeg_does() {
    if let Some(census) = walk_psp("pulse-psp-usa.chd") {
        assert_eq!((census.movies, census.pictures), (23, 13840));
    }
}

#[test]
#[ignore = "needs data/images/ and ffmpeg"]
fn every_pure_psp_eu_movie_decodes_as_ffmpeg_does() {
    if let Some(census) = walk_psp("pure-psp-eu.chd") {
        assert_eq!((census.movies, census.pictures), (17, 14070));
    }
}

#[test]
#[ignore = "needs data/images/ and ffmpeg"]
fn every_pure_psp_usa_movie_decodes_as_ffmpeg_does() {
    if let Some(census) = walk_psp("pure-psp-usa.chd") {
        assert_eq!((census.movies, census.pictures), (15, 10909));
    }
}

#[test]
#[ignore = "needs data/images/ and ffmpeg"]
fn every_ps2_movie_decodes_as_ffmpeg_does() {
    if let Some(census) = walk_ps2() {
        assert_eq!((census.movies, census.pictures), (4, 2586));
    }
}

#[test]
#[ignore = "needs data/images/ and ffmpeg"]
fn every_hd_movie_decodes_as_ffmpeg_does() {
    if let Some(census) = walk_hd() {
        assert_eq!((census.movies, census.pictures), (37, 12094));
    }
}

/// Every second `.mp4` (from `shard`, in path order) of every `.psarc` of a
/// decrypted 2048 folder: base, patch and DLC. Two shards per pressing run
/// side by side; every movie of the pressing is in one of them.
fn walk_2048(folder: &str, shard: usize) -> Option<Census> {
    let root = oag_testdata::exact(&format!("data/extracted/vita/{folder}"))?;
    if !have_ffmpeg() {
        return None;
    }
    let mut archives = Vec::new();
    for part in std::fs::read_dir(&root).expect("the folder lists") {
        let psp2 = part.expect("an entry").path().join("PSP2");
        let Ok(files) = std::fs::read_dir(&psp2) else {
            continue;
        };
        for file in files {
            let path = file.expect("an entry").path();
            if path.extension().is_some_and(|e| e == "psarc") {
                archives.push(path);
            }
        }
    }
    archives.sort();
    Some(walk_psarcs(&archives, ".mp4", Some((shard, 2))))
}

#[test]
#[ignore = "needs the decrypted 2048 package and ffmpeg"]
fn every_2048_eu_movie_decodes_as_ffmpeg_does_even() {
    if let Some(census) = walk_2048("PCSF00007", 0) {
        assert_eq!((census.movies, census.pictures), (13, 5396));
    }
}

#[test]
#[ignore = "needs the decrypted 2048 package and ffmpeg"]
fn every_2048_eu_movie_decodes_as_ffmpeg_does_odd() {
    if let Some(census) = walk_2048("PCSF00007", 1) {
        assert_eq!((census.movies, census.pictures), (13, 15424));
    }
}

#[test]
#[ignore = "needs the decrypted 2048 package and ffmpeg"]
fn every_2048_usa_movie_decodes_as_ffmpeg_does_even() {
    if let Some(census) = walk_2048("PCSA00015", 0) {
        assert_eq!((census.movies, census.pictures), (14, 8379));
    }
}

#[test]
#[ignore = "needs the decrypted 2048 package and ffmpeg"]
fn every_2048_usa_movie_decodes_as_ffmpeg_does_odd() {
    if let Some(census) = walk_2048("PCSA00015", 1) {
        assert_eq!((census.movies, census.pictures), (13, 15423));
    }
}

/// Playing the same movie twice - which is what a looping movie does at every
/// wrap - must give the same picture.
#[test]
#[ignore = "needs data/images/ and ffmpeg"]
fn rewinding_a_real_movie_reproduces_its_frames() {
    let Some(loaded) = load() else { return };
    let mut movie = loaded.movie.expect("the PSP disc carries the reel");
    let frames = movie.frames.as_mut().expect("the movie has a picture");

    let (mut first, mut again) = (movie::VideoFrame::default(), movie::VideoFrame::default());
    frames.read_frame(3, &mut first).expect("decoding forwards");
    frames
        .read_frame(FRAMES - 1, &mut movie::VideoFrame::default())
        .expect("running to the end");
    // Behind the cursor now: this flushes the decoder and replays.
    frames
        .read_frame(3, &mut again)
        .expect("decoding backwards");

    assert_eq!(first.bytes, again.bytes, "a rewind changed the picture");
}

/// A [`movie::Feed`] must hand over the same frames, in the same order, that
/// reading the store straight through does.
///
/// The unit tests in `movie.rs` cover the ring and the position arithmetic
/// without a decoder. What only a real movie can cover is the **worker**: that
/// the frames it pushes are the right ones, that it runs ahead rather than
/// waiting to be asked, and that a looping feed wraps back to frame 0 without
/// replaying the movie.
#[test]
#[ignore = "needs data/images/ and ffmpeg"]
fn a_feed_hands_over_the_frames_the_store_would() {
    let Some(loaded) = load() else { return };
    let mut movie = loaded.movie.expect("the PSP disc carries the reel");
    let store = movie.frames.take().expect("the movie has a picture");

    // The reference, decoded synchronously the way the render thread used to.
    let mut reference = Vec::new();
    let mut picture = movie::VideoFrame::default();
    let mut sync = store;
    for index in 0..FRAMES {
        sync.read_frame(index, &mut picture).expect("decoding");
        reference.push(picture.bytes.clone());
    }

    // `repeat`, so the position past the last frame is frame 0 again.
    let mut feed = movie::Feed::spawn(sync, true, movie.width, movie.height);
    assert_eq!(feed.len(), FRAMES);

    // One full pass, then far enough round again to have wrapped twice.
    for position in 0..(FRAMES as u64 * 2 + 5) {
        let frame = take_eventually(&mut feed, position);
        let index = (position % FRAMES as u64) as usize;
        assert_eq!(frame.position, position);
        assert_eq!(
            frame.index, index,
            "position {position} named the wrong frame"
        );
        assert_eq!(
            frame.picture.bytes, reference[index],
            "the feed's picture at position {position} is not the store's frame {index}"
        );
    }

    // Back to the start, which is what opening the menus a second time does.
    feed.restart();
    let frame = take_eventually(&mut feed, 0);
    assert_eq!(frame.index, 0, "a restarted feed begins again at frame 0");
    assert_eq!(frame.picture.bytes, reference[0]);
    assert!(feed.take_error().is_none(), "nothing failed to decode");
}

/// Waits for the worker to reach `position`, which it does in milliseconds.
///
/// `take_upto` returning `None` is the ordinary "not decoded yet" answer the
/// render thread deals with by keeping the picture it has. A test wants the
/// frame, so it waits - but with a bound, because a feed that never produces
/// anything must fail rather than hang the suite.
fn take_eventually(feed: &mut movie::Feed, position: u64) -> movie::Frame {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        if let Some(frame) = feed.take_upto(position) {
            return frame;
        }
        if let Some(reason) = feed.take_error() {
            panic!("the feed failed at position {position}: {reason}");
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the feed never produced position {position}"
        );
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

/// The geometry the renderer is handed must be the movie's own.
#[test]
#[ignore = "needs data/images/ and ffmpeg"]
fn the_decoded_geometry_matches_the_psmf_header() {
    let Some(loaded) = load() else { return };
    let movie = loaded.movie.expect("the PSP disc carries the reel");
    let frames = movie.frames.as_ref().expect("the movie has a picture");

    assert_eq!((movie.width, movie.height), (480, 272));
    assert_eq!(frames.chroma_width, movie.width.div_ceil(2));
    assert_eq!(frames.chroma_height, movie.height.div_ceil(2));
    assert_eq!(frames.luma_len, (movie.width * movie.height) as usize);
}

/// Decodes `blob` through the `ffmpeg` pipe ([`movie::child`], the fallback
/// for a movie `libav` refuses) and in process, and fails at the first picture that
/// differs; then rewinds the pipe from its end, as a looping movie does.
fn check_pipe(label: &str, blob: &[u8]) -> usize {
    let scratch = oag_testdata::scratch::dir("movie-pipe");
    let mut pipe = movie::child::frame_store(blob, "pipe", scratch.path(), usize::MAX)
        .unwrap_or_else(|e| panic!("{label}: {e:#}"));
    let mut ours = movie::libav::frame_store(blob, label, usize::MAX)
        .unwrap_or_else(|e| panic!("{label}: {e:#}"));
    assert_eq!(pipe.decoder_label(), movie::child::LABEL);
    assert_eq!(pipe.len, ours.len, "{label}: the two play different counts");
    let (mut a, mut b) = (movie::VideoFrame::default(), movie::VideoFrame::default());
    let mut third = Vec::new();
    for index in 0..pipe.len {
        pipe.read_frame(index, &mut a)
            .unwrap_or_else(|e| panic!("{label}: the pipe at {index}: {e:#}"));
        ours.read_frame(index, &mut b)
            .unwrap_or_else(|e| panic!("{label}: libavcodec at {index}: {e:#}"));
        assert!(
            a.bytes == b.bytes,
            "{label}: picture {index} differs between the pipe and libavcodec"
        );
        if index == 3 {
            third = a.bytes.clone();
        }
    }
    pipe.read_frame(3, &mut a)
        .unwrap_or_else(|e| panic!("{label}: rewinding the pipe: {e:#}"));
    assert!(
        a.bytes == third,
        "{label}: a rewound pipe changed picture 3"
    );
    pipe.len
}

/// The `ffmpeg` pipe plays every container's pictures exactly as the
/// in-process decoder does, and survives a rewind: the PS2's `.PSS` and
/// `.IPF`, Pulse's first `.PMF` entry of `Data.wad`, and an HD circuit's Bink
/// fly-by. A movie's clock is its sound or the tick, never its decoder, so the
/// pictures matching is what keeps a piped movie in time with its track.
#[test]
#[ignore = "needs data/images/ and ffmpeg"]
fn the_ffmpeg_pipe_plays_the_pictures_libavcodec_does() {
    if !have_ffmpeg() {
        return;
    }
    let mut pictures = 0;
    if let Some(image) = oag_testdata::image("data/images/pulse-ps2-eu.chd") {
        let mut disc = oag_disc::DiscImage::open(&image).expect("the disc opens");
        let entries = disc.entries().expect("the file list").to_vec();
        for name in ["DATA/MOVIES/BG640.IPF", "DATA/MOVIES/INTRO640.PSS"] {
            let entry = entries
                .iter()
                .find(|e| e.path.to_ascii_uppercase().ends_with(name))
                .unwrap_or_else(|| panic!("the PS2 disc has no {name}"));
            let blob = disc.read_entry(entry).expect("reads");
            pictures += check_pipe(name, &blob);
        }
    }
    if let Some(image) = oag_testdata::image("data/images/pulse-psp-eu.chd") {
        let spec = format!("{}:PSP_GAME/USRDIR/Data.wad", image.display());
        let mut wad = oag_assets::Archive::open(&spec).expect("opens");
        let index = (0..wad.directory().entries.len())
            .find(|&i| wad.peek(i, 4).expect("peeks").starts_with(b"PSMF"))
            .expect("Data.wad holds a movie");
        let blob = wad.read(index).expect("reads");
        pictures += check_pipe("Data.wad PSMF", &blob);
    }
    if let Some(image) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") {
        let spec = format!("{}:PS3_GAME/USRDIR/DATA00.PSARC", image.display());
        let mut open = oag_assets::psarc::Archive::open(&spec).expect("the archive opens");
        let path = open
            .paths()
            .iter()
            .find(|p| p.to_ascii_lowercase().ends_with("/fe/preview.bik"))
            .cloned()
            .expect("DATA00 carries a fly-by");
        let blob = open.read_path(&path).expect("reads");
        pictures += check_pipe(&path, &blob);
    }
    println!("{pictures} picture(s) through the pipe");
}
