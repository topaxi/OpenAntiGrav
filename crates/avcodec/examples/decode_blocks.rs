//! Decodes bare ATRAC3+ blocks to interleaved `s16le`, for a target with no
//! `cargo test` (an Android device): the blocks and the reference PCM come from
//! the ground truth's `OAG_AVCODEC_DUMP`
//! (`docs/formats/atrac3plus.md`, "libavcodec in process").
//!
//! `decode_blocks <channels> <rate> <block_align> <blocks> <out.s16>`

#[cfg(feature = "libavcodec")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::io::Write as _;

    use oag_avcodec::{decode_atrac3p, force_c_paths, to_s16};

    let args: Vec<String> = std::env::args().skip(1).collect();
    let [channels, rate, block_align, input, output] = args.as_slice() else {
        return Err("usage: decode_blocks <channels> <rate> <block_align> <blocks> <out>".into());
    };
    if std::env::var_os("OAG_AVCODEC_C_PATHS").is_some() {
        force_c_paths();
    }
    let blocks = std::fs::read(input)?;
    let started = std::time::Instant::now();
    let samples = decode_atrac3p(
        &blocks,
        channels.parse()?,
        rate.parse()?,
        block_align.parse()?,
    )?;
    let elapsed = started.elapsed().as_secs_f64();
    let mut out = std::io::BufWriter::new(std::fs::File::create(output)?);
    for sample in &samples {
        out.write_all(&to_s16(*sample).to_le_bytes())?;
    }
    out.flush()?;
    println!("{} samples in {elapsed:.3} s", samples.len());
    Ok(())
}

#[cfg(not(feature = "libavcodec"))]
fn main() {
    eprintln!("build with --features libavcodec");
}
