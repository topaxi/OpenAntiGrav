//! Reading a Vita `.vpk` in place.
//!
//! A `.vpk` is a ZIP of an installed game's folder. The community's NoNpDrm
//! dumps are made by copying the folder off a console, where the file system
//! driver has already removed the PFS layer, so the files in one are plain: the
//! archives, `sce_sys/param.sfo`, and `sce_sys/package/work.bin` beside an
//! `eboot.bin` that is still an NpDrm SELF. This engine reads none of the SELF,
//! so it needs none of the licence either.
//!
//! # What is read
//!
//! The central directory (ZIP64 included), then any range of an entry:
//!
//! - **Stored** entries are read at random, which is what a multi-gigabyte
//!   `data.psarc` needs.
//! - **Deflated** entries up to [`INFLATE_LIMIT`] are inflated whole into memory
//!   and kept. A set holding one past it (2048's `data.psarc`, when a packer
//!   compressed it) is read through seek indexes [`index_set`] builds once, for
//!   every deflated entry past [`INDEX_OVER`]: a read inflates the span it falls
//!   in, not the entry. Without them the oversize entry is refused by name
//!   ([`Problem::NeedsIndex`]). Nothing here indexes on a read.
//! - Encrypted entries and other compression methods are refused by name
//!   ([`Problem`]); [`check`] says which before anything is mounted.
//!
//! # One title, several `.vpk` files
//!
//! A patch and a DLC pack ship as `.vpk` files of their own, with the same
//! `TITLE_ID` as the base. [`VpkSet::open`] unions every `.vpk` beside the one
//! named whose `param.sfo` carries the same `TITLE_ID`, each file's paths
//! prefixed by its own file stem (`base/PSP2/data.psarc`,
//! `patch/PSP2/data1.psarc`), so a title's archive names - which differ between
//! base, patch and DLC - resolve by suffix the way they do in an extracted
//! folder.

use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::error::{Error, Result};
use crate::mount::{self, ImageFile};
use crate::package::{PackageFile, PackageSource};

mod index;
mod problem;
mod store;
mod zran;
pub use problem::Problem;
pub use store::{IndexError, Watch, cache_dir, set_cache_dir};
#[cfg(target_arch = "wasm32")]
pub use store::{export_index, import_index};

/// Where a set keeps its seek indexes, and the sizes that decide what gets one.
#[derive(Debug, Clone)]
pub struct Options {
    /// The index cache.
    pub cache: PathBuf,
    /// [`INDEX_OVER`] outside a test.
    pub threshold: u64,
    /// [`SPAN`] outside a test.
    pub span: u64,
    /// [`INFLATE_LIMIT`] outside a test.
    pub limit: u64,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            cache: cache_dir(),
            threshold: INDEX_OVER,
            span: SPAN,
            limit: INFLATE_LIMIT,
        }
    }
}

/// The ZIP local-file magic every `.vpk` begins with.
pub const MAGIC: &[u8; 4] = b"PK\x03\x04";

/// The largest deflated entry this reads without a seek index, inflated whole.
pub const INFLATE_LIMIT: u64 = 1 << 30;

/// The size past which a deflated entry gets a seek index, once a set needs one
/// at all. A patch or DLC archive is hundreds of megabytes and several do not
/// fit [`CACHE_BUDGET`] together.
pub const INDEX_OVER: u64 = 64 << 20;

/// How many inflated bytes lie between two checkpoints of a seek index
/// (`docs/formats/vita-package.md`, "Compressed sets are indexed once").
pub const SPAN: u64 = 1 << 20;

/// The disk or memory a seek index of `inflated` bytes takes at most: one 32 KiB
/// window a span.
#[must_use]
pub fn index_bytes(inflated: u64) -> u64 {
    inflated.div_ceil(SPAN) * (32 << 10)
}

/// How many bytes of inflated spans are kept.
pub const SPAN_BUDGET: usize = 32 << 20;

/// How many inflated bytes are kept across entries. A race reads a patch's
/// `data1` and `data2` interleaved with the base, so a one-entry cache would
/// inflate a hundred megabytes on every switch.
pub const CACHE_BUDGET: usize = 512 << 20;

const EOCD: u32 = 0x0605_4b50;
const EOCD64: u32 = 0x0606_4b50;
const EOCD64_LOCATOR: u32 = 0x0706_4b50;
const CENTRAL: u32 = 0x0201_4b50;
const LOCAL: u32 = 0x0403_4b50;

