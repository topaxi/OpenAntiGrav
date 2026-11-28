//! Builds FFmpeg from its unmodified release tarball and the C shim over it.
//!
//! Does nothing without the `libavcodec` feature, so a default build needs no
//! C toolchain for this crate (`docs/formats/atrac3plus.md`, "libavcodec in
//! process").

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(feature = "libavcodec")]
    ffmpeg::build();
}

#[cfg(feature = "libavcodec")]
mod ffmpeg {
    use std::env;
    use std::fmt::Write as _;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use sha2::{Digest, Sha256};

    const VERSION: &str = "9.1";
    const URL: &str = "https://ffmpeg.org/releases/ffmpeg-9.1.tar.xz";
    /// SHA-256 of that tarball; its detached signature verified against the
    /// FFmpeg release key `FCF986EA15E6E293A5644F10B4322F04D67658D8`.
    const SHA256: &str = "1a4d394ae63d190a526cd052eb4415c156b5c5e2df37efab41a7de0b8fde2433";

    /// LGPL configuration: `--enable-gpl`, `--enable-nonfree` and
    /// `--enable-version3` are never passed, and `--disable-autodetect` keeps
    /// the host's libraries out.
    const CONFIGURE: &[&str] = &[
        "--disable-everything",
        "--disable-programs",
        "--disable-doc",
        "--disable-network",
        "--disable-autodetect",
        "--disable-avformat",
        "--disable-avfilter",
        "--disable-avdevice",
        "--disable-swscale",
        "--disable-swresample",
        "--disable-debug",
        "--enable-static",
        "--disable-shared",
        "--enable-pic",
    ];

    fn var(name: &str) -> String {
        env::var(name).unwrap_or_else(|_| panic!("cargo did not set {name}"))
    }

    pub fn build() {
        for name in [
            "OAG_FFMPEG_TARBALL",
            "OAG_NASM",
            "OAG_AVCODEC_DECODERS",
            "OAG_AVCODEC_CFLAGS",
        ] {
            println!("cargo:rerun-if-env-changed={name}");
        }
        println!("cargo:rerun-if-changed=shim/oag_av.c");

        let out = PathBuf::from(var("OUT_DIR"));
        let source = unpack(&out);
        let work = out.join("ffmpeg-build");
        let dist = work.join("dist");
        let tmp = out.join("tmp");
        let _ = std::fs::remove_dir_all(&work);
        std::fs::create_dir_all(&work).expect("creating the build directory");
        std::fs::create_dir_all(&tmp).expect("creating the temporary directory");

        // `atrac3p` is the trial's decoder; `OAG_AVCODEC_DECODERS` adds more to
        // measure their size cost.
        let mut decoders = vec!["atrac3p".to_string()];
        if env::var_os("CARGO_FEATURE_STRETCH").is_some() {
            decoders.extend(["h264", "binkaudio_dct", "binkaudio_rdft"].map(String::from));
        }
        if let Ok(more) = env::var("OAG_AVCODEC_DECODERS") {
            decoders.extend(more.split(',').filter(|d| !d.is_empty()).map(String::from));
        }

        let mut configure = Command::new(source.join("configure"));
        configure
            .current_dir(&work)
            // configure's probe files; `/tmp` may be a small tmpfs.
            .env("TMPDIR", &tmp)
            .arg(format!("--prefix={}", dist.display()))
            .args(CONFIGURE)
            .arg(format!("--enable-decoder={}", decoders.join(",")));
        target_args(&mut configure);
        // For measuring what a compiler flag changes in the PCM.
        if let Ok(flags) = env::var("OAG_AVCODEC_CFLAGS") {
            configure.arg(format!("--extra-cflags={flags}"));
        }
        run(&mut configure, "configure");

        let jobs = env::var("NUM_JOBS").unwrap_or_else(|_| "4".into());
        run(
            Command::new("make")
                .current_dir(&work)
                .env("TMPDIR", &tmp)
                .arg(format!("-j{jobs}"))
                .arg("install"),
            "make install",
        );

        // The shim is compiled first: static libraries resolve left to right.
        cc::Build::new()
            .file("shim/oag_av.c")
            .include(dist.join("include"))
            .warnings(true)
            .compile("oag_av_shim");
        println!(
            "cargo:rustc-link-search=native={}",
            dist.join("lib").display()
        );
        println!("cargo:rustc-link-lib=static=avcodec");
        println!("cargo:rustc-link-lib=static=avutil");
        for lib in system_libs(&work) {
            println!("cargo:rustc-link-lib={lib}");
        }
    }

