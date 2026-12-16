use std::io::{Cursor, Write};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use super::*;

const HEADER: &str = "toml-schema = { location = \"https://openantigrav.pages.dev/mods/schemas/v1/mod.tosd\", version = \"1.0.0\" }\n";

fn manifest(license: &str) -> String {
    let license = if license.is_empty() {
        String::new()
    } else {
        format!("license = \"{license}\"\n")
    };
    format!(
        "{HEADER}[mod]\nid = \"a.b\"\nname = \"Ab\"\nversion = \"1.0.0\"\nauthors = [\"t\"]\ndescription = \"t\"\n{license}"
    )
}

fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (name, bytes) in files {
        writer.start_file(*name, options).unwrap();
        writer.write_all(bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

/// The same package with every copy of `from` in its headers rewritten to `to`, which is as
/// long: what a zip writer refuses to make.
fn renamed(mut bytes: Vec<u8>, from: &str, to: &str) -> Vec<u8> {
    assert_eq!(from.len(), to.len());
    let mut hits = 0;
    for at in 0..=bytes.len() - from.len() {
        if &bytes[at..at + from.len()] == from.as_bytes() {
            bytes[at..at + from.len()].copy_from_slice(to.as_bytes());
            hits += 1;
        }
    }
    assert!(hits >= 2, "a local header and the central directory");
    bytes
}

fn with(name: &str, bytes: &[u8]) -> Vec<u8> {
    zip_of(&[(MANIFEST, manifest("MIT").as_bytes()), (name, bytes)])
}

#[test]
fn a_good_package_is_accepted() {
    vet(&with("fallback/t/a.xml", b"<a/>"), Limits::LAN).unwrap();
}

#[test]
fn a_name_that_leaves_the_mod_is_refused() {
    for name in [
        "../up",
        "fallback/../../up",
        "/etc/passwd",
        "c:/windows",
        "a\\..\\b",
        "a//b",
        "./a",
        "dot.",
    ] {
        let why = vet(&with(name, b"x"), Limits::LAN).expect_err(name);
        assert!(matches!(why, Refused::Name(_)), "{name}: {why}");
    }
}

#[test]
fn a_link_is_refused() {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    writer.start_file(MANIFEST, options).unwrap();
    writer.write_all(manifest("MIT").as_bytes()).unwrap();
    writer
        .add_symlink("fallback/t/a", "/etc/passwd", options)
        .unwrap();
    let bytes = writer.finish().unwrap().into_inner();
    let why = vet(&bytes, Limits::LAN).expect_err("a link");
    assert!(matches!(why, Refused::Link(_)), "{why}");
}

#[test]
fn a_name_given_twice_is_refused_whether_or_not_its_case_differs() {
    let two = zip_of(&[
        (MANIFEST, manifest("MIT").as_bytes()),
        ("fallback/t/aa", b"1"),
        ("fallback/t/bb", b"2"),
    ]);
    let same = renamed(two.clone(), "fallback/t/bb", "fallback/t/aa");
    let why = vet(&same, Limits::LAN).expect_err("twice");
    assert!(matches!(why, Refused::Duplicate(_)), "{why}");
    let case = renamed(two, "fallback/t/bb", "fallback/t/AA");
    let why = vet(&case, Limits::LAN).expect_err("by case");
    assert!(matches!(why, Refused::Duplicate(_)), "{why}");
}

/// `bytes` with every header's declaration of `size` rewritten to `claim`: the local header
/// and the central directory.
fn claiming(mut bytes: Vec<u8>, size: u32, claim: u32) -> Vec<u8> {
    let mut hits = 0;
    for at in 0..bytes.len() - 4 {
        if bytes[at..at + 4] == size.to_le_bytes() {
            bytes[at..at + 4].copy_from_slice(&claim.to_le_bytes());
            hits += 1;
        }
    }
    assert!(hits >= 1);
    bytes
}

#[test]
fn an_entry_that_is_not_the_size_it_declares_is_refused() {
    let bytes = with("fallback/t/a", &[7u8; 4096]);
    let why = vet(&claiming(bytes.clone(), 4096, 16), Limits::LAN).expect_err("too small");
    assert!(
        matches!(why, Refused::Size(_) | Refused::Unreadable(_)),
        "{why}"
    );
    // Nothing else catches a size claimed too large: the bytes and their checksum are whole.
    let why = vet(&claiming(bytes, 4096, 5000), Limits::LAN).expect_err("too large");
    assert!(matches!(why, Refused::Size(_)), "{why}");
}

#[test]
fn a_bomb_is_refused_by_ratio_by_total_by_one_file_and_by_count() {
    let zeros = vec![0u8; 5 << 20];
    let bomb = with("fallback/t/zeros", &zeros);
    assert!(bomb.len() < 64 << 10, "{}", bomb.len());
    let why = vet(&bomb, Limits::LAN).expect_err("the ratio");
    assert!(
        matches!(why, Refused::TooLarge("the unpacked files")),
        "{why}"
    );
    let small = Limits {
        unpacked: 10,
        ..Limits::LAN
    };
    let why = vet(&with("fallback/t/a", b"0123456789"), small).expect_err("the total");
    assert!(
        matches!(why, Refused::TooLarge("the unpacked files")),
        "{why}"
    );
    let small = Limits {
        entry: 200,
        ..Limits::LAN
    };
    let why = vet(&with("fallback/t/a", &[1; 201]), small).expect_err("one file");
    assert!(matches!(why, Refused::TooLarge("one file")), "{why}");
    let small = Limits {
        entries: 1,
        ..Limits::LAN
    };
    let why = vet(&with("fallback/t/a", b"x"), small).expect_err("the count");
    assert!(matches!(why, Refused::TooLarge("the entry count")), "{why}");
    let small = Limits {
        package: 8,
        ..Limits::LAN
    };
    let why = vet(&with("fallback/t/a", b"x"), small).expect_err("the file");
    assert!(matches!(why, Refused::TooLarge("the file")), "{why}");
}

#[test]
fn a_package_with_no_manifest_at_its_root_is_refused() {
    let why = vet(
        &zip_of(&[("inner/oag-mod.toml", manifest("MIT").as_bytes())]),
        Limits::LAN,
    )
    .expect_err("wrapped");
    assert!(matches!(why, Refused::NotAMod(_)), "{why}");
}

#[test]
fn only_a_licence_that_allows_a_copy_is_redistributable() {
    for yes in [
        "MIT",
        "MIT OR Apache-2.0",
        "CC-BY-4.0",
        "CC0-1.0",
        "Apache-2.0 WITH LLVM-exception",
        "(MIT OR GPL-3.0-only) AND BSD-3-Clause",
        "GPL-3.0-only OR MIT",
    ] {
        assert!(redistributable(&License::Spdx(yes.into())), "{yes}");
    }
    for no in [
        "GPL-3.0-only",
        "MIT AND GPL-2.0+",
        "LicenseRef-mine",
        "Proprietary",
        "MIT OR",
        "( MIT",
        "MIT MIT",
    ] {
        assert!(!redistributable(&License::Spdx(no.into())), "{no}");
    }
    assert!(!redistributable(&License::None));
    assert!(!redistributable(&License::File("LICENSE".into())));
}

fn folder(label: &str, license: &str) -> oag_testdata::scratch::TempDir {
    let dir = oag_testdata::scratch::dir(&format!("mod-share-{label}"));
    std::fs::write(dir.join(MANIFEST), manifest(license)).unwrap();
    std::fs::create_dir_all(dir.join("fallback/t")).unwrap();
    std::fs::write(dir.join("fallback/t/a.xml"), "<a/>").unwrap();
    dir
}

#[test]
fn a_package_leaves_an_authors_working_files_behind() {
    let dir = folder("working", "MIT");
    for name in [
        "target/debug/big",
        "guest/src/lib.rs",
        ".git/config",
        ".env",
    ] {
        std::fs::create_dir_all(dir.join(name).parent().unwrap()).unwrap();
        std::fs::write(dir.join(name), "x").unwrap();
    }
    let module = Mod::open(&dir).unwrap();
    let bytes = package(&module, Limits::LAN).unwrap();
    let got = open_vetted("got", bytes.into(), Limits::LAN).unwrap();
    assert_eq!(got.names(), ["fallback/t/a.xml", MANIFEST]);
}

#[cfg(unix)]
#[test]
fn a_mod_holding_a_link_is_not_packed() {
    let outside = oag_testdata::scratch::dir("mod-share-outside");
    std::fs::write(outside.join("secret"), "not the mod's").unwrap();
    for (label, at, to) in [
        ("file-link", "fallback/t/secret", outside.join("secret")),
        ("dir-link", "fallback/u", outside.to_path_buf()),
    ] {
        let dir = folder(label, "MIT");
        std::os::unix::fs::symlink(to, dir.join(at)).unwrap();
        let module = Mod::open(&dir).unwrap();
        assert_eq!(
            package(&module, Limits::LAN),
            Err(NotShareable::Unreadable),
            "{label}"
        );
    }
}

#[test]
fn a_mod_without_a_licence_or_the_built_in_one_is_not_packed() {
    let dir = folder("unlicensed", "");
    let module = Mod::open(&dir).unwrap();
    assert_eq!(package(&module, Limits::LAN), Err(NotShareable::Licence));
    let extras = crate::extras::builtin().unwrap();
    assert_eq!(not_shareable(&extras), Some(NotShareable::BuiltIn));
}

#[test]
fn a_texture_pack_is_not_packed() {
    let dir = oag_testdata::scratch::dir("mod-share-pack");
    std::fs::write(
        dir.join("textures.ini"),
        "[options]\nversion = 1\n[games]\nUCES00465 = textures.ini\n[hashes]\n",
    )
    .unwrap();
    let module = Mod::open(&dir).unwrap();
    assert!(module.manifest.texture_pack.is_some());
    assert_eq!(not_shareable(&module), Some(NotShareable::TexturePack));
}

#[test]
fn a_mod_over_the_limit_is_not_packed() {
    let dir = folder("large", "MIT");
    let module = Mod::open(&dir).unwrap();
    let small = Limits {
        unpacked: 16,
        ..Limits::LAN
    };
    assert_eq!(package(&module, small), Err(NotShareable::TooLarge));
}