#[derive(Debug, Clone)]
struct ZipEntry {
    name: String,
    method: u16,
    packed: u64,
    size: u64,
    local: u64,
    crc: u32,
}

#[derive(Debug)]
struct Member {
    path: PathBuf,
    file: ImageFile,
    entries: Vec<ZipEntry>,
}

/// One or more `.vpk` files of a title, read in place.
#[derive(Debug)]
pub struct VpkSet {
    members: Vec<Member>,
    files: Vec<PackageFile>,
    at: Vec<(usize, usize)>,
    options: Options,
    /// The seek index of a deflated entry past [`Options::threshold`], by
    /// `(member, entry)`, `None` once it was looked for and is not there.
    indexes: HashMap<(usize, usize), Option<Indexed>>,
}

#[derive(Debug, Clone)]
struct Indexed {
    slot: store::Slot,
    index: Arc<index::Index>,
    /// Where the entry's compressed bytes start in the `.vpk`.
    start: u64,
}

/// Inflated deflate entries, least recently used first, keyed by archive path
/// and the entry's local-header offset, within [`CACHE_BUDGET`] bytes in all (one
/// entry is always kept).
///
/// **Process-wide, not per set**: a race opens the same `.vpk` through several
/// readers (the archives, the sound banks, the boot movies), and a per-set cache
/// inflated a hundred-megabyte patch archive once for each of them.
type InflateCache = Vec<((PathBuf, u64), Arc<Vec<u8>>)>;
static INFLATED: Mutex<InflateCache> = Mutex::new(Vec::new());

/// Inflated spans of indexed entries, least recently used first, within
/// [`SPAN_BUDGET`] bytes. Keyed by the index's path and the span's offset, and
/// process-wide for the same reason as [`INFLATED`].
static SPANS: Mutex<InflateCache> = Mutex::new(Vec::new());

fn cached(cache: &Mutex<InflateCache>, key: &(PathBuf, u64)) -> Option<Arc<Vec<u8>>> {
    let mut cache = oag_thread::lock(cache).expect("the inflate cache lock");
    let at = cache.iter().position(|(k, _)| k == key)?;
    let hit = cache.remove(at);
    let data = Arc::clone(&hit.1);
    cache.push(hit);
    Some(data)
}

fn remember(cache: &Mutex<InflateCache>, key: (PathBuf, u64), data: &Arc<Vec<u8>>, budget: usize) {
    let mut cache = oag_thread::lock(cache).expect("the inflate cache lock");
    cache.push((key, Arc::clone(data)));
    while cache.len() > 1 && cache.iter().map(|(_, d)| d.len()).sum::<usize>() > budget {
        cache.remove(0);
    }
}

fn bad(path: &Path, reason: impl Into<String>) -> Error {
    Error::Package {
        path: path.to_path_buf(),
        reason: reason.into(),
    }
}

fn refused(path: &Path, problem: Problem) -> Error {
    Error::Vpk {
        path: path.to_path_buf(),
        problem,
    }
}

fn le16(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}
fn le32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}
fn le64(b: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(at..at + 8)?.try_into().ok()?))
}

impl Member {
    fn open(path: &Path) -> Result<Self> {
        let mut file = mount::open(path).map_err(|e| Error::io(path, e))?;
        let len = mount::len(&file).map_err(|e| Error::io(path, e))?;
        let entries = read_central_directory(&mut file, len, path)?;
        Ok(Self {
            path: path.to_path_buf(),
            file,
            entries,
        })
    }

    fn read_at(&mut self, offset: u64, len: usize) -> Result<Vec<u8>> {
        let mut buf = vec![0u8; len];
        self.file
            .seek(SeekFrom::Start(offset))
            .and_then(|_| self.file.read_exact(&mut buf))
            .map_err(|e| Error::io(&self.path, e))?;
        Ok(buf)
    }

    /// A reader of its own over `len` bytes from `start`, for a long pass.
    fn stream(&self, start: u64, len: u64) -> std::io::Result<impl Read + use<>> {
        let mut file = mount::open(&self.path)?;
        file.seek(SeekFrom::Start(start))?;
        Ok(file.take(len))
    }

