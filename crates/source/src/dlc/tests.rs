use super::*;

/// A one-entry WAD holding `text`, hand-authored to the layout in
/// `docs/formats/wad.md`. No shipped bytes appear in this repository; see
/// [ADR-0006](../../../docs/architecture/adr/0006-no-copyrighted-content.md).
fn tiny_wad(text: &[u8]) -> Vec<u8> {
    let offset: u32 = 64;
    let len = u32::try_from(text.len()).unwrap();
    let mut out = Vec::new();
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&oag_formats::wad::hash_name("only").to_le_bytes());
    out.extend_from_slice(&offset.to_le_bytes());
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(&len.to_le_bytes());
    out.resize(offset as usize, 0);
    out.extend_from_slice(text);
    out
}

/// A zip shaped like a download: an archive and a `PARAM.pbp`, both under a
/// title-id folder, plus `members` spelled however the caller wants.
fn zip_of(members: &[(&str, Vec<u8>)]) -> Vec<u8> {
    use std::io::Write as _;
    let mut buffer = std::io::Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut buffer);
        let options: zip::write::SimpleFileOptions =
            zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (name, bytes) in members {
            writer.start_file(*name, options).unwrap();
            writer.write_all(bytes).unwrap();
        }
        writer.finish().unwrap();
    }
    buffer.into_inner()
}

fn write_sample(dir: &std::path::Path, payload: &[u8]) -> std::path::PathBuf {
    let path = dir.join("Some Pack (Europe) (DLC).zip");
    let bytes = zip_of(&[
        ("UCES00465/PACK9.edat", tiny_wad(payload)),
        ("UCES00465/PARAM.pbp", b"\0PBP not a pack".to_vec()),
    ]);
    std::fs::write(&path, bytes).unwrap();
    path
}

/// A directory of this test's own, the same shape
/// [`crate::source`]'s tests use, so nothing here touches `data/cache`.
fn temp_dir(name: &str) -> oag_testdata::scratch::TempDir {
    oag_testdata::scratch::dir(&format!("dlc-cache-{name}"))
}

#[test]
fn the_title_id_folder_is_dropped_and_non_packs_are_skipped() {
    let dir = temp_dir("flatten");
    let zip = write_sample(&dir, &[1, 2, 3, 4]);
    let cache = dir.join("cache");

    let out = ensure_extracted(&zip, &cache).unwrap();

    assert_eq!(
        out,
        cache.join("Some Pack (Europe) (DLC)"),
        "the output directory is named for the zip, not for the title id inside it"
    );
    assert_eq!(
        std::fs::read(out.join("PACK9.edat")).unwrap(),
        tiny_wad(&[1, 2, 3, 4]),
        "the member arrives whole, header included"
    );
    assert!(
        !out.join("PARAM.pbp").exists(),
        "PARAM.pbp is PSN packaging, fails the header test, and nothing reads it"
    );
    assert!(
        !out.join("UCES00465").exists(),
        "the European title id must not survive into the cache: a pack is \
         region-independent here and a folder named after one region is \
         exactly the thing later code could come to depend on"
    );
}

/// The property that makes this a cache rather than an unpack step.
#[test]
fn a_second_extraction_rewrites_nothing() {
    let dir = temp_dir("idempotent");
    let zip = write_sample(&dir, &[7; 64]);
    let cache = dir.join("cache");

    let out = ensure_extracted(&zip, &cache).unwrap();
    let stamp = std::fs::metadata(out.join("PACK9.edat"))
        .unwrap()
        .modified()
        .unwrap();

    let again = ensure_extracted(&zip, &cache).unwrap();

    assert_eq!(out, again);
    assert_eq!(
        std::fs::metadata(again.join("PACK9.edat"))
            .unwrap()
            .modified()
            .unwrap(),
        stamp,
        "an already-extracted member must not be rewritten"
    );
}

