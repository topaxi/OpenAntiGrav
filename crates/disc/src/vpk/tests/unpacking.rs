use super::*;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

fn big() -> Vec<u8> {
    let mut data = b"PSAR".to_vec();
    data.extend((0..300_000u32).map(|i| (i * 13 % 251) as u8));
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
        limit: 1024,
        spill: 256,
    };
    (path, options)
}

fn unpack(path: &Path, options: &Options) -> std::result::Result<u64, UnpackError> {
    let (done, cancel) = (AtomicU64::new(0), AtomicBool::new(false));
    unpack_set_with(
        path,
        options.clone(),
        Watch {
            done: &done,
            cancel: &cancel,
        },
    )?;
    Ok(done.load(Ordering::Relaxed))
}

fn the_copy(cache: &Path) -> PathBuf {
    std::fs::read_dir(cache)
        .unwrap()
        .flatten()
        .flat_map(|home| std::fs::read_dir(home.path()).unwrap().flatten())
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|x| x == "bin"))
        .expect("one unpacked copy")
}

fn read_all(path: &Path, options: &Options) -> Result<Vec<u8>> {
    VpkSet::open_with(path, options.clone())?.read(1, 0, 1 << 30)
}

#[test]
fn an_oversize_deflated_entry_is_refused_until_it_is_unpacked() {
    let dir = scratch("oversize");
    let data = big();
    let (path, options) = set_of(&dir, &data);
    let refused = read_all(&path, &options).unwrap_err();
    assert!(
        matches!(
            &refused,
            Error::Vpk {
                problem: Problem::NeedsUnpack { .. },
                ..
            }
        ),
        "{refused}"
    );
    assert_eq!(
        check_with(&path, options.clone()).unwrap().unpack,
        data.len() as u64
    );

    assert_eq!(unpack(&path, &options).unwrap(), data.len() as u64);
    assert_eq!(check_with(&path, options.clone()).unwrap().unpack, 0);
    assert_eq!(read_all(&path, &options).unwrap(), data);
    let mut set = VpkSet::open_with(&path, options.clone()).unwrap();
    assert_eq!(set.read(1, 200_000, 64).unwrap(), data[200_000..200_064]);
}

#[test]
fn a_damaged_copy_is_unpacked_again_and_never_read() {
    let dir = scratch("damaged-copy");
    let data = big();
    let (path, options) = set_of(&dir, &data);
    unpack(&path, &options).unwrap();
    let copy = the_copy(&options.cache);

    for damage in ["same size", "truncated"] {
        let mut bytes = std::fs::read(&copy).unwrap();
        if damage == "truncated" {
            bytes.truncate(1000);
        } else {
            bytes[5000] ^= 0xff;
        }
        // A later mtime than the one the stamp names, whatever the clock's grain.
        std::fs::write(&copy, bytes).unwrap();
        std::fs::File::options()
            .write(true)
            .open(&copy)
            .unwrap()
            .set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(5))
            .unwrap();
        assert!(
            read_all(&path, &options).is_err(),
            "{damage}: read a bad copy"
        );
        assert_ne!(
            check_with(&path, options.clone()).unwrap().unpack,
            0,
            "{damage}"
        );
        unpack(&path, &options).unwrap();
        assert_eq!(read_all(&path, &options).unwrap(), data, "{damage}");
    }
}

#[test]
fn a_changed_vpk_unpacks_again_and_drops_the_old_copy() {
    let dir = scratch("changed");
    let data = big();
    let (path, options) = set_of(&dir, &data);
    unpack(&path, &options).unwrap();
    let old = the_copy(&options.cache);
    let mut other = big();
    other.truncate(200_000);
    set_of(&dir, &other);
    assert_ne!(check_with(&path, options.clone()).unwrap().unpack, 0);
    unpack(&path, &options).unwrap();
    assert!(!old.exists(), "the earlier copy is still there");
    assert_eq!(read_all(&path, &options).unwrap(), other);
}

