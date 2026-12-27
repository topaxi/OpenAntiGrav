use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::*;

fn path(name: &str) -> PathBuf {
    Path::new(VIRTUAL_ROOT).join("test").join(name)
}

#[test]
fn a_registered_source_opens_seeks_and_is_listed() {
    let at = path("opens/game.iso");
    register(&at, Arc::new(b"0123456789".to_vec()));
    assert!(is_file(&at));
    assert_eq!(identity(&at), Some((10, 0)));
    assert_eq!(canonical(&at), at);
    let folder = at.parent().unwrap();
    assert_eq!(files_in(folder), vec![at.clone()]);
    assert!(virtual_folders().iter().any(|f| f == folder));

    let mut file = open(&at).unwrap();
    assert_eq!(len(&file).unwrap(), 10);
    file.seek(SeekFrom::Start(4)).unwrap();
    let mut two = [0; 2];
    file.read_exact(&mut two).unwrap();
    assert_eq!(&two, b"45");

    unregister(&at);
    assert!(!is_file(&at));
    assert_eq!(identity(&at), None);
    assert_eq!(open(&at).unwrap_err().kind(), std::io::ErrorKind::NotFound);
}

#[test]
fn a_real_file_is_still_a_file() {
    let scratch = oag_testdata::scratch::dir("mount");
    let at = scratch.path().join("game.iso");
    std::fs::write(&at, b"abc").unwrap();
    assert!(is_file(&at));
    assert!(matches!(open(&at).unwrap(), ImageFile::File(_)));
    assert_eq!(identity(&at).map(|i| i.0), Some(3));
    assert_eq!(files_in(scratch.path()), vec![at]);
}

/// Several readers of one descriptor read at their own offsets: nothing moves
/// a shared cursor.
#[cfg(unix)]
#[test]
fn readers_of_one_descriptor_do_not_share_a_cursor() {
    let scratch = oag_testdata::scratch::dir("mount-fd");
    let file = scratch.path().join("big");
    let bytes: Vec<u8> = (0..1u32 << 20).map(|i| (i * 7 % 251) as u8).collect();
    std::fs::write(&file, &bytes).unwrap();
    let at = path("fd/big");
    register(&at, Arc::new(std::fs::File::open(&file).unwrap()));
    std::thread::scope(|scope| {
        for start in [0usize, 111_111, 500_000, 900_000] {
            let (at, bytes) = (&at, &bytes);
            scope.spawn(move || {
                let mut reader = open(at).unwrap();
                reader.seek(SeekFrom::Start(start as u64)).unwrap();
                let mut chunk = [0; 4096];
                for k in 0..20 {
                    reader.read_exact(&mut chunk).unwrap();
                    let from = start + k * chunk.len();
                    assert_eq!(chunk[..], bytes[from..from + chunk.len()]);
                }
            });
        }
    });
    unregister(&at);
}

#[cfg(unix)]
#[test]
fn a_deferred_source_opens_on_its_first_read_and_again_after_a_failure() {
    use std::sync::atomic::{AtomicU32, Ordering};
    let scratch = oag_testdata::scratch::dir("mount-deferred");
    let file = scratch.path().join("game");
    std::fs::write(&file, b"abcdef").unwrap();
    let asked = Arc::new(AtomicU32::new(0));
    let (count, from) = (Arc::clone(&asked), file.clone());
    let at = path("deferred/game.iso");
    register(
        &at,
        Arc::new(Deferred::new(6, 9, move || {
            if count.fetch_add(1, Ordering::SeqCst) == 0 {
                return Err(std::io::Error::other("the provider is gone"));
            }
            std::fs::File::open(&from)
        })),
    );
    assert!(is_file(&at));
    assert_eq!(identity(&at), Some((6, 9)));
    assert_eq!(asked.load(Ordering::SeqCst), 0);
    let mut two = [0; 2];
    assert!(open(&at).unwrap().read_exact(&mut two).is_err());
    open(&at).unwrap().read_exact(&mut two).unwrap();
    assert_eq!(&two, b"ab");
    open(&at).unwrap().read_exact(&mut two).unwrap();
    assert_eq!(asked.load(Ordering::SeqCst), 2);
    unregister(&at);
}