/// A member left truncated by an interrupted run is the case the size
/// check exists for.
#[test]
fn a_truncated_member_is_written_again() {
    let dir = temp_dir("truncated");
    let zip = write_sample(&dir, &[9; 32]);
    let cache = dir.join("cache");

    let out = ensure_extracted(&zip, &cache).unwrap();
    std::fs::write(out.join("PACK9.edat"), [9; 8]).unwrap();

    ensure_extracted(&zip, &cache).unwrap();

    assert_eq!(
        std::fs::read(out.join("PACK9.edat")).unwrap(),
        tiny_wad(&[9; 32]),
        "a short file is a half-written one, and must be replaced"
    );
}

/// Two processes unpack into one cache at once (two games, or two tests): a
/// member another one holds open is replaced whole, never truncated and
/// rewritten under its reader.
#[cfg(unix)]
#[test]
fn a_reader_of_a_member_never_has_it_rewritten_under_it() {
    use std::io::Read as _;
    let dir = temp_dir("reader");
    let zip = write_sample(&dir, &[5; 64]);
    let cache = dir.join("cache");
    let out = ensure_extracted(&zip, &cache).unwrap();
    let target = out.join("PACK9.edat");
    // Another length than the zip's, so the next extraction writes it again.
    std::fs::write(&target, b"what the reader opened").unwrap();
    let mut reader = std::fs::File::open(&target).unwrap();

    ensure_extracted(&zip, &cache).unwrap();

    let mut seen = Vec::new();
    reader.read_to_end(&mut seen).unwrap();
    assert_eq!(
        seen, b"what the reader opened",
        "the open file is the one it was"
    );
    assert_eq!(std::fs::read(&target).unwrap(), tiny_wad(&[5; 64]));
    for folder in [&cache, &out] {
        let strays: Vec<_> = std::fs::read_dir(folder)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .filter(|name| name.to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(strays.is_empty(), "no staging file is left: {strays:?}");
    }
}

/// The promise `oag_assets::dlc` and ADR-0021 both make, kept on this side
/// of the boundary too: a repacked download whose members carry another
/// name, or no extension at all, still unpacks.
#[test]
fn a_member_is_extracted_on_its_header_rather_than_its_name() {
    let dir = temp_dir("renamed-member");
    let path = dir.join("Repacked.zip");
    std::fs::write(
        &path,
        zip_of(&[
            ("PACK9.wad", tiny_wad(b"renamed")),
            ("PACK9_UI1", tiny_wad(b"extensionless")),
            ("readme.txt", b"not an archive".to_vec()),
        ]),
    )
    .unwrap();

    let out = ensure_extracted(&path, &dir.join("cache")).unwrap();

    assert!(out.join("PACK9.wad").is_file());
    assert!(out.join("PACK9_UI1").is_file());
    assert!(
        !out.join("readme.txt").exists(),
        "the header is the test, and this has none"
    );
}

/// A zip with nothing to mount leaves no directory behind, which is how
/// [`super::packs`] tells "not a pack" from "a pack that failed".
#[test]
fn a_zip_holding_no_archive_creates_nothing() {
    let dir = temp_dir("no-archive");
    let path = dir.join("Holiday Photos.zip");
    std::fs::write(&path, zip_of(&[("beach.jpg", b"not an archive".to_vec())])).unwrap();

    let out = ensure_extracted(&path, &dir.join("cache")).unwrap();

    assert!(!out.exists(), "no members, so no directory");
}

/// An encrypted-looking `pi.wad`: no WAD header, as Pure's ciphertext has none.
fn encrypted_looking() -> Vec<u8> {
    (0..4096u32)
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8 | 0x80)
        .collect()
}

fn pure_zip(dir: &std::path::Path, name: &str, pi_wad: Vec<u8>) -> std::path::PathBuf {
    let path = dir.join(name);
    std::fs::write(
        &path,
        zip_of(&[
            ("UCES00001DTESTPACK/PARAM.sfo", b"\0PSF".to_vec()),
            ("UCES00001DTESTPACK/pi.wad", pi_wad),
        ]),
    )
    .unwrap();
    path
}