#[test]
fn a_stream_that_does_not_match_the_zip_is_refused_and_leaves_nothing() {
    let dir = scratch("wrong-crc");
    let data = big();
    let (path, options) = set_of(&dir, &data);
    let mut bytes = std::fs::read(&path).unwrap();
    let eocd = bytes.len() - 22;
    let central = u32::from_le_bytes(bytes[eocd + 16..eocd + 20].try_into().unwrap()) as usize;
    // The second central record's CRC.
    let second = central + 46 + "sce_sys/param.sfo".len();
    bytes[second + 16] ^= 1;
    std::fs::write(&path, bytes).unwrap();
    let error = unpack(&path, &options).unwrap_err();
    assert!(matches!(error, UnpackError::Damaged(_)), "{error}");
    let left: usize = std::fs::read_dir(&options.cache)
        .unwrap()
        .flatten()
        .map(|home| std::fs::read_dir(home.path()).unwrap().count())
        .sum();
    assert_eq!(left, 0, "a partial copy was kept");
}

/// A set that must be unpacked anyway writes its other large archives out too;
/// a set that need not be keeps inflating them in memory.
#[test]
fn only_a_set_that_must_be_unpacked_spills_its_other_archives() {
    let dir = scratch("spill");
    let data = big();
    let patch = data[..2000].to_vec();
    let param = sfo("PCSF00007");
    let path = put(
        &dir,
        "base.vpk",
        &zip(&[
            ("sce_sys/param.sfo", 0, &param, param.clone()),
            ("PSP2/data.psarc", 8, &data, deflate(&data)),
            ("PSP2/data1.psarc", 8, &patch, deflate(&patch)),
        ]),
    );
    let options = |limit| Options {
        cache: dir.join("cache"),
        limit,
        spill: 1000,
    };
    let owed = check_with(&path, options(10_000)).unwrap().unpack;
    assert_eq!(owed, (data.len() + patch.len()) as u64);
    assert_eq!(check_with(&path, options(1 << 30)).unwrap().unpack, 0);

    unpack(&path, &options(10_000)).unwrap();
    let copies = std::fs::read_dir(dir.join("cache"))
        .unwrap()
        .flatten()
        .flat_map(|home| std::fs::read_dir(home.path()).unwrap().flatten())
        .filter(|e| e.path().extension().is_some_and(|x| x == "bin"))
        .count();
    assert_eq!(copies, 2);
    let mut set = VpkSet::open_with(&path, options(10_000)).unwrap();
    assert_eq!(set.read(2, 100, 50).unwrap(), patch[100..150]);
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
    let entry = ZipEntry {
        name: "PSP2/data.psarc".to_string(),
        method: 8,
        packed: packed.len() as u64,
        size: data.len() as u64,
        local: 0,
        crc: sum.sum(),
    };
    let (done, cancel) = (AtomicU64::new(0), AtomicBool::new(false));
    let error = unpack::inflate_into(
        &packed[..],
        &mut Full,
        &entry,
        Path::new("/cache"),
        Watch {
            done: &done,
            cancel: &cancel,
        },
    )
    .unwrap_err();
    assert!(
        matches!(error, UnpackError::NoSpace { needed, .. } if needed == data.len() as u64),
        "{error}"
    );
}

#[test]
fn a_cancelled_unpack_stops_and_leaves_nothing() {
    let dir = scratch("cancel");
    let (path, options) = set_of(&dir, &big());
    let (done, cancel) = (AtomicU64::new(0), AtomicBool::new(true));
    let error = unpack_set_with(
        &path,
        options.clone(),
        Watch {
            done: &done,
            cancel: &cancel,
        },
    )
    .unwrap_err();
    assert!(matches!(error, UnpackError::Cancelled), "{error}");
    assert_ne!(check_with(&path, options).unwrap().unpack, 0);
}

#[test]
fn every_refusal_has_its_kind() {
    let dir = scratch("kinds");
    let param = sfo("PCSA00015");
    let options = || Options {
        cache: dir.join("cache"),
        limit: INFLATE_LIMIT,
        spill: SPILL_LIMIT,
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
