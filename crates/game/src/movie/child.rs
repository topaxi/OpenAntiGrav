//! The `ffmpeg` executable decoding a movie's pictures into a pipe as it
//! plays, for a build without `libavcodec` (Windows with MSVC, macOS) and for a
//! movie [`super::libav`] refused (ADR-0101, decisions 2 and 4). Nothing is
//! written but the movie's own bytes, which the executable reads from a file.
//!
//! Also the source files a container-hosted audio track is decoded from.

use std::io::{BufReader, Read as _};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Stdio};

use anyhow::{Context, Result, bail};
use log::warn;
use oag_video::{ipf, packets, pmf};

use super::{FrameStore, Geometry, PixelFormat, VideoDecoder, VideoFrame};

/// What [`VideoDecoder::label`] says for this decoder.
pub const LABEL: &str = "ffmpeg";

/// The executable decoding one movie, a picture at a time off its stdout.
#[derive(Debug)]
struct Pipe {
    key: String,
    /// The file the executable reads, and the demuxer to name for it when it
    /// is a bare elementary stream.
    input: PathBuf,
    format: Option<&'static str>,
    geometry: Geometry,
    len: usize,
    running: Option<(Child, BufReader<ChildStdout>)>,
    /// The index of the next picture the pipe hands over.
    next: usize,
}