    /// Where an entry's bytes start: past its local header, whose name and extra
    /// lengths are not the central directory's to know.
    fn data_start(&mut self, entry: &ZipEntry) -> Result<u64> {
        let head = self.read_at(entry.local, 30)?;
        if le32(&head, 0) != Some(LOCAL) {
            return Err(bad(
                &self.path,
                format!("no local header for {}", entry.name),
            ));
        }
        let (name, extra) = (le16(&head, 26).unwrap_or(0), le16(&head, 28).unwrap_or(0));
        Ok(entry.local + 30 + u64::from(name) + u64::from(extra))
    }
}

fn read_central_directory(file: &mut ImageFile, len: u64, path: &Path) -> Result<Vec<ZipEntry>> {
    let tail_len = len.min(65_557);
    file.seek(SeekFrom::Start(len - tail_len))
        .map_err(|e| Error::io(path, e))?;
    let mut tail = vec![0u8; tail_len as usize];
    file.read_exact(&mut tail).map_err(|e| Error::io(path, e))?;
    let eocd = (0..tail.len().saturating_sub(21))
        .rev()
        .find(|&i| le32(&tail, i) == Some(EOCD))
        .ok_or_else(|| bad(path, "not a ZIP: no end-of-central-directory record"))?;
    let mut count = u64::from(le16(&tail, eocd + 10).unwrap_or(0));
    let mut size = u64::from(le32(&tail, eocd + 12).unwrap_or(0));
    let mut offset = u64::from(le32(&tail, eocd + 16).unwrap_or(0));

    if (count == 0xFFFF || size == 0xFFFF_FFFF || offset == 0xFFFF_FFFF) && eocd >= 20 {
        if le32(&tail, eocd - 20) != Some(EOCD64_LOCATOR) {
            return Err(bad(path, "ZIP64 record is missing its locator"));
        }
        let at = le64(&tail, eocd - 20 + 8).unwrap_or(0);
        file.seek(SeekFrom::Start(at))
            .map_err(|e| Error::io(path, e))?;
        let mut rec = [0u8; 56];
        file.read_exact(&mut rec).map_err(|e| Error::io(path, e))?;
        if le32(&rec, 0) != Some(EOCD64) {
            return Err(bad(path, "ZIP64 end-of-central-directory record not found"));
        }
        count = le64(&rec, 32).unwrap_or(0);
        size = le64(&rec, 40).unwrap_or(0);
        offset = le64(&rec, 48).unwrap_or(0);
    }
    if size > len || offset > len || count > 4_000_000 {
        return Err(bad(path, "central directory points outside the file"));
    }
    file.seek(SeekFrom::Start(offset))
        .map_err(|e| Error::io(path, e))?;
    let mut dir = vec![0u8; size as usize];
    file.read_exact(&mut dir).map_err(|e| Error::io(path, e))?;

    let mut entries = Vec::new();
    let mut at = 0usize;
    for _ in 0..count {
        if le32(&dir, at) != Some(CENTRAL) {
            return Err(bad(path, "central directory entry has no signature"));
        }
        let flags = le16(&dir, at + 8).unwrap_or(0);
        let method = le16(&dir, at + 10).unwrap_or(0);
        let crc = le32(&dir, at + 16).unwrap_or(0);
        let mut packed = u64::from(le32(&dir, at + 20).unwrap_or(0));
        let mut usize_ = u64::from(le32(&dir, at + 24).unwrap_or(0));
        let (n, x, c) = (
            usize::from(le16(&dir, at + 28).unwrap_or(0)),
            usize::from(le16(&dir, at + 30).unwrap_or(0)),
            usize::from(le16(&dir, at + 32).unwrap_or(0)),
        );
        let mut local = u64::from(le32(&dir, at + 42).unwrap_or(0));
        let name_bytes = dir
            .get(at + 46..at + 46 + n)
            .ok_or_else(|| bad(path, "entry name runs past the directory"))?;
        let name = String::from_utf8_lossy(name_bytes).replace('\\', "/");
        let extra = dir.get(at + 46 + n..at + 46 + n + x).unwrap_or(&[]);
        let mut e = 0usize;
        while e + 4 <= extra.len() {
            let (id, sz) = (
                le16(extra, e).unwrap_or(0),
                usize::from(le16(extra, e + 2).unwrap_or(0)),
            );
            if id == 1 {
                // ZIP64 carries, in this order, only the fields whose 32-bit
                // slot was `0xFFFFFFFF`.
                let (want_size, want_packed, want_local) = (
                    usize_ == 0xFFFF_FFFF,
                    packed == 0xFFFF_FFFF,
                    local == 0xFFFF_FFFF,
                );
                let mut p = e + 4;
                if want_size {
                    usize_ = le64(extra, p).unwrap_or(usize_);
                    p += 8;
                }
                if want_packed {
                    packed = le64(extra, p).unwrap_or(packed);
                    p += 8;
                }
                if want_local {
                    local = le64(extra, p).unwrap_or(local);
                }
            }
            e += 4 + sz;
        }
        at += 46 + n + x + c;
        if name.ends_with('/') {
            continue;
        }
        if flags & 1 != 0 {
            return Err(refused(path, Problem::Encrypted { entry: name }));
        }
        entries.push(ZipEntry {
            name,
            method,
            packed,
            size: usize_,
            local,
            crc,
        });
    }
    Ok(unwrapped(entries))
}

