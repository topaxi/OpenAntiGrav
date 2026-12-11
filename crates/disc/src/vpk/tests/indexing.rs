use super::super::index::{self, Backing, Index};
use super::super::store;
use super::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Words drawn from a small list: full of back-references into the window, and
/// compressed into blocks that end in the middle of bytes.
fn big() -> Vec<u8> {
    let mut data = b"PSAR".to_vec();
    let mut state = 0x2545_f491_u32;
    while data.len() < 1_500_000 {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        let word = (state % 4096) * 7919;
        data.extend(format!("{word:x} ").into_bytes());
    }
    data
}

fn set_of(dir: &Path, data: &[u8]) -> (PathBuf, Options) {
    let param = sfo("PCSF00007");
    let path = put(
        dir,
        "base.vpk",
        &zip(&[
            ("sce_sys/param.sfo", 0, &param, param.clone()),
            ("PSP2/data.psarc", 8, data, deflate(data)),
        ]),
    );
    let options = Options {
        cache: dir.join("cache"),
        threshold: 256,
        span: 100_000,
        limit: 1024,
    };
    (path, options)
}

fn build(path: &Path, options: &Options) -> std::result::Result<u64, IndexError> {
    let (done, cancel) = (AtomicU64::new(0), AtomicBool::new(false));
    index_set_with(
        path,
        options.clone(),
        Watch {
            done: &done,
            cancel: &cancel,
        },
    )?;
    Ok(done.load(Ordering::Relaxed))
}

fn files(cache: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(cache)
        .into_iter()
        .flatten()
        .flatten()
        .flat_map(|home| std::fs::read_dir(home.path()).unwrap().flatten())
        .map(|e| e.path())
        .collect()
}

fn the_index(cache: &Path) -> PathBuf {
    let all = files(cache);
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!(all[0].extension().unwrap(), "idx");
    all[0].clone()
}

fn owed(path: &Path, options: &Options) -> u64 {
    check_with(path, options.clone()).unwrap().index
}

fn read_at(path: &Path, options: &Options, offset: u64, len: u64) -> Result<Vec<u8>> {
    VpkSet::open_with(path, options.clone())?.read(1, offset, len)
}

/// An index of `data` held in memory, as the browser holds one.
fn in_memory(data: &[u8], span: u64) -> (Index, Vec<u8>) {
    let (bytes, packed, of) = index_bytes_of(data, span);
    let index = Index::open(Backing::Memory(Arc::new(bytes)), of).expect("a whole index");
    (index, packed)
}

fn index_bytes_of(data: &[u8], span: u64) -> (Vec<u8>, Vec<u8>, index::Of) {
    let packed = deflate(data);
    let mut sum = flate2::Crc::new();
    sum.update(data);
    let of = index::Of {
        size: data.len() as u64,
        packed: packed.len() as u64,
        crc: sum.sum(),
    };
    let (done, cancel) = (AtomicU64::new(0), AtomicBool::new(false));
    let watch = Watch {
        done: &done,
        cancel: &cancel,
    };
    let mut bytes = Vec::new();
    index::build(&packed[..], &mut bytes, of, span, watch, |e| {
        IndexError::Io(e.to_string())
    })
    .unwrap();
    (bytes, packed, of)
}

fn span_of(index: &Index, packed: &[u8], at: usize) -> std::result::Result<Vec<u8>, String> {
    let span = index.span(at);
    index.inflate(
        span,
        &packed[span.from as usize..span.from as usize + span.packed],
    )
}

#[test]
fn every_checkpoint_resumes_the_stream_it_was_taken_from() {
    let data = big();
    let (index, packed) = in_memory(&data, 50_000);
    assert!(index.len() > 5, "{} checkpoints", index.len());
    assert!(index.mid_byte_points() > 0, "no checkpoint needs priming");
    let mut whole = Vec::new();
    for at in 0..index.len() {
        whole.extend(span_of(&index, &packed, at).unwrap());
    }
    assert_eq!(whole, data);
}

