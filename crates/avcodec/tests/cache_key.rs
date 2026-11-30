//! The FFmpeg cache key `build.rs` names a build by, against stand-in compilers.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

#[path = "../build/cache_key.rs"]
mod build_script_key;

fn write_compiler(path: &Path, script: &str) {
    std::fs::write(path, format!("#!/bin/sh\n{script}\n")).expect("writing the compiler");
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
        .expect("making it executable");
}

fn key(compiler: &Path) -> String {
    build_script_key::describe(
        "tarball",
        "target",
        &[format!("--cc={}", compiler.display())],
    )
}

#[test]
fn a_compiler_upgraded_in_place_changes_the_key() {
    let dir = oag_testdata::scratch::dir("avcodec-cache-key-version");
    let compiler = dir.join("cc");

    write_compiler(&compiler, "echo 'stand-in cc 1.0'");
    let first = key(&compiler);
    assert_eq!(first, key(&compiler), "the same compiler, the same key");

    write_compiler(&compiler, "echo 'stand-in cc 1.1'");
    assert_ne!(first, key(&compiler), "a new version, a new key");
    // By what it said, not by the file's date.
    assert!(first.contains("stand-in cc 1.0"), "{first}");
}

#[test]
fn a_compiler_with_no_version_switch_is_named_by_its_file() {
    let dir = oag_testdata::scratch::dir("avcodec-cache-key-file");
    let compiler = dir.join("cc");

    write_compiler(&compiler, "exit 1");
    let first = key(&compiler);
    assert_eq!(first, key(&compiler));

    write_compiler(&compiler, "# a longer file\nexit 1");
    assert_ne!(first, key(&compiler));
}