/// Entries a file manager adds to a zip and a game does not have.
fn is_junk(name: &str) -> bool {
    let base = name.rsplit('/').next().unwrap_or(name);
    name.starts_with("__MACOSX/")
        || base.eq_ignore_ascii_case(".DS_Store")
        || base.eq_ignore_ascii_case("Thumbs.db")
}

/// `entries` as a `.vpk` lists them: a file manager's extras dropped, and the one folder a zip made
/// from the game's own folder puts in front of everything stripped, so `sce_sys/param.sfo` is where
/// every reader looks. Only exactly one wrapping folder is stripped, and only when it leaves
/// `sce_sys/param.sfo` at the top (`docs/formats/vita-package.md`, "A zip from a file manager").
fn unwrapped(mut entries: Vec<ZipEntry>) -> Vec<ZipEntry> {
    entries.retain(|e| !is_junk(&e.name));
    let param = |e: &ZipEntry| e.name.eq_ignore_ascii_case("sce_sys/param.sfo");
    if entries.iter().any(param) {
        return entries;
    }
    let Some(top) = entries
        .first()
        .and_then(|e| e.name.split_once('/'))
        .map(|(top, _)| format!("{top}/"))
    else {
        return entries;
    };
    let wrapped = entries.iter().all(|e| e.name.starts_with(&top));
    let holds = entries
        .iter()
        .any(|e| e.name[top.len()..].eq_ignore_ascii_case("sce_sys/param.sfo"));
    if wrapped && holds {
        for entry in &mut entries {
            entry.name.drain(..top.len());
        }
    }
    entries
}

/// The `CATEGORY` of a `.vpk`'s `param.sfo`: `gd` for an application, `gp` for
/// a patch, `ac` for downloadable content. `None` if it cannot be read.
///
/// What the chooser uses to list one row per title: a patch or DLC `.vpk` is
/// opened with its base ([`VpkSet::open`]), never as a row of its own.
#[must_use]
pub fn category(path: &Path) -> Option<String> {
    let mut member = Member::open(path).ok()?;
    let entry = member
        .entries
        .iter()
        .find(|e| e.name.eq_ignore_ascii_case("sce_sys/param.sfo"))?
        .clone();
    let bytes = read_entry(&mut member, &entry, 0, 1 << 16).ok()?;
    crate::sfo::text_field(&bytes, "CATEGORY")
}

/// Whether `path` is a Vita package by what it is: a `.vpk`, or a plain `.zip` (a file manager's
/// `name.vpk.zip` included) holding a `sce_sys/param.sfo`.
#[must_use]
pub fn is_package(path: &Path) -> bool {
    let Some(ext) = path.extension() else {
        return false;
    };
    ext.eq_ignore_ascii_case("vpk")
        || (ext.eq_ignore_ascii_case("zip")
            && Member::open(path).is_ok_and(|member| {
                member
                    .entries
                    .iter()
                    .any(|e| e.name.eq_ignore_ascii_case("sce_sys/param.sfo"))
            }))
}

impl VpkSet {
    /// Opens `path` and every `.vpk` beside it with the same `TITLE_ID`.
    pub fn open(path: &Path) -> Result<Self> {
        Self::open_with(path, Options::default())
    }