#[test]
fn a_saved_index_with_damaged_windows_is_not_taken_back() {
    let (mut bytes, _, of) = index_bytes_of(&big(), 50_000);
    bytes[100] ^= 1;
    assert!(Index::open(Backing::Memory(Arc::new(bytes)), of).is_none());
}

#[test]
fn a_wrong_checkpoint_window_fails_the_read() {
    let data = big();
    let (mut index, packed) = in_memory(&data, 50_000);
    index.swap_window(3, 2);
    let error = span_of(&index, &packed, 3).unwrap_err();
    assert!(error.contains("do not match"), "{error}");
}

#[test]
fn an_oversize_deflated_entry_is_refused_until_it_is_indexed() {
    let dir = scratch("oversize");
    let data = big();
    let (path, options) = set_of(&dir, &data);
    let refused = read_at(&path, &options, 0, 64).unwrap_err();
    assert!(
        matches!(
            &refused,
            Error::Vpk {
                problem: Problem::NeedsIndex { .. },
                ..
            }
        ),
        "{refused}"
    );
    assert_eq!(owed(&path, &options), data.len() as u64);

    assert_eq!(build(&path, &options).unwrap(), data.len() as u64);
    assert_eq!(owed(&path, &options), 0);
    let index = std::fs::metadata(the_index(&options.cache)).unwrap().len();
    assert!(index < data.len() as u64 / 2, "the index is {index} bytes");
    assert_eq!(read_at(&path, &options, 0, 1 << 30).unwrap(), data);
    let mut set = VpkSet::open_with(&path, options.clone()).unwrap();
    let end = data.len() as u64;
    for (offset, len) in [
        (900_000, 64),
        (0, 1),
        (99_999, 100_003),
        (end - 7, 100),
        (end, 4),
    ] {
        let want = &data[offset as usize..(offset + len).min(end) as usize];
        assert_eq!(set.read(1, offset, len).unwrap(), want, "{offset}+{len}");
    }
}

#[test]
fn a_damaged_index_is_never_read_from_and_is_built_again() {
    for damage in ["windows", "table", "truncated"] {
        let dir = scratch(&format!("damaged-index-{damage}"));
        let data = big();
        let (path, options) = set_of(&dir, &data);
        build(&path, &options).unwrap();
        let held = the_index(&options.cache);
        let mut bytes = std::fs::read(&held).unwrap();
        match damage {
            "truncated" => bytes.truncate(1000),
            // The first record's span CRC, which only the table's own CRC
            // can tell is wrong before a read.
            "table" => {
                let foot = bytes.len() - 48;
                let table = u64::from_le_bytes(bytes[foot..foot + 8].try_into().unwrap());
                bytes[table as usize + 28] ^= 1;
            }
            // Past the magic: inside the first stored windows.
            _ => bytes[8..4000].iter_mut().for_each(|b| *b ^= 0x55),
        }
        std::fs::write(&held, bytes).unwrap();
        // Table damage shows before anything is read; a window only on the read.
        if damage != "windows" {
            assert_eq!(owed(&path, &options), data.len() as u64, "{damage}");
        }
        let read = read_at(&path, &options, 0, 1 << 30);
        assert!(read.is_err(), "{damage}: read through a bad index");
        assert_eq!(owed(&path, &options), data.len() as u64, "{damage}");
        build(&path, &options).unwrap();
        assert_eq!(read_at(&path, &options, 0, 1 << 30).unwrap(), data);
    }
}

#[test]
fn a_flipped_byte_in_the_vpk_under_the_same_time_fails_the_read() {
    let dir = scratch("flipped");
    let data = big();
    let (path, options) = set_of(&dir, &data);
    build(&path, &options).unwrap();
    let modified = std::fs::metadata(&path).unwrap().modified().unwrap();
    let mut bytes = std::fs::read(&path).unwrap();
    let at = bytes.len() / 2;
    bytes[at] ^= 0x40;
    std::fs::write(&path, bytes).unwrap();
    std::fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(modified)
        .unwrap();
    assert!(read_at(&path, &options, 0, 1 << 30).is_err());
}

