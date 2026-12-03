//! Compiles the WESL under `shaders/` to plain WGSL, validated with `naga`, so a bad shader
//! fails the build. The build's commit hash and version suffix come from `oag-net`'s build
//! script (`oag_net::BUILD_VERSION`).

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

fn main() {
    // `cfg(oag_libavcodec)` where `Cargo.toml` links `oag-avcodec` (ADR-0101): its build
    // script says so, so the target list lives in `Cargo.toml` alone.
    println!("cargo::rustc-check-cfg=cfg(oag_libavcodec)");
    if std::env::var_os("DEP_OAG_AVCODEC_FFMPEG_LINKED").is_some() {
        println!("cargo::rustc-cfg=oag_libavcodec");
    }
    // Windows gives a main thread 1 MiB where Linux and macOS give 8, and the MSVC build overflowed
    // it on its first frame (the reporter's exe ran once its header said 8 MiB). The MinGW build
    // under wine did not, so only MSVC needs asking.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/STACK:8388608");
    }
    // The renderer's own shaders are WESL under `shaders/`. The screen-filter
    // presets under `assets/` are bodies compiled after `oag-post`'s prelude,
    // so they are not modules alone and stay plain WGSL.
    oag_shader_check::link_each("shaders", &["backdrop", "scene", "ui", "video"]);
    oag_shader_check::check_dir("src", &[]);
    shader_digest();
}

/// `OAG_SHADER_DIGEST`: a hash over every crate's `.wesl` and `.wgsl` files and the pinned
/// wgpu and naga, which the persisted pipeline cache is keyed on (`src/pipeline_cache.rs`).
fn shader_digest() {
    let crates = Path::new("..");
    let mut files = Vec::new();
    for directory in std::fs::read_dir(crates).expect("the crates directory") {
        let directory = directory.expect("a crate").path();
        let shaders = directory.join("shaders");
        if shaders.is_dir() {
            // For a shader added later.
            println!("cargo::rerun-if-changed={}", shaders.display());
            shader_files(&shaders, &mut files);
        }
        shader_files(&directory.join("src"), &mut files);
    }
    files.sort();
    let mut hasher = DefaultHasher::new();
    for file in &files {
        println!("cargo::rerun-if-changed={}", file.display());
        file.strip_prefix(crates)
            .expect("under crates")
            .hash(&mut hasher);
        std::fs::read(file).expect("a shader").hash(&mut hasher);
    }
    println!("cargo::rerun-if-changed=../../Cargo.toml");
    let manifest = std::fs::read_to_string("../../Cargo.toml").expect("the workspace manifest");
    for line in manifest.lines() {
        if line.starts_with("wgpu =") || line.starts_with("naga =") {
            line.hash(&mut hasher);
        }
    }
    println!("cargo::rustc-env=OAG_SHADER_DIGEST={}", hasher.finish());
}

fn shader_files(directory: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    for entry in entries {
        let path = entry.expect("a directory entry").path();
        if path.is_dir() {
            shader_files(&path, found);
        } else if path
            .extension()
            .is_some_and(|extension| extension == "wesl" || extension == "wgsl")
        {
            found.push(path);
        }
    }
}