impl Pipe {
    fn spawn(&self) -> Result<(Child, BufReader<ChildStdout>)> {
        let mut command = oag_ffmpeg::command(oag_ffmpeg::Tool::Ffmpeg);
        command.args(["-hide_banner", "-loglevel", "error", "-nostdin"]);
        if let Some(format) = self.format {
            command.args(["-f", format]);
        }
        let mut child = command
            .arg("-i")
            .arg(&self.input)
            .args(["-map", "0:v:0", "-frames:v", &self.len.to_string()])
            // Every picture the decoder gives, neither repeated nor dropped
            // to fit a rate: the player paces them.
            .args(["-fps_mode", "passthrough"])
            .args(["-pix_fmt", "yuv420p", "-f", "rawvideo", "pipe:1"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .context("running ffmpeg")?;
        let stdout = child.stdout.take().context("ffmpeg's stdout")?;
        Ok((child, BufReader::new(stdout)))
    }

    fn stop(&mut self) {
        if let Some((mut child, _)) = self.running.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl VideoDecoder for Pipe {
    fn label(&self) -> &'static str {
        LABEL
    }

    fn geometry(&self) -> Geometry {
        self.geometry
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
        if index < self.next {
            self.rewind();
        }
        if self.running.is_none() {
            self.running = Some(self.spawn()?);
        }
        let (_, stdout) = self.running.as_mut().expect("spawned above");
        out.bytes.resize(self.geometry.frame_len(), 0);
        while self.next <= index {
            stdout
                .read_exact(&mut out.bytes)
                .with_context(|| format!("ffmpeg ended {} at picture {}", self.key, self.next))?;
            self.next += 1;
        }
        Ok(())
    }

    fn rewind(&mut self) {
        self.stop();
        self.next = 0;
    }
}

impl Drop for Pipe {
    fn drop(&mut self) {
        self.stop();
    }
}

/// A [`FrameStore`] whose pictures the `ffmpeg` executable decodes, playing the
/// first `wanted`. The movie's bytes are written under `cache_dir` for it to
/// read.
///
/// # Errors
///
/// No `ffmpeg`, a container [`packets::demux`] cannot read, or a file that
/// cannot be written.
pub(super) fn frame_store(
    blob: &[u8],
    key: &str,
    cache_dir: &Path,
    wanted: usize,
) -> Result<FrameStore> {
    if ffmpeg_missing() {
        bail!("ffmpeg is not on PATH, and this build decodes no movie without it");
    }
    let cut = packets::demux(blob).with_context(|| format!("reading {key}'s video"))?;
    let len = wanted.min(cut.packets.len());
    if len == 0 {
        bail!("{key} holds no pictures");
    }
    // The executable has no PSMF demuxer and reads an IPU stream only in its
    // own `ipum` wrapper; everything else it reads as it ships.
    let (input, format) = if blob.starts_with(pmf::MAGIC) {
        let video = pmf::demux(blob).context("demuxing the PSMF")?.video;
        (ensure_source(cache_dir, key, "h264", &video)?, Some("h264"))
    } else if blob.starts_with(&ipf::MAGIC) {
        let parsed = ipf::parse(blob).map_err(|e| anyhow::anyhow!("parsing {key}: {e}"))?;
        let wrapped = ipf::ipum(
            &parsed.bitstream(),
            parsed.header.width,
            parsed.header.height,
            parsed.len(),
        );
        (ensure_source(cache_dir, key, "ipu", &wrapped)?, Some("ipu"))
    } else {
        // The extension a container-hosted audio track's own copy has, so the
        // two share one file.
        let ext = match cut.codec {
            packets::Codec::Bink => "bik",
            packets::Codec::Mpeg2 => "pss",
            packets::Codec::H264 | packets::Codec::Ipu => "mp4",
        };
        (ensure_source(cache_dir, key, ext, blob)?, None)
    };
    let geometry = Geometry::new(cut.width, cut.height);
    Ok(FrameStore {
        path: input.clone(),
        len,
        luma_len: geometry.luma_len(),
        chroma_len: geometry.chroma_len(),
        chroma_width: geometry.chroma_width,
        chroma_height: geometry.chroma_height,
        source: Box::new(Pipe {
            key: key.to_string(),
            input,
            format,
            geometry,
            len,
            running: None,
            next: 0,
        }),
    })
}

/// Whether `ffmpeg` is absent (system or downloaded); the first miss logs
/// the one line a player needs, and every later movie skips quietly.
pub(super) fn ffmpeg_missing() -> bool {
    static WARNED: std::sync::Once = std::sync::Once::new();
    let missing = oag_ffmpeg::is_missing();
    if missing {
        WARNED.call_once(|| {
            warn!(
                "ffmpeg is not installed and this build has no movie decoder of its own, so \
                 the intro is skipped and movies show no picture (the game is otherwise \
                 fine). Install ffmpeg to see them; `--no-video` hides this message"
            );
        });
    }
    missing
}

/// Runs `write` against a temporary file beside `output` and renames it into
/// place when `write` succeeds, so a reader (or a second writer of the same
/// key) sees a complete file or none. The temporary is removed on failure.
pub(super) fn write_atomically(
    output: &Path,
    write: impl FnOnce(&Path) -> Result<()>,
) -> Result<()> {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let mut name = output.file_name().unwrap_or_default().to_os_string();
    name.push(format!(
        ".{}-{}.part",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let part = output.with_file_name(name);
    let result = write(&part).and_then(|()| {
        std::fs::rename(&part, output)
            .with_context(|| format!("moving {} into place", part.display()))
    });
    if result.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    result
}

/// Writes `blob` under `cache_dir` as `{key}.{ext}`, unless a file already
/// there is already the right length: what the executable reads a movie from,
/// and what a container-hosted audio track is decoded from.
pub(super) fn ensure_source(
    cache_dir: &Path,
    key: &str,
    ext: &str,
    blob: &[u8],
) -> Result<PathBuf> {
    std::fs::create_dir_all(cache_dir)
        .with_context(|| format!("creating {}", cache_dir.display()))?;
    let path = cache_dir.join(format!("{key}.{ext}"));
    let already_written = std::fs::metadata(&path).is_ok_and(|m| m.len() == blob.len() as u64);
    if !already_written {
        write_atomically(&path, |part| {
            std::fs::write(part, blob).with_context(|| format!("writing {}", part.display()))
        })?;
    }
    Ok(path)
}