#[test]
fn a_changed_vpk_is_indexed_again_and_drops_the_old_index() {
    let dir = scratch("changed");
    let data = big();
    let (path, options) = set_of(&dir, &data);
    build(&path, &options).unwrap();
    let old = the_index(&options.cache);
    let mut other = big();
    other.truncate(1_000_000);
    set_of(&dir, &other);
    assert_ne!(owed(&path, &options), 0);
    build(&path, &options).unwrap();
    assert!(!old.exists(), "the earlier index is still there");
    assert_eq!(read_at(&path, &options, 0, 1 << 30).unwrap(), other);
}

#[test]
fn a_stream_that_does_not_match_the_zip_is_refused_and_leaves_nothing() {
    for flipped in ["crc", "data"] {
        let dir = scratch(&format!("wrong-{flipped}"));
        let data = big();
        let (path, options) = set_of(&dir, &data);
        let mut bytes = std::fs::read(&path).unwrap();
        let eocd = bytes.len() - 22;
        let central = u32::from_le_bytes(bytes[eocd + 16..eocd + 20].try_into().unwrap()) as usize;
        if flipped == "crc" {
            // The second central record's CRC.
            let second = central + 46 + "sce_sys/param.sfo".len();
            bytes[second + 16] ^= 1;
        } else {
            bytes[central / 2] ^= 0x10;
        }
        std::fs::write(&path, bytes).unwrap();
        let error = build(&path, &options).unwrap_err();
        assert!(
            matches!(error, IndexError::Damaged(_)),
            "{flipped}: {error}"
        );
        assert_eq!(files(&options.cache), Vec::<PathBuf>::new(), "{flipped}");
    }
}

#[test]
fn only_entries_past_the_threshold_are_indexed() {
    let dir = scratch("threshold");
    let data = big();
    let small = data[..2000].to_vec();
    let param = sfo("PCSF00007");
    let path = put(
        &dir,
        "base.vpk",
        &zip(&[
            ("sce_sys/param.sfo", 0, &param, param.clone()),
            ("PSP2/data.psarc", 8, &data, deflate(&data)),
            ("PSP2/data1.psarc", 8, &small, deflate(&small)),
        ]),
    );
    let options = Options {
        cache: dir.join("cache"),
        threshold: 4000,
        span: 100_000,
        limit: 4000,
    };
    assert_eq!(owed(&path, &options), data.len() as u64);
    build(&path, &options).unwrap();
    the_index(&options.cache);
    let mut set = VpkSet::open_with(&path, options).unwrap();
    assert_eq!(set.read(2, 100, 50).unwrap(), small[100..150]);
}

/// A set whose deflated entries all fit in memory plays without a pass.
#[test]
fn a_set_with_nothing_past_the_limit_owes_no_pass() {
    let dir = scratch("fits");
    let (path, mut options) = set_of(&dir, &big());
    options.limit = INFLATE_LIMIT;
    assert_eq!(owed(&path, &options), 0);
    build(&path, &options).unwrap();
    assert_eq!(files(&options.cache), Vec::<PathBuf>::new());
    assert_eq!(read_at(&path, &options, 0, 1 << 30).unwrap(), big());
}

#[test]
fn what_an_earlier_build_unpacked_is_deleted_and_nothing_else() {
    let dir = scratch("sweep");
    let (path, options) = set_of(&dir, &big());
    let home = options.cache.join("0123456789abcdef");
    let other = options.cache.join("notes");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&other).unwrap();
    let old = [
        home.join("fedcba9876543210.bin"),
        home.join("fedcba9876543210.ok"),
        home.join("fedcba9876543210.part-77"),
    ];
    let kept = [
        home.join("keep.bin"),
        other.join("fedcba9876543210.bin"),
        options.cache.join("fedcba9876543210.bin"),
    ];
    for file in old.iter().chain(&kept) {
        std::fs::write(file, b"x").unwrap();
    }
    check_with(&path, options).unwrap();
    for file in &old {
        assert!(!file.exists(), "{}", file.display());
    }
    for file in &kept {
        assert!(file.exists(), "{}", file.display());
    }
}