    /// As [`Self::open`], with a stated unpack cache and limit.
    pub fn open_with(path: &Path, options: Options) -> Result<Self> {
        let mut first = Member::open(path)?;
        let title = title_of(&mut first);
        let mut members = vec![first];
        if let (Some(title), Some(dir)) = (title.as_deref(), path.parent()) {
            let mut siblings: Vec<PathBuf> = mount::files_in(dir)
                .into_iter()
                .filter(|p| {
                    p != path
                        && p.extension().is_some_and(|x| {
                            x.eq_ignore_ascii_case("vpk") || x.eq_ignore_ascii_case("zip")
                        })
                })
                .collect();
            siblings.sort();
            for sibling in siblings {
                let Ok(mut member) = Member::open(&sibling) else {
                    continue;
                };
                if title_of(&mut member).as_deref() == Some(title) {
                    members.push(member);
                }
            }
        }
        let mut files = Vec::new();
        let mut at = Vec::new();
        for (m, member) in members.iter().enumerate() {
            let stem = member
                .path
                .file_stem()
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
            for (e, entry) in member.entries.iter().enumerate() {
                files.push(PackageFile {
                    path: format!("{stem}/{}", entry.name),
                    size: entry.size,
                });
                at.push((m, e));
            }
        }
        Ok(Self {
            members,
            files,
            at,
            options,
            indexes: HashMap::new(),
        })
    }

    /// The seek index of an entry, if there is a whole one.
    fn indexed(&mut self, m: usize, e: usize) -> Result<Option<Indexed>> {
        if let Some(held) = self.indexes.get(&(m, e)) {
            return Ok(held.clone());
        }
        let entry = self.members[m].entries[e].clone();
        let found = store::slot(&self.options.cache, &self.members[m].path, &entry)
            .and_then(|slot| slot.open().map(|index| (slot, index)));
        let held = match found {
            Some((slot, index)) => Some(Indexed {
                slot,
                index,
                start: self.members[m].data_start(&entry)?,
            }),
            None => None,
        };
        self.indexes.insert((m, e), held.clone());
        Ok(held)
    }

    /// Reads through a seek index, span by span.
    fn read_indexed(
        &mut self,
        (m, e): (usize, usize),
        held: &Indexed,
        offset: u64,
        len: u64,
    ) -> Result<Vec<u8>> {
        let mut out = Vec::with_capacity(len as usize);
        let end = offset + len;
        let mut at = offset;
        while at < end {
            let span = held.index.span(held.index.span_at(at));
            let key = (held.slot.path.clone(), span.out);
            let data = match cached(&SPANS, &key) {
                Some(data) => data,
                None => {
                    let member = &mut self.members[m];
                    let packed = member.read_at(held.start + span.from, span.packed)?;
                    let data = match held.index.inflate(span, &packed) {
                        Ok(data) => Arc::new(data),
                        Err(why) => {
                            // Built again at the next start.
                            held.slot.forget();
                            self.indexes.remove(&(m, e));
                            let member = &self.members[m];
                            return Err(bad(
                                &member.path,
                                format!("{}: {why}", member.entries[e].name),
                            ));
                        }
                    };
                    remember(&SPANS, key, &data, SPAN_BUDGET);
                    data
                }
            };
            let from = (at - span.out) as usize;
            let to = data
                .len()
                .min(usize::try_from(end - span.out).unwrap_or(usize::MAX));
            out.extend_from_slice(&data[from..to]);
            at = span.out + to as u64;
        }
        Ok(out)
    }

    /// The deflated entries [`index_set`] indexes, as `(member, entry)`: none
    /// unless one is past the in-memory limit, then every one past the
    /// threshold.
    fn indexable(&self) -> Vec<(usize, usize)> {
        let deflated_past = |size: u64| {
            self.at.iter().copied().filter(move |&(m, e)| {
                let entry = &self.members[m].entries[e];
                entry.method == 8 && entry.size > size
            })
        };
        if deflated_past(self.options.limit).next().is_none() {
            return Vec::new();
        }
        deflated_past(self.options.threshold.min(self.options.limit)).collect()
    }

