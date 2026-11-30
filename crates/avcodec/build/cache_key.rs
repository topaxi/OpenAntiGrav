//! What names a cached FFmpeg build. `build.rs` and `tests/cache_key.rs` each
//! include this file (`docs/formats/atrac3plus.md`, "libavcodec in process").

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::UNIX_EPOCH;

/// Everything a cached build is named by: the pinned tarball, the target, the
/// compiler configure runs with what it says of itself, and every configure
/// argument.
pub fn describe(tarball_sha256: &str, target: &str, arguments: &[String]) -> String {
    let compiler = configure_compiler(arguments);
    let mut described = format!(
        "{tarball_sha256}\n{target}\n{}\n{}\n",
        compiler.display(),
        identity(&compiler)
    );
    for argument in arguments {
        described.push_str(argument);
        described.push('\n');
    }
    described
}

/// The compiler configure runs: its `--cc`, which every build passes but a
/// native MSVC one, left to `--toolchain=msvc`'s own `cl.exe`.
fn configure_compiler(arguments: &[String]) -> PathBuf {
    arguments
        .iter()
        .find_map(|a| a.strip_prefix("--cc="))
        .map_or_else(|| PathBuf::from("cl.exe"), PathBuf::from)
}

/// What the compiler says of itself, so an upgrade at the same path is seen:
/// its `--version` output, or `cl`'s banner (it has no such switch), or else
/// the file's size and modification time.
fn identity(compiler: &Path) -> String {
    let microsoft = compiler
        .file_stem()
        .is_some_and(|stem| stem.eq_ignore_ascii_case("cl"));
    let mut command = Command::new(compiler);
    if !microsoft {
        command.arg("--version");
    }
    // GCC translates part of its notice, which would key by the user's locale.
    let said = command
        .env("LC_ALL", "C")
        .output()
        .ok()
        .filter(|out| microsoft || out.status.success())
        .map(|out| [out.stdout, out.stderr].concat())
        .filter(|said| !said.is_empty());
    match said {
        Some(said) => String::from_utf8_lossy(&said).into_owned(),
        None => file_identity(compiler),
    }
}

fn file_identity(compiler: &Path) -> String {
    let file = if compiler.components().count() > 1 {
        Some(compiler.to_path_buf())
    } else {
        std::env::var_os("PATH").and_then(|path| {
            std::env::split_paths(&path)
                .map(|dir| dir.join(compiler))
                .find(|file| file.is_file())
        })
    };
    let Some((file, metadata)) = file.and_then(|f| f.metadata().ok().map(|m| (f, m))) else {
        return "no version and no file".into();
    };
    let modified = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok());
    format!("{} {} {modified:?}", file.display(), metadata.len())
}
