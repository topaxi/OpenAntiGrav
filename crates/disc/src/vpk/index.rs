//! A seek index over one deflated entry: checkpoints a read can start from.
//!
//! Every [`Index`] checkpoint is a deflate block boundary: how many bytes had
//! been inflated, where in the compressed stream (to the bit) the next block
//! starts, and the 32 KiB of output before it. The output from one checkpoint to
//! the next is a **span**: the unit a read inflates, verifies against the CRC32
//! recorded for it, and caches.
//!
//! The bytes, little-endian: [`MAGIC`], the checkpoint windows one after the
//! other (deflated where that is smaller), the table of [`RECORD`]-byte
//! checkpoints, and a [`FOOTER`]-byte footer naming the table and the entry it
//! was built from. Written front to back, so a build never seeks.

use std::io::{Read, Write};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use super::store::{IndexError, Watch};
use super::zran::Inflater;

const MAGIC: &[u8; 8] = b"OAGZIDX1";
/// Output, input, window offset (u64), window length, span CRC32 (u32), bits (u8).
const RECORD: usize = 33;
/// Table offset, entry size, packed size (u64), count, table CRC32, entry CRC32,
/// windows CRC32 (u32), [`MAGIC`].
const FOOTER: usize = 48;
const WINDOW: usize = 32 << 10;
/// A span past this is refused: one deflate block is never near it in what the
/// common compressors write.
const MAX_SPAN: u64 = 64 << 20;

/// What the entry the index describes looks like in the ZIP.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Of {
    pub(super) size: u64,
    pub(super) packed: u64,
    pub(super) crc: u32,
}

#[derive(Debug, Clone, Copy, Default)]
struct Point {
    out: u64,
    input: u64,
    window_at: u64,
    window_len: u32,
    crc: u32,
    bits: u8,
}

/// Where an index's bytes are.
#[derive(Debug)]
pub(super) enum Backing {
    /// A file in the cache.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    File(Mutex<std::fs::File>),
    /// Held in memory: the browser has nowhere else.
    #[cfg_attr(not(any(test, target_arch = "wasm32")), allow(dead_code))]
    Memory(Arc<Vec<u8>>),
}

impl Backing {
    fn len(&self) -> std::io::Result<u64> {
        match self {
            Self::File(file) => oag_thread::lock(file)
                .map_err(|_| std::io::Error::other("poisoned"))?
                .metadata()
                .map(|m| m.len()),
            Self::Memory(bytes) => Ok(bytes.len() as u64),
        }
    }

    fn read_at(&self, at: u64, len: usize) -> std::io::Result<Vec<u8>> {
        use std::io::{Seek, SeekFrom};
        match self {
            Self::File(file) => {
                let mut buf = vec![0u8; len];
                let mut file =
                    oag_thread::lock(file).map_err(|_| std::io::Error::other("poisoned"))?;
                file.seek(SeekFrom::Start(at))?;
                file.read_exact(&mut buf)?;
                Ok(buf)
            }
            Self::Memory(bytes) => usize::try_from(at)
                .ok()
                .and_then(|at| bytes.get(at..at.checked_add(len)?))
                .map(<[u8]>::to_vec)
                .ok_or_else(|| std::io::ErrorKind::UnexpectedEof.into()),
        }
    }
}

/// An opened index.
#[derive(Debug)]
pub(super) struct Index {
    of: Of,
    points: Vec<Point>,
    backing: Backing,
}

/// One span as it has to be read and inflated.
#[derive(Debug, Clone, Copy)]
pub(super) struct Span {
    /// Where in the entry's output it starts.
    pub(super) out: u64,
    /// How many bytes it inflates to.
    pub(super) len: usize,
    /// The compressed bytes to read, from the start of the entry's data.
    pub(super) from: u64,
    pub(super) packed: usize,
    at: usize,
}

fn le32(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().expect("four bytes"))
}
fn le64(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(b[at..at + 8].try_into().expect("eight bytes"))
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = flate2::Crc::new();
    crc.update(bytes);
    crc.sum()
}