    /// The first `len` bytes of an entry, inflating no more than that.
    fn prefix(&mut self, m: usize, e: usize, len: usize) -> Result<Vec<u8>> {
        let entry = self.members[m].entries[e].clone();
        let member = &mut self.members[m];
        let len = len.min(usize::try_from(entry.size).unwrap_or(usize::MAX));
        let start = member.data_start(&entry)?;
        if entry.method == 0 {
            return member.read_at(start, len);
        }
        let packed = member.read_at(start, entry.packed.min(64 << 10) as usize)?;
        let mut out = vec![0u8; len];
        flate2::read::DeflateDecoder::new(&packed[..])
            .read_exact(&mut out)
            .map_err(|x| bad(&member.path, format!("{}: inflate failed: {x}", entry.name)))?;
        Ok(out)
    }
}

/// What [`check`] found readable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checked {
    /// The `TITLE_ID` of the file asked about, normalised.
    pub title_id: Option<String>,
    /// Inflated bytes [`index_set`] still has to pass over before the set is
    /// read at random.
    pub index: u64,
}

/// Reads enough of a `.vpk` set to say whether it can be mounted: the central
/// directories, `param.sfo` and the first bytes of every `.psarc`.
///
/// # Errors
///
/// [`Problem`] by kind.
pub fn check(path: &Path) -> std::result::Result<Checked, Problem> {
    check_with(path, Options::default())
}

/// As [`check`], with a stated index cache and sizes.
///
/// # Errors
///
/// As [`check`].
pub fn check_with(path: &Path, options: Options) -> std::result::Result<Checked, Problem> {
    let mut set = VpkSet::open_with(path, options).map_err(problem_of)?;
    for (m, e) in set.at.clone() {
        let entry = set.members[m].entries[e].clone();
        if !matches!(entry.method, 0 | 8) {
            return Err(Problem::Method {
                entry: entry.name,
                method: entry.method,
            });
        }
        if entry.name.to_ascii_lowercase().ends_with(".psarc")
            && entry.size >= 4
            && set.prefix(m, e, 4).map_err(problem_of)? != b"PSAR"
        {
            let pfs = set.members[m]
                .entries
                .iter()
                .any(|e| e.name.to_ascii_lowercase().starts_with("sce_pfs/"));
            return Err(if pfs {
                Problem::LockedFiles { entry: entry.name }
            } else {
                Problem::Damaged(format!("{} is not a game archive", entry.name))
            });
        }
    }
    store::sweep_unpacked(&set.options.cache);
    let mut index = 0;
    for (m, e) in set.indexable() {
        let (member, entry) = (&set.members[m], &set.members[m].entries[e]);
        if store::slot(&set.options.cache, &member.path, entry)
            .is_none_or(|slot| slot.open().is_none())
        {
            index += entry.size;
        }
    }
    let title_id = title_of(&mut set.members[0]);
    Ok(Checked { title_id, index })
}

/// Indexes the deflated entries of `path`'s set that need a seek index and have
/// none yet, checking each entry's size and CRC32 on the way, then drops what an
/// earlier version of those files left.
///
/// # Errors
///
/// [`IndexError`]; a partial index is removed.
pub fn index_set(path: &Path, watch: Watch<'_>) -> std::result::Result<(), IndexError> {
    index_set_with(path, Options::default(), watch)
}

/// As [`index_set`], with a stated index cache and sizes.
///
/// # Errors
///
/// As [`index_set`].
pub fn index_set_with(
    path: &Path,
    options: Options,
    watch: Watch<'_>,
) -> std::result::Result<(), IndexError> {
    let mut set =
        VpkSet::open_with(path, options).map_err(|e| IndexError::Damaged(e.to_string()))?;
    store::sweep_unpacked(&set.options.cache);
    let mut by_member: HashMap<usize, Vec<store::Slot>> = HashMap::new();
    for (m, e) in set.indexable() {
        let entry = set.members[m].entries[e].clone();
        let (cache, span) = (set.options.cache.clone(), set.options.span);
        let slot = store::slot(&cache, &set.members[m].path, &entry).ok_or_else(|| {
            IndexError::Io(format!("{} cannot be read", set.members[m].path.display()))
        })?;
        store::index_entry(&mut set.members[m], &entry, &slot, span, watch)?;
        by_member.entry(m).or_default().push(slot);
    }
    for slots in by_member.values() {
        store::forget_stale(slots);
    }
    Ok(())
}