#[test]
fn an_encrypted_pure_pack_is_skipped_and_named() {
    let dir = temp_dir("pure-encrypted");
    pure_zip(&dir, "A Pure Pack.zip", encrypted_looking());
    pure_zip(&dir, "Another Pure Pack.zip", encrypted_looking());
    std::fs::write(
        dir.join("photos.zip"),
        zip_of(&[("a/holiday.jpg", vec![0xff; 64])]),
    )
    .unwrap();

    let scan = packs_from_defaults(&[dir.to_path_buf()], &dir.join("cache"));

    assert_eq!(
        scan.encrypted,
        ["A Pure Pack.zip", "Another Pure Pack.zip"],
        "both encrypted packs named by zip, the photos zip not flagged"
    );
    assert!(
        scan.pure.is_empty() && scan.pulse.is_empty(),
        "nothing mounts"
    );
    assert!(
        scan.problems
            .iter()
            .all(|p| p.contains("photos.zip") && !p.contains("Pure")),
        "an encrypted zip is not also a 'no WAD archive' problem: {:?}",
        scan.problems
    );
    assert!(
        !dir.join("cache").join("A Pure Pack").exists(),
        "nothing extracted"
    );
}

#[test]
fn a_zip_is_reported_once_per_process() {
    assert!(first_sighting("once-only.zip"));
    assert!(!first_sighting("once-only.zip"));
    assert!(first_sighting("another-once-only.zip"));
}

/// The cache folder is named after the zip, so it can hold what a decrypted zip of the same
/// name left there: an encrypted zip must not mount it.
#[test]
fn an_encrypted_zip_does_not_mount_what_a_decrypted_one_left_in_the_cache() {
    let dir = temp_dir("pure-swapped");
    let cache = dir.join("cache");
    let zips = dir.join("dlc");
    std::fs::create_dir_all(&zips).expect("a directory");
    pure_zip(&zips, "A Pure Pack.zip", tiny_wad(b"pack"));
    let before = packs_from_defaults(std::slice::from_ref(&zips), &cache);
    assert_eq!((before.pure.len(), before.encrypted.len()), (1, 0));

    pure_zip(&zips, "A Pure Pack.zip", encrypted_looking());
    let after = packs_from_defaults(std::slice::from_ref(&zips), &cache);
    assert_eq!((after.pure.len(), after.encrypted.len()), (0, 1));
}

#[test]
fn the_encrypted_warning_text_is_exact() {
    assert_eq!(
        encrypted_pack_warning("A Pure Pack.zip"),
        "A Pure Pack.zip: This Pure DLC pack is encrypted. OpenAntiGrav needs a decrypted pack from your own copy."
    );
}

#[test]
fn a_plain_pure_pack_mounts_for_pure_and_not_for_pulse() {
    let dir = temp_dir("pure-plain");
    pure_zip(&dir, "A Pure Pack.zip", tiny_wad(b"<Screen name=\"Top\"/>"));
    let pulse_zip = write_sample(&dir, &[1, 2, 3, 4]);
    let loose = dir.join("loose");
    std::fs::create_dir_all(&loose).unwrap();
    std::fs::write(loose.join("PI.WAD"), tiny_wad(b"<Screen name=\"Top\"/>")).unwrap();
    assert!(pulse_zip.is_file());

    let scan = packs_from_defaults(&[dir.to_path_buf()], &dir.join("cache"));

    assert!(scan.encrypted.is_empty());
    assert_eq!(
        scan.pure.len(),
        2,
        "the zipped pack and the loose directory"
    );
    assert!(scan.pure.iter().all(is_pure_pack));
    assert_eq!(scan.pulse.len(), 1, "only the Pulse zip");
    assert!(
        !scan.pulse.iter().any(is_pure_pack),
        "a Pure pack never mounts behind Pulse"
    );
    assert!(
        scan.pulse[0].archives[0].label().ends_with("PACK9.edat"),
        "{}",
        scan.pulse[0].archives[0].label()
    );
}