struct Full;

impl std::io::Write for Full {
    fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
        Err(std::io::ErrorKind::StorageFull.into())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_full_disk_is_named() {
    let data = big();
    let packed = deflate(&data);
    let mut sum = flate2::Crc::new();
    sum.update(&data);
    let of = index::Of {
        size: data.len() as u64,
        packed: packed.len() as u64,
        crc: sum.sum(),
    };
    let (done, cancel) = (AtomicU64::new(0), AtomicBool::new(false));
    let watch = Watch {
        done: &done,
        cancel: &cancel,
    };
    let error = index::build(&packed[..], Full, of, SPAN, watch, |e| {
        store::write_error(e, Path::new("/cache"))
    })
    .unwrap_err();
    assert!(matches!(error, IndexError::NoSpace { .. }), "{error}");
}

#[test]
fn a_cancelled_pass_stops_and_leaves_nothing() {
    let dir = scratch("cancel");
    let (path, options) = set_of(&dir, &big());
    let (done, cancel) = (AtomicU64::new(0), AtomicBool::new(true));
    let error = index_set_with(
        &path,
        options.clone(),
        Watch {
            done: &done,
            cancel: &cancel,
        },
    )
    .unwrap_err();
    assert!(matches!(error, IndexError::Cancelled), "{error}");
    assert_eq!(files(&options.cache), Vec::<PathBuf>::new());
    assert_ne!(owed(&path, &options), 0);
}

#[test]
fn every_refusal_has_its_kind() {
    let dir = scratch("kinds");
    let param = sfo("PCSA00015");
    let options = || Options {
        cache: dir.join("cache"),
        threshold: INDEX_OVER,
        span: SPAN,
        limit: INFLATE_LIMIT,
    };
    let locked = vec![0x4b, 0x1b, 0xe9, 0xdd, 0xa5, 0x43, 0xc7, 0x14];
    let kind = |name: &str, entries: &[(&str, u16, &[u8], Vec<u8>)]| {
        let sub = dir.join(name);
        std::fs::create_dir_all(&sub).unwrap();
        check_with(&put(&sub, "a.vpk", &zip(entries)), options()).unwrap_err()
    };

    let pfs = kind(
        "pfs",
        &[
            ("sce_sys/param.sfo", 0, &param, param.clone()),
            ("sce_pfs/files.db", 0, b"db", b"db".to_vec()),
            ("PSP2/data.psarc", 0, &locked, locked.clone()),
        ],
    );
    assert!(matches!(pfs, Problem::LockedFiles { .. }), "{pfs}");

    let junk = kind("junk", &[("PSP2/data.psarc", 0, &locked, locked.clone())]);
    assert!(matches!(junk, Problem::Damaged(_)), "{junk}");

    let method = kind("method", &[("PSP2/data.psarc", 9, b"x", b"x".to_vec())]);
    assert!(
        matches!(method, Problem::Method { method: 9, .. }),
        "{method}"
    );

    let mut locked_zip = zip(&[("a.bin", 0, b"x", b"x".to_vec())]);
    let eocd = locked_zip.len() - 22;
    let central = u32::from_le_bytes(locked_zip[eocd + 16..eocd + 20].try_into().unwrap()) as usize;
    locked_zip[central + 8] |= 1;
    let path = put(&dir, "password.vpk", &locked_zip);
    let password = check_with(&path, options()).unwrap_err();
    assert!(matches!(password, Problem::Encrypted { .. }), "{password}");

    let short = put(
        &dir,
        "short.vpk",
        b"PK\x03\x04 cut off here, no directory at all",
    );
    let damaged = check_with(&short, options()).unwrap_err();
    assert!(matches!(damaged, Problem::Damaged(_)), "{damaged}");
}