impl Index {
    /// Reads the footer and the table, and refuses an index that is not a whole
    /// one of `of`.
    pub(super) fn open(backing: Backing, of: Of) -> Option<Self> {
        let len = backing.len().ok()?;
        let body = len.checked_sub(FOOTER as u64)?;
        let foot = backing.read_at(body, FOOTER).ok()?;
        let (table_at, count) = (le64(&foot, 0), le32(&foot, 24) as usize);
        let wanted = Of {
            size: le64(&foot, 8),
            packed: le64(&foot, 16),
            crc: le32(&foot, 32),
        };
        if &foot[40..] != MAGIC
            || wanted != of
            || table_at.checked_add(count as u64 * RECORD as u64) != Some(body)
            || backing.read_at(0, MAGIC.len()).ok()? != MAGIC
        {
            return None;
        }
        // An index in memory came from the page's store, which nothing deletes
        // after a failed read: its windows are checked on the way in. A file's
        // are checked span by span, and the file deleted.
        if let Backing::Memory(bytes) = &backing {
            let windows = bytes.get(MAGIC.len()..usize::try_from(table_at).ok()?)?;
            if crc32(windows) != le32(&foot, 36) {
                return None;
            }
        }
        let table = backing.read_at(table_at, count * RECORD).ok()?;
        if crc32(&table) != le32(&foot, 28) {
            return None;
        }
        let points: Vec<Point> = table
            .as_chunks::<RECORD>()
            .0
            .iter()
            .map(|r| Point {
                out: le64(r, 0),
                input: le64(r, 8),
                window_at: le64(r, 16),
                window_len: le32(r, 24),
                crc: le32(r, 28),
                bits: r[32],
            })
            .collect();
        let ordered = points.first().is_some_and(|p| p.out == 0 && p.input == 0)
            && points
                .windows(2)
                .all(|p| p[0].out < p[1].out && p[0].input <= p[1].input)
            && points.iter().all(|p| {
                p.out <= of.size
                    && p.input <= of.packed
                    && p.bits < 8
                    && p.window_at + u64::from(p.window_len) <= table_at
            });
        ordered.then_some(Self {
            of,
            points,
            backing,
        })
    }

    /// The span holding output byte `offset`.
    pub(super) fn span_at(&self, offset: u64) -> usize {
        self.points
            .partition_point(|p| p.out <= offset)
            .saturating_sub(1)
    }

    pub(super) fn span(&self, at: usize) -> Span {
        let point = self.points[at];
        let (end_out, end_in) = self
            .points
            .get(at + 1)
            .map_or((self.of.size, self.of.packed), |n| (n.out, n.input));
        let from = point.input - u64::from(point.bits > 0);
        // A few bytes past the next boundary: the inflater may look ahead.
        let to = (end_in + 8).min(self.of.packed);
        Span {
            out: point.out,
            len: (end_out - point.out) as usize,
            from,
            packed: (to - from) as usize,
            at,
        }
    }

    /// How many checkpoints resume in the middle of a byte.
    #[cfg(test)]
    pub(super) fn mid_byte_points(&self) -> usize {
        self.points.iter().filter(|p| p.bits > 0).count()
    }

    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.points.len()
    }

    /// Gives checkpoint `at` another's window.
    #[cfg(test)]
    pub(super) fn swap_window(&mut self, at: usize, from: usize) {
        let from = self.points[from];
        self.points[at].window_at = from.window_at;
        self.points[at].window_len = from.window_len;
    }

    fn window(&self, point: Point) -> Result<Vec<u8>, String> {
        let held = self
            .backing
            .read_at(point.window_at, point.window_len as usize)
            .map_err(|e| format!("seek index: {e}"))?;
        let len = point.out.min(WINDOW as u64) as usize;
        if held.len() == len {
            return Ok(held);
        }
        let mut window = Vec::with_capacity(len);
        flate2::read::DeflateDecoder::new(&held[..])
            .take(len as u64)
            .read_to_end(&mut window)
            .map_err(|e| format!("seek index window: {e}"))?;
        if window.len() != len {
            return Err("seek index window is short".into());
        }
        Ok(window)
    }

    /// Inflates `span` from its compressed bytes and checks it against the CRC32
    /// the build recorded.
    pub(super) fn inflate(&self, span: Span, packed: &[u8]) -> Result<Vec<u8>, String> {
        let point = self.points[span.at];
        let mut inflater = Inflater::new()?;
        let mut input = packed;
        if point.bits > 0 {
            let (&first, rest) = input.split_first().ok_or("no input")?;
            inflater.prime(point.bits, first)?;
            input = rest;
        }
        if point.out > 0 {
            inflater.set_window(&self.window(point)?)?;
        }
        let mut out = vec![0u8; span.len];
        let mut filled = 0;
        while filled < out.len() {
            let step = inflater.step(input, &mut out[filled..], false)?;
            input = &input[step.consumed..];
            filled += step.produced;
            if step.end || (step.consumed == 0 && step.produced == 0) {
                break;
            }
        }
        if filled != out.len() || crc32(&out) != point.crc {
            return Err(format!(
                "the {} bytes at {} do not match what was indexed",
                span.len, span.out
            ));
        }
        Ok(out)
    }
}

struct Builder<W> {
    writer: W,
    written: u64,
    points: Vec<Point>,
    span_crc: flate2::Crc,
    windows: flate2::Crc,
}

impl<W: Write> Builder<W> {
    fn put(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        self.written += bytes.len() as u64;
        self.writer.write_all(bytes)
    }