#[test]
fn a_zip_is_recognised_by_its_magic_and_a_plain_file_is_not() {
    let dir = temp_dir("magic");
    let zip = write_sample(&dir, &[0; 4]);
    assert!(is_zip(&zip));

    let plain = dir.join("PACK9.edat");
    std::fs::write(&plain, [1u8, 0, 0, 0]).unwrap();
    assert!(!is_zip(&plain));

    assert!(
        !is_zip(&dir.join("absent.zip")),
        "a path that does not exist is not a zip, and asking must not fail"
    );
}

struct Capture(Mutex<Vec<(log::Level, String)>>);

impl log::Log for Capture {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }
    fn log(&self, record: &log::Record) {
        self.0
            .lock()
            .unwrap()
            .push((record.level(), record.args().to_string()));
    }
    fn flush(&self) {}
}

/// One `warn` line per zip, however many times the scan re-runs in one start.
#[test]
fn an_encrypted_zip_logs_one_warning_across_repeated_scans() {
    static CAPTURE: Capture = Capture(Mutex::new(Vec::new()));
    log::set_logger(&CAPTURE).unwrap();
    log::set_max_level(log::LevelFilter::Trace);

    let dir = temp_dir("pure-encrypted-log");
    pure_zip(&dir, "A Pure Pack.zip", encrypted_looking());
    for _ in 0..3 {
        let _scan = packs_from_defaults(&[dir.to_path_buf()], &dir.join("cache"));
    }

    let lines = CAPTURE.0.lock().unwrap();
    assert_eq!(
        *lines,
        [(log::Level::Warn, encrypted_pack_warning("A Pure Pack.zip"))]
    );
}

#[test]
fn a_zip_is_probed_by_what_its_members_are_and_nothing_is_written() {
    let dir = temp_dir("probe");
    let pulse = write_sample(&dir, &[1, 2, 3, 4]);
    let pure = pure_zip(&dir, "Pure.zip", tiny_wad(b"pure"));
    let encrypted = pure_zip(&dir, "Encrypted.zip", encrypted_looking());
    let photos = dir.join("Photos.zip");
    std::fs::write(&photos, zip_of(&[("a/b.jpg", vec![0xff, 0xd8, 0xff])])).unwrap();
    let renamed = dir.join("pack.bin");
    std::fs::copy(&pulse, &renamed).unwrap();
    assert_eq!(probe(&pulse), Some(Content::Pulse));
    assert_eq!(probe(&pure), Some(Content::Pure));
    assert_eq!(probe(&encrypted), Some(Content::PureEncrypted));
    assert_eq!(
        probe(&photos),
        None,
        "a zip that holds no archive is no pack"
    );
    assert_eq!(
        probe(&renamed),
        Some(Content::Pulse),
        "the name does not decide"
    );
    assert_eq!(probe(&dir.join("missing.zip")), None);
    let seen = std::fs::read_dir(&*dir).unwrap().count();
    assert_eq!(seen, 5, "probing made nothing");
}

#[test]
fn a_scan_does_not_unpack_a_zip_an_add_is_still_staging() {
    let dir = temp_dir("hidden-staging");
    let staging = dir.join(oag_install_staging());
    std::fs::create_dir_all(&staging).unwrap();
    write_sample(&staging, &[9]);
    let cache = dir.join("cache");
    let scan = scan(&[dir.to_path_buf()], &cache);
    assert!(scan.pulse.is_empty(), "a staged file is not a pack yet");
    assert!(scan.problems.is_empty(), "{:?}", scan.problems);
    assert!(!cache.exists(), "nothing was extracted");
}

fn oag_install_staging() -> &'static str {
    ".oag-adding"
}
