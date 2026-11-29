//! Decodes a whole movie file (`.PMF`, `.PSS`, `.IPF`, `.bik`, `.mp4`) as the
//! game does and prints how fast, for a target with no `cargo test` (an
//! Android device; `docs/formats/atrac3plus.md`, "Video decode speed").
//! `--raw` also writes every picture as raw `yuv420p`, for a script that needs
//! the frames (`scripts/compare-menu-movie-phase.py`).
//!
//! `decode_movie <file> [threads] [--raw <out.yuv>]`

#[cfg(feature = "libavcodec")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::time::Instant;

    use oag_avcodec::{Picture, Received, VideoCodec, VideoDecoder, VideoParams};
    use oag_video::packets::{self, Codec};

    use std::io::Write as _;

    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut raw = None;
    if let Some(at) = args.iter().position(|a| a == "--raw") {
        let out = args.get(at + 1).ok_or("--raw needs a file")?.clone();
        raw = Some(std::io::BufWriter::new(std::fs::File::create(out)?));
        args.drain(at..at + 2);
    }
    let (path, threads) = match args.as_slice() {
        [path] => (path, 1),
        [path, threads] => (path, threads.parse()?),
        _ => return Err("usage: decode_movie <file> [threads] [--raw <out.yuv>]".into()),
    };
    let blob = std::fs::read(path)?;
    let movie = packets::demux(&blob)?;
    drop(blob);
    let codec = match movie.codec {
        Codec::H264 => VideoCodec::H264,
        Codec::Mpeg2 => VideoCodec::Mpeg2,
        Codec::Ipu => VideoCodec::Ipu,
        Codec::Bink => VideoCodec::Bink,
    };
    let mut decoder = VideoDecoder::open(
        codec,
        &VideoParams {
            width: movie.width,
            height: movie.height,
            codec_tag: movie.codec_tag,
            extradata: &movie.extradata,
            threads,
        },
    )?;

    let mut picture = Picture::default();
    let mut times = Vec::with_capacity(movie.packets.len());
    let started = Instant::now();
    let mut last = started;
    let mut next = 0;
    let mut draining = false;
    loop {
        match decoder.receive(&mut picture)? {
            Received::Picture => {
                let now = Instant::now();
                times.push(now.duration_since(last).as_secs_f64() * 1000.0);
                last = now;
                if let Some(raw) = &mut raw {
                    raw.write_all(&picture.planes)?;
                }
                continue;
            }
            Received::Drained => break,
            Received::NeedsInput => {}
        }
        if let Some((packet, key)) = movie.packet(next) {
            if decoder.send(packet, key)? {
                next += 1;
            }
        } else if !draining {
            decoder.send(&[], false)?;
            draining = true;
        }
    }
    let total = started.elapsed().as_secs_f64();
    if let Some(mut raw) = raw {
        raw.flush()?;
    }
    let mut sorted = times.clone();
    sorted.sort_by(f64::total_cmp);
    let p99 = sorted
        .get(sorted.len().saturating_sub(1) * 99 / 100)
        .copied()
        .unwrap_or(0.0);
    println!(
        "{path}: {:?} {}x{} threads {threads}: {} of {} packets gave {} pictures in {total:.3} s \
         ({:.1} fps); per picture mean {:.2} ms, p99 {p99:.2} ms, max {:.2} ms",
        movie.codec,
        movie.width,
        movie.height,
        next,
        movie.packets.len(),
        times.len(),
        times.len() as f64 / total,
        total * 1000.0 / times.len().max(1) as f64,
        sorted.last().copied().unwrap_or(0.0),
    );
    Ok(())
}

#[cfg(not(feature = "libavcodec"))]
fn main() {
    eprintln!("decode_movie needs the libavcodec feature");
}