    /// Closes the span before `point` and opens one at it, writing its window.
    fn checkpoint(&mut self, out: u64, input: u64, bits: u8, window: &[u8]) -> std::io::Result<()> {
        if let Some(last) = self.points.last_mut() {
            last.crc = self.span_crc.sum();
            self.span_crc.reset();
        }
        let mut small = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::fast());
        small.write_all(window)?;
        let small = small.finish()?;
        let held: &[u8] = if small.len() < window.len() {
            &small
        } else {
            window
        };
        self.points.push(Point {
            out,
            input,
            window_at: self.written,
            window_len: held.len() as u32,
            crc: 0,
            bits,
        });
        let held = held.to_vec();
        self.windows.update(&held);
        self.put(&held)
    }
}

/// Inflates the whole deflate stream `reader` once, writing an index with a
/// checkpoint at the first block boundary past every `span` bytes, and checks the
/// size and CRC32 of the whole against `of`.
pub(super) fn build(
    mut reader: impl Read,
    writer: impl Write,
    of: Of,
    span: u64,
    watch: Watch<'_>,
    failed: impl Fn(&std::io::Error) -> IndexError,
) -> Result<(), IndexError> {
    let damaged = |why: String| IndexError::Damaged(why);
    let mut build = Builder {
        writer,
        written: 0,
        points: Vec::new(),
        span_crc: flate2::Crc::new(),
        windows: flate2::Crc::new(),
    };
    build.put(MAGIC).map_err(|e| failed(&e))?;
    build.checkpoint(0, 0, 0, &[]).map_err(|e| failed(&e))?;

    let mut inflater = Inflater::new().map_err(damaged)?;
    let mut input = vec![0u8; 256 << 10];
    let (mut held, mut used) = (0usize, 0usize);
    // The window stays in front of the next chunk's output.
    let mut output = vec![0u8; WINDOW + (1 << 20)];
    let mut filled = 0usize;
    let (mut total_in, mut total_out) = (0u64, 0u64);
    let mut whole = flate2::Crc::new();
    loop {
        if used == held {
            if watch.cancel.load(Ordering::Relaxed) {
                return Err(IndexError::Cancelled);
            }
            held = reader
                .read(&mut input)
                .map_err(|e| IndexError::Io(e.to_string()))?;
            used = 0;
        }
        if filled == output.len() {
            output.copy_within(filled - WINDOW.., 0);
            filled = WINDOW;
        }
        let step = inflater
            .step(&input[used..held], &mut output[filled..], true)
            .map_err(damaged)?;
        used += step.consumed;
        total_in += step.consumed as u64;
        let produced = &output[filled..filled + step.produced];
        whole.update(produced);
        build.span_crc.update(produced);
        filled += step.produced;
        total_out += step.produced as u64;
        watch
            .done
            .fetch_add(step.produced as u64, Ordering::Relaxed);
        if total_out > of.size {
            break;
        }
        if step.end {
            break;
        }
        let since = total_out - build.points.last().expect("the first point").out;
        if since > MAX_SPAN {
            return Err(damaged(
                "its compressed blocks are too large to index: re-pack the .vpk stored (zip -0)"
                    .into(),
            ));
        }
        if since >= span && total_out < of.size && step.at_block_boundary() {
            let at_bit = total_in * 8 - step.unused_bits();
            let next = at_bit.div_ceil(8);
            let window = &output[filled - filled.min(WINDOW)..filled];
            build
                .checkpoint(total_out, next, (next * 8 - at_bit) as u8, window)
                .map_err(|e| failed(&e))?;
        }
        if step.consumed == 0 && step.produced == 0 && held == 0 {
            break;
        }
    }
    if total_out != of.size || whole.sum() != of.crc {
        return Err(damaged(format!(
            "inflated to {total_out} bytes with CRC {:08x}, the ZIP says {} and {:08x}",
            whole.sum(),
            of.size,
            of.crc
        )));
    }
    if let Some(last) = build.points.last_mut() {
        last.crc = build.span_crc.sum();
    }
    let table: Vec<u8> = build
        .points
        .iter()
        .flat_map(|p| {
            let mut record = [0u8; RECORD];
            record[0..8].copy_from_slice(&p.out.to_le_bytes());
            record[8..16].copy_from_slice(&p.input.to_le_bytes());
            record[16..24].copy_from_slice(&p.window_at.to_le_bytes());
            record[24..28].copy_from_slice(&p.window_len.to_le_bytes());
            record[28..32].copy_from_slice(&p.crc.to_le_bytes());
            record[32] = p.bits;
            record
        })
        .collect();
    let mut foot = Vec::with_capacity(FOOTER);
    foot.extend(build.written.to_le_bytes());
    foot.extend(of.size.to_le_bytes());
    foot.extend(of.packed.to_le_bytes());
    foot.extend((build.points.len() as u32).to_le_bytes());
    foot.extend(crc32(&table).to_le_bytes());
    foot.extend(of.crc.to_le_bytes());
    foot.extend(build.windows.sum().to_le_bytes());
    foot.extend(MAGIC);
    build.put(&table).map_err(|e| failed(&e))?;
    build.put(&foot).map_err(|e| failed(&e))?;
    build.writer.flush().map_err(|e| failed(&e))
}
