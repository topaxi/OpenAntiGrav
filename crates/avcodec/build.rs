//! Builds FFmpeg from its unmodified release tarball and the C shim over it.
//!
//! Does nothing without the `libavcodec` feature, so a default build needs no
//! C toolchain for this crate (`docs/formats/atrac3plus.md`, "libavcodec in
//! process").

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(feature = "libavcodec")]
    ffmpeg::build();
    // The browser's decoder module is built apart (`scripts/build-web-avcodec.sh`).
    #[cfg(feature = "web")]
    if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("wasm32") {
        println!("cargo:linked=1");
        println!("cargo:rustc-env=OAG_AVCODEC_X86ASM=0");
    }
}

#[cfg(feature = "libavcodec")]
#[path = "build/cache_key.rs"]
mod cache_key;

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
        // `libavutil/aarch64/crc.S` carries a GPL header; all of its code is
        // under these two extensions, which only speed up a checksum.
        "--disable-arm-crc",
        "--disable-pmull",
        "--enable-static",
        "--disable-shared",
        "--enable-pic",
    ];

    /// Every decoder the game opens, by configure's names: ATRAC3+, Bink audio,
    /// and the pictures of `.PMF` and 2048's `.mp4` (H.264), the PS2's `.PSS`
    /// (MPEG-2) and `.IPF` (IPU), and HD's `.bik`. `src/lib.rs`'s test opens each.
    const DECODERS: &[&str] = &[
        "atrac3p",
        "binkaudio_dct",
        "binkaudio_rdft",
        "h264",
        "mpeg2video",
        "ipu",
        "bink",
    ];

    fn var(name: &str) -> String {
        env::var(name).unwrap_or_else(|_| panic!("cargo did not set {name}"))
    }

    pub fn build() {
        for name in [
            "OAG_FFMPEG_TARBALL",
            "OAG_FFMPEG_SOURCE_DIR",
            "OAG_FFMPEG_CACHE_DIR",
            "OAG_NASM",
            "OAG_SH",
            "OAG_AVCODEC_DECODERS",
            "OAG_AVCODEC_CFLAGS",
        ] {
            println!("cargo:rerun-if-env-changed={name}");
        }
        // What picks the compiler FFmpeg is configured with.
        let target = var("TARGET");
        let compiler_variables = [
            "CC".to_string(),
            "HOST_CC".to_string(),
            "TARGET_CC".to_string(),
            format!("CC_{target}"),
            format!("CC_{}", target.replace('-', "_")),
        ];
        for name in compiler_variables {
            println!("cargo:rerun-if-env-changed={name}");
        }
        println!("cargo:rerun-if-changed=build/cache_key.rs");
        println!("cargo:rerun-if-changed=shim/oag_av.c");
        require_windows_tools();

        let out = PathBuf::from(var("OUT_DIR"));
        let tmp = out.join("tmp");
        std::fs::create_dir_all(&tmp).expect("creating the temporary directory");
        let (arguments, assembly) = configure_arguments();
        println!("cargo:rustc-env=OAG_AVCODEC_X86ASM={}", u8::from(assembly));
        // `DEP_OAG_AVCODEC_FFMPEG_LINKED` for a dependent's build script, which
        // sets its `cfg(oag_libavcodec)` from it rather than from a target list.
        println!("cargo:linked=1");

        let dist = match env::var_os("OAG_FFMPEG_CACHE_DIR") {
            Some(cache) => cached(Path::new(&cache), &out, &tmp, &arguments),
            None => {
                let dist = out.join("ffmpeg-build").join("dist");
                compile(&out, &tmp, &dist, &arguments);
                dist
            }
        };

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
        for lib in system_libs(&dist) {
            println!("cargo:rustc-link-lib={lib}");
        }
    }

    /// Configures and builds FFmpeg into `dist`, which also receives the
    /// `config.mak` that [`system_libs`] reads.
    fn compile(out: &Path, tmp: &Path, dist: &Path, arguments: &[String]) {
        let source = source_tree(out);
        let work = out.join("ffmpeg-build").join("work");
        let _ = std::fs::remove_dir_all(&work);
        let _ = std::fs::remove_dir_all(dist);
        std::fs::create_dir_all(&work).expect("creating the build directory");

        run(
            configure_command(&source)
                .current_dir(&work)
                // configure's probe files; `/tmp` may be a small tmpfs.
                .env("TMPDIR", tmp)
                .arg(format!("--prefix={}", for_shell(dist)))
                .args(arguments),
            "configure",
        );
        let jobs = env::var("NUM_JOBS").unwrap_or_else(|_| "4".into());
        let mut make = Command::new("make");
        if var("CARGO_CFG_TARGET_ENV") == "msvc" {
            // configure only knows Microsoft's own `lib.exe` by its banner.
            make.args(["ARFLAGS=-nologo", "AR_O=-out:$@"]);
        }
        run(
            make.current_dir(&work)
                .env("TMPDIR", tmp)
                .arg(format!("-j{jobs}"))
                .arg("install"),
            "make install",
        );
        refuse_gpl(&source, &work);
        std::fs::copy(work.join("ffbuild/config.mak"), dist.join("config.mak"))
            .expect("copying config.mak");
    }

    /// The shell a Windows host runs `configure` with.
    fn windows_shell() -> String {
        env::var("OAG_SH").unwrap_or_else(|_| "sh".into())
    }

    /// FFmpeg's `configure`, a POSIX shell script: run directly where the host
    /// runs it, and through `sh` (or `OAG_SH`) on a Windows host.
    fn configure_command(source: &Path) -> Command {
        if !var("HOST").contains("windows") {
            return Command::new(source.join("configure"));
        }
        let mut command = Command::new(windows_shell());
        command.arg(for_shell(&source.join("configure")));
        command
    }

    /// On a Windows host, fails before anything is fetched when the POSIX tools
    /// FFmpeg's build needs are missing, and says what to install
    /// (`docs/overview/developing.md`, "Building on Windows").
    fn require_windows_tools() {
        if !var("HOST").contains("windows") {
            return;
        }
        let shell = windows_shell();
        let probes: [(&str, &[&str]); 2] = [(&shell, &["-c", "exit 0"]), ("make", &["--version"])];
        let missing: Vec<&str> = probes
            .into_iter()
            .filter(|(tool, arguments)| {
                let ran = Command::new(tool).args(*arguments).output();
                !ran.is_ok_and(|out| out.status.success())
            })
            .map(|(tool, _)| tool)
            .collect();
        assert!(
            missing.is_empty(),
            "oag-avcodec builds FFmpeg's libavcodec, whose configure is a POSIX shell script: \
             {missing:?} not found. Install MSYS2 (https://www.msys2.org), run `pacman -S make` \
             in it, put C:\\msys64\\usr\\bin on PATH, install NASM (https://nasm.us), and build \
             from a Visual Studio developer prompt. `OAG_SH` names the shell if it is not `sh`. \
             Cross-building from Linux with cargo-xwin needs none of this."
        );
    }

    /// A path as the shell and `make` read it: forward slashes.
    fn for_shell(path: &Path) -> String {
        path.display().to_string().replace('\\', "/")
    }

    /// [`compile`] behind a directory that outlives the target directory
    /// (CI caches it). The key covers the pinned tarball, the target, the
    /// compiler and its version, and every configure argument, so a different
    /// build never answers for this one.
    fn cached(cache: &Path, out: &Path, tmp: &Path, arguments: &[String]) -> PathBuf {
        // Never cached for a user-supplied source tree, whose content the key
        // cannot see.
        if env::var_os("OAG_FFMPEG_SOURCE_DIR").is_some() {
            let dist = out.join("ffmpeg-build").join("dist");
            compile(out, tmp, &dist, arguments);
            return dist;
        }
        let described = super::cache_key::describe(SHA256, &var("TARGET"), arguments);
        let key = hex(&Sha256::digest(described.as_bytes()));
        let entry = cache.join(format!("ffmpeg-{VERSION}-{}", &key[..16]));
        if entry.join("config.mak").is_file() {
            return entry;
        }
        // Built beside the entry and renamed, so an interrupted build is not
        // taken for a finished one.
        let building = cache.join(format!(
            "ffmpeg-{VERSION}-{}.tmp{}",
            &key[..16],
            std::process::id()
        ));
        std::fs::create_dir_all(cache).expect("creating the cache directory");
        compile(out, tmp, &building, arguments);
        let _ = std::fs::remove_dir_all(&entry);
        std::fs::rename(&building, &entry).expect("moving the build into the cache");
        entry
    }

    /// Fails the build if a source that was compiled says GPL in its header:
    /// the link is LGPL, and `--disable-everything` is not a licence check. The
    /// one known such file is empty under `--disable-arm-crc --disable-pmull`.
    fn refuse_gpl(source: &Path, work: &Path) {
        let config = std::fs::read_to_string(work.join("config.h")).expect("config.h");
        let crc_empty = ["HAVE_ARM_CRC", "HAVE_PMULL"]
            .iter()
            .all(|name| config.contains(&format!("#define {name} 0\n")));
        let mut pending = vec![work.to_path_buf()];
        while let Some(dir) = pending.pop() {
            for entry in std::fs::read_dir(&dir).expect("reading the build directory") {
                let path = entry.expect("a build directory entry").path();
                // `src` links to the source tree itself.
                if path.is_dir() && !path.is_symlink() {
                    pending.push(path);
                    continue;
                }
                if path.extension().is_none_or(|e| e != "o") {
                    continue;
                }
                let object = path.strip_prefix(work).expect("under the build directory");
                for extension in ["c", "S", "asm"] {
                    let file = source.join(object.with_extension(extension));
                    let Ok(text) = std::fs::read(&file) else {
                        continue;
                    };
                    let head = String::from_utf8_lossy(&text[..text.len().min(4000)]);
                    let known = crc_empty && object == Path::new("libavutil/aarch64/crc.o");
                    assert!(
                        known || !head.contains("GNU General Public"),
                        "{} is compiled into FFmpeg and its header says GPL",
                        file.display()
                    );
                }
            }
        }
    }

    /// Every configure argument but `--prefix`, and whether x86 assembly is in
    /// (always `true` off x86-64, where the assembler is the compiler's).
    fn configure_arguments() -> (Vec<String>, bool) {
        let mut decoders: Vec<String> = DECODERS.iter().map(|d| (*d).to_string()).collect();
        if let Ok(more) = env::var("OAG_AVCODEC_DECODERS") {
            decoders.extend(more.split(',').filter(|d| !d.is_empty()).map(String::from));
        }

        let mut arguments: Vec<String> = CONFIGURE.iter().map(|a| (*a).to_string()).collect();
        arguments.push(format!("--enable-decoder={}", decoders.join(",")));
        let assembly = target_args(&mut arguments);
        // For measuring what a compiler flag changes in the PCM.
        if let Ok(flags) = env::var("OAG_AVCODEC_CFLAGS") {
            arguments.push(format!("--extra-cflags={flags}"));
        }
        (arguments, assembly)
    }

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().fold(String::new(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
    }

    /// The `-l` libraries FFmpeg's own configure says its two archives need.
    fn system_libs(dist: &Path) -> Vec<String> {
        let mak = std::fs::read_to_string(dist.join("config.mak")).expect("config.mak");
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
                    None if word.ends_with(".lib") => word.trim_end_matches(".lib"),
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

    /// Adds the target-specific arguments; `false` when an x86-64 build has no
    /// assembly.
    fn target_args(arguments: &mut Vec<String>) -> bool {
        let arch = var("CARGO_CFG_TARGET_ARCH");
        let os = var("CARGO_CFG_TARGET_OS");
        let env_abi = var("CARGO_CFG_TARGET_ENV");
        let cross = var("TARGET") != var("HOST");

        match (os.as_str(), env_abi.as_str()) {
            ("linux" | "android" | "ios" | "macos", _) | ("windows", "gnu" | "msvc") => {}
            _ => panic!(
                "oag-avcodec builds for Linux, Android, iOS, macOS and Windows; not {}",
                var("TARGET")
            ),
        }

        let mut assembly = true;
        if arch == "x86_64" {
            match nasm() {
                Some(nasm) => arguments.push(format!("--x86asmexe={nasm}")),
                None => {
                    println!(
                        "cargo:warning=no nasm found (install it, or set OAG_NASM): building \
                         FFmpeg without x86 assembly, whose PCM differs from an assembled \
                         ffmpeg's by 1 LSB"
                    );
                    arguments.push("--disable-x86asm".to_string());
                    assembly = false;
                }
            }
        }

        if os == "ios" || os == "macos" {
            // The SDK, the deployment target and the architecture are in the
            // compiler flags `cc` works out, so all of them go to FFmpeg.
            let compiler = cc::Build::new().get_compiler();
            let flags: Vec<String> = compiler
                .args()
                .iter()
                .map(|a| a.to_string_lossy().into_owned())
                .collect();
            if cross {
                arguments.push("--enable-cross-compile".to_string());
            }
            arguments.extend([
                format!("--arch={arch}"),
                "--target-os=darwin".to_string(),
                format!("--cc={}", compiler.path().display()),
                format!("--extra-cflags={}", flags.join(" ")),
                format!("--extra-ldflags={}", flags.join(" ")),
            ]);
            return assembly;
        }
        if env_abi == "msvc" {
            arguments.extend([
                "--toolchain=msvc".to_string(),
                format!("--arch={arch}"),
                "--target-os=win64".to_string(),
            ]);
            // `clang-cl`, `lld-link` and `llvm-lib`, as `cargo xwin` sets them
            // up. A native build takes `--toolchain=msvc`'s own `cl` and `lib`
            // from the developer prompt's environment.
            if cross {
                let compiler = cc::Build::new().get_compiler();
                let flags: Vec<String> = compiler
                    .args()
                    .iter()
                    .map(|a| a.to_string_lossy().into_owned())
                    .collect();
                arguments.extend([
                    "--enable-cross-compile".to_string(),
                    format!("--cc={}", compiler.path().display()),
                    "--ld=lld-link".to_string(),
                    "--ar=llvm-lib".to_string(),
                    "--nm=llvm-nm".to_string(),
                    format!("--extra-cflags={}", flags.join(" ")),
                ]);
            }
            return assembly;
        }
        let compiler = cc::Build::new().get_compiler();
        if !cross {
            // configure never reads `CC`: left alone it takes `gcc`, whatever
            // built the shim and whatever the cache key names.
            arguments.push(format!("--cc={}", for_shell(compiler.path())));
            return assembly;
        }
        let archiver = cc::Build::new().get_archiver();
        let archiver = PathBuf::from(archiver.get_program());
        let mut target_flags = String::new();
        for arg in compiler.args() {
            let arg = arg.to_string_lossy();
            if arg.starts_with("--target=") {
                let _ = write!(target_flags, "{arg} ");
            }
        }
        arguments.extend([
            "--enable-cross-compile".to_string(),
            format!("--arch={arch}"),
            format!(
                "--target-os={}",
                if os == "windows" { "mingw32" } else { &os }
            ),
            format!("--cc={}", compiler.path().display()),
            format!("--ar={}", archiver.display()),
        ]);
        // The NDK's binutils sit beside its archiver as `llvm-*`.
        for (flag, tool) in [
            ("--nm", "llvm-nm"),
            ("--ranlib", "llvm-ranlib"),
            ("--strip", "llvm-strip"),
        ] {
            let path = archiver.with_file_name(tool);
            if path.exists() {
                arguments.push(format!("{flag}={}", path.display()));
            }
        }
        if !target_flags.is_empty() {
            arguments.push(format!("--extra-cflags={}", target_flags.trim()));
            arguments.push(format!("--extra-ldflags={}", target_flags.trim()));
        }
        assembly
    }

    fn nasm() -> Option<String> {
        let name = env::var("OAG_NASM").unwrap_or_else(|_| "nasm".into());
        Command::new(&name)
            .arg("-v")
            .output()
            .is_ok_and(|o| o.status.success())
            .then_some(name)
    }

    /// The source tree to build: `OAG_FFMPEG_SOURCE_DIR` unchecked (how a
    /// player relinks the game against a modified FFmpeg, which the LGPL
    /// gives them), else the pinned release.
    fn source_tree(out: &Path) -> PathBuf {
        match env::var_os("OAG_FFMPEG_SOURCE_DIR") {
            Some(dir) => {
                let dir = PathBuf::from(dir);
                println!("cargo:rerun-if-changed={}", dir.display());
                println!(
                    "cargo:warning=building the FFmpeg source in {}, which is not the pinned \
                     release",
                    dir.display()
                );
                dir
            }
            None => unpack(out),
        }
    }

    /// The unpacked release, from `OAG_FFMPEG_TARBALL` or downloaded with
    /// `curl`, and in both cases only after its hash matches.
    fn unpack(out: &Path) -> PathBuf {
        let tarball = match env::var_os("OAG_FFMPEG_TARBALL") {
            Some(path) => PathBuf::from(path),
            None => download(out),
        };
        assert!(
            is_pinned(&tarball),
            "{} is not the pinned FFmpeg {VERSION} tarball",
            tarball.display()
        );

        // A fresh directory, so nothing but the tarball's content is built.
        let into = out.join("ffmpeg-source");
        let _ = std::fs::remove_dir_all(&into);
        std::fs::create_dir_all(&into).expect("creating the source directory");
        // Not the tarball's owner: unpacked as root in a rootless container,
        // that leaves files its host user cannot delete.
        run(
            Command::new("tar")
                .arg("--no-same-owner")
                .arg("-xJf")
                .arg(&tarball)
                .arg("-C")
                .arg(&into),
            "tar",
        );
        into.join(format!("ffmpeg-{VERSION}"))
    }

    fn is_pinned(tarball: &Path) -> bool {
        let bytes =
            std::fs::read(tarball).unwrap_or_else(|e| panic!("reading {}: {e}", tarball.display()));
        hex(&Sha256::digest(&bytes)) == SHA256
    }

    /// The release, fetched with `curl` unless a whole copy is already there.
    /// Fetched beside its name and renamed once its hash matches: a build
    /// killed mid-download (an editor's `cargo check`, say) leaves no half
    /// file to be refused on every later run.
    fn download(out: &Path) -> PathBuf {
        let path = out.join(format!("ffmpeg-{VERSION}.tar.xz"));
        if path.exists() && is_pinned(&path) {
            return path;
        }
        let part = out.join(format!("ffmpeg-{VERSION}.tar.xz.part"));
        run(
            Command::new("curl")
                .args([
                    "--fail",
                    "--silent",
                    "--show-error",
                    "--location",
                    "--retry",
                    "3",
                    "--output",
                ])
                .arg(&part)
                .arg(URL),
            "curl",
        );
        assert!(
            is_pinned(&part),
            "{URL} did not give the pinned FFmpeg {VERSION} tarball"
        );
        std::fs::rename(&part, &path).expect("naming the downloaded tarball");
        path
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