/// The names `path`'s set keeps its seek indexes under, whether built or not:
/// what a browser's page saves them as.
#[must_use]
pub fn index_keys(path: &Path) -> Vec<String> {
    let Ok(set) = VpkSet::open(path) else {
        return Vec::new();
    };
    set.indexable()
        .into_iter()
        .filter_map(|(m, e)| {
            let member = &set.members[m];
            store::slot(&set.options.cache, &member.path, &member.entries[e])
        })
        .map(|slot| slot.path.to_string_lossy().into_owned())
        .collect()
}

fn problem_of(error: Error) -> Problem {
    match error {
        Error::Vpk { problem, .. } => problem,
        other => Problem::Damaged(other.to_string()),
    }
}

/// The `TITLE_ID` of a member's `sce_sys/param.sfo`, normalised.
fn title_of(member: &mut Member) -> Option<String> {
    let entry = member
        .entries
        .iter()
        .find(|e| e.name.eq_ignore_ascii_case("sce_sys/param.sfo"))?
        .clone();
    let bytes = read_entry(member, &entry, 0, 1 << 16).ok()?;
    crate::sfo::title_id(&bytes)
}

fn read_entry(member: &mut Member, entry: &ZipEntry, offset: u64, len: u64) -> Result<Vec<u8>> {
    if offset >= entry.size {
        return Ok(Vec::new());
    }
    let len = len.min(entry.size - offset);
    match entry.method {
        0 => {
            let start = member.data_start(entry)?;
            member.read_at(start + offset, usize::try_from(len).unwrap_or(usize::MAX))
        }
        8 => {
            if entry.size > INFLATE_LIMIT {
                return Err(refused(
                    &member.path,
                    Problem::NeedsIndex {
                        entry: entry.name.clone(),
                        bytes: entry.size,
                    },
                ));
            }
            let all = inflate(member, entry)?;
            Ok(all[offset as usize..(offset + len) as usize].to_vec())
        }
        method => Err(refused(
            &member.path,
            Problem::Method {
                entry: entry.name.clone(),
                method,
            },
        )),
    }
}

fn inflate(member: &mut Member, entry: &ZipEntry) -> Result<Vec<u8>> {
    let start = member.data_start(entry)?;
    let packed = member.read_at(start, entry.packed as usize)?;
    let want = entry.size as usize;
    let mut out = vec![0u8; want];
    let mut inflater = flate2::Decompress::new(false);
    let status = inflater
        .decompress(&packed, &mut out, flate2::FlushDecompress::Finish)
        .map_err(|e| bad(&member.path, format!("{}: inflate failed: {e}", entry.name)))?;
    let got = inflater.total_out() as usize;
    if status != flate2::Status::StreamEnd {
        return Err(bad(
            &member.path,
            format!(
                "{}: inflate did not end within {want} bytes (produced {got})",
                entry.name
            ),
        ));
    }
    if got != want {
        return Err(bad(
            &member.path,
            format!("{} inflated to {got} bytes, expected {want}", entry.name),
        ));
    }
    Ok(out)
}

impl PackageSource for VpkSet {
    fn files(&self) -> &[PackageFile] {
        &self.files
    }

    fn read(&mut self, index: usize, offset: u64, len: u64) -> Result<Vec<u8>> {
        let &(m, e) = self.at.get(index).ok_or_else(|| Error::NotFound {
            path: format!("package file #{index}"),
        })?;
        let entry = self.members[m].entries[e].clone();
        if entry.method == 8 {
            if offset >= entry.size {
                return Ok(Vec::new());
            }
            let len = len.min(entry.size - offset);
            if entry.size > self.options.threshold {
                if let Some(held) = self.indexed(m, e)? {
                    return self.read_indexed((m, e), &held, offset, len);
                }
                if entry.size > self.options.limit {
                    return Err(refused(
                        &self.members[m].path,
                        Problem::NeedsIndex {
                            entry: entry.name.clone(),
                            bytes: entry.size,
                        },
                    ));
                }
            }
            let key = (self.members[m].path.clone(), entry.local);
            let data = match cached(&INFLATED, &key) {
                Some(data) => data,
                None => {
                    // Inflated outside the lock: another reader of a different
                    // entry is not made to wait for this one.
                    let all = Arc::new(inflate(&mut self.members[m], &entry)?);
                    remember(&INFLATED, key, &all, CACHE_BUDGET);
                    all
                }
            };
            return Ok(data[offset as usize..(offset + len) as usize].to_vec());
        }
        read_entry(&mut self.members[m], &entry, offset, len)
    }
}

#[cfg(test)]
mod tests;