    /// The `-l` libraries FFmpeg's own configure says its two archives need.
    fn system_libs(work: &Path) -> Vec<String> {
        let mak = std::fs::read_to_string(work.join("ffbuild/config.mak")).expect("config.mak");
        let android = var("CARGO_CFG_TARGET_OS") == "android";
        let mut libs = Vec::new();
        for line in mak.lines() {
            let Some(rest) = line
                .strip_prefix("EXTRALIBS-avcodec=")
                .or_else(|| line.strip_prefix("EXTRALIBS-avutil="))
            else {
                continue;
            };
            for word in rest.split_whitespace() {
                let name = match word.strip_prefix("-l") {
                    Some(name) => name,
                    // Bionic has pthreads inside libc.
                    None if word == "-pthread" && !android => "pthread",
                    None => continue,
                };
                if !libs.iter().any(|l| l == name) {
                    libs.push(name.to_string());
                }
            }
        }
        libs
    }

    fn target_args(configure: &mut Command) {
        let arch = var("CARGO_CFG_TARGET_ARCH");
        let os = var("CARGO_CFG_TARGET_OS");
        let env_abi = var("CARGO_CFG_TARGET_ENV");
        let cross = var("TARGET") != var("HOST");

        match (os.as_str(), env_abi.as_str()) {
            ("linux" | "android", _) | ("windows", "gnu") => {}
            _ => panic!(
                "oag-avcodec's trial build covers Linux, Android and Windows (MinGW); not {}",
                var("TARGET")
            ),
        }

        if arch == "x86_64" {
            match nasm() {
                Some(nasm) => {
                    configure.arg(format!("--x86asmexe={nasm}"));
                }
                None => {
                    println!(
                        "cargo:warning=no nasm found (set OAG_NASM): building FFmpeg without \
                         x86 assembly, whose PCM can differ from an assembled ffmpeg's"
                    );
                    configure.arg("--disable-x86asm");
                }
            }
        }

        if !cross {
            return;
        }
        let compiler = cc::Build::new().get_compiler();
        let archiver = cc::Build::new().get_archiver();
        let archiver = PathBuf::from(archiver.get_program());
        let mut target_flags = String::new();
        for arg in compiler.args() {
            let arg = arg.to_string_lossy();
            if arg.starts_with("--target=") {
                let _ = write!(target_flags, "{arg} ");
            }
        }
        configure
            .arg("--enable-cross-compile")
            .arg(format!("--arch={arch}"))
            .arg(format!(
                "--target-os={}",
                if os == "windows" { "mingw32" } else { &os }
            ))
            .arg(format!("--cc={}", compiler.path().display()))
            .arg(format!("--ar={}", archiver.display()));
        // The NDK's binutils sit beside its archiver as `llvm-*`.
        for (flag, tool) in [
            ("--nm", "llvm-nm"),
            ("--ranlib", "llvm-ranlib"),
            ("--strip", "llvm-strip"),
        ] {
            let path = archiver.with_file_name(tool);
            if path.exists() {
                configure.arg(format!("{flag}={}", path.display()));
            }
        }
        if !target_flags.is_empty() {
            configure
                .arg(format!("--extra-cflags={}", target_flags.trim()))
                .arg(format!("--extra-ldflags={}", target_flags.trim()));
        }
    }

    fn nasm() -> Option<String> {
        let name = env::var("OAG_NASM").unwrap_or_else(|_| "nasm".into());
        Command::new(&name)
            .arg("-v")
            .output()
            .is_ok_and(|o| o.status.success())
            .then_some(name)
    }

    /// The unpacked source tree, from `OAG_FFMPEG_TARBALL` or downloaded with
    /// `curl`, and in both cases only after its hash matches.
    fn unpack(out: &Path) -> PathBuf {
        let tarball = match env::var_os("OAG_FFMPEG_TARBALL") {
            Some(path) => PathBuf::from(path),
            None => {
                let path = out.join(format!("ffmpeg-{VERSION}.tar.xz"));
                if !path.exists() {
                    run(
                        Command::new("curl")
                            .args([
                                "--fail",
                                "--silent",
                                "--show-error",
                                "--location",
                                "--output",
                            ])
                            .arg(&path)
                            .arg(URL),
                        "curl",
                    );
                }
                path
            }
        };
        let bytes = std::fs::read(&tarball)
            .unwrap_or_else(|e| panic!("reading {}: {e}", tarball.display()));
        let digest = Sha256::digest(&bytes)
            .iter()
            .fold(String::new(), |mut hex, byte| {
                let _ = write!(hex, "{byte:02x}");
                hex
            });
        assert_eq!(
            digest,
            SHA256,
            "{} is not the pinned FFmpeg {VERSION} tarball",
            tarball.display()
        );

        // A fresh directory, so nothing but the tarball's content is built.
        let into = out.join("ffmpeg-source");
        let _ = std::fs::remove_dir_all(&into);
        std::fs::create_dir_all(&into).expect("creating the source directory");
        run(
            Command::new("tar")
                .arg("-xJf")
                .arg(&tarball)
                .arg("-C")
                .arg(&into),
            "tar",
        );
        into.join(format!("ffmpeg-{VERSION}"))
    }

    fn run(command: &mut Command, what: &str) {
        let output = command
            .output()
            .unwrap_or_else(|e| panic!("running {what}: {e}"));
        assert!(
            output.status.success(),
            "{what} failed ({}):\n{}\n{}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
