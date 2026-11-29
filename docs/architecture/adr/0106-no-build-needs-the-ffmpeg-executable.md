# ADR-0106: No build needs the `ffmpeg` executable

## Status

Accepted (2026-11-29). Supersedes
[ADR-0101](0101-libavcodec-decodes-every-disc-codec-in-process.md)'s decision 2 (which
targets link `libavcodec`) and decision 4 (the child stays as the fallback), and
[ADR-0105](0105-movies-decode-in-process-as-they-play.md)'s decision 3 (the pipe). The
rest of both stands. [ADR-0024](0024-in-process-codecs-and-ffmpeg-as-a-last-resort.md)'s
`ffmpeg` category is now empty.

## Context

`libavcodec` decodes every disc codec in process on Linux, Android, iOS and Windows
(MinGW). Two shipped builds did not link it, macOS and Windows with MSVC, so the game
kept everything the executable needs: a resolver, a pinned download with its prompt,
menu row, flag and settings table, a picture pipe and two audio fallbacks. On the linked
targets all of that was reached only by a decode `libavcodec` refused, and the ground
truths found no disc file it refuses.

## Decision

1. **Every native build links `libavcodec`**: Linux, Android, iOS, macOS, Windows with
   MinGW and with MSVC. The web build links none; that is a later change.
2. **macOS** is configured the way iOS is: `--target-os=darwin`, with the compiler flags
   `cc` works out.
3. **The shipped Windows build is cross-built on Linux** with `cargo-xwin` (`clang-cl`,
   `lld-link`, `llvm-lib`), not built on `windows-latest`. FFmpeg's `configure` is a shell
   script, and this route is the one that can be run and checked here. `cargo-xwin`
   downloads Microsoft's C runtime and Windows SDK under
   [Microsoft's license](https://go.microsoft.com/fwlink/?LinkId=2086102): its README says
   using it accepts that license. The workflow sets nothing for it: version 0.24.2 calls the
   `xwin` library (`src/compiler/clang_cl.rs`), not the `xwin` command that has an
   `--accept-license` switch. The workflow pins that version.
   A native Windows build runs `configure` through `sh` (`OAG_SH`) with `make`, and stops
   at once, naming what to install, when either is missing.
4. **The game runs and downloads no `ffmpeg`.** `oag-ffmpeg`, the download offer, its
   menu row, `--fetch-ffmpeg`, the `[ffmpeg]` settings table, the movie pipe and the
   ATRAC3+ and Bink audio fallbacks are deleted. The PS2 launcher card's backdrop frame
   decodes through `libavcodec` too.
5. **A refused decode is a logged `error`** and silence, or no picture. A picture that
   fails partway through a front-end movie logs the error and leaves the last picture up.
6. **The ground truths keep the executable as their reference.** It is a test tool, as
   `chdman` is; no shipped code spawns it.

## Consequences

- **There is no second decoder.** A stream `libavcodec` refuses is not heard or seen,
  where a system `ffmpeg` might have managed it. A mod that replaces a disc `.at3` entry
  with another codec in a RIFF is silent for the same reason.
- **A copy the game downloaded stays on disk** under `<cache dir>/oag/ffmpeg` (about
  280 MB unpacked) until the player deletes it. Nothing reads it.
- **Building the game needs a C toolchain, `make` and NASM everywhere**, and on Windows a
  POSIX shell or a Linux host.
- **The Windows exe is compiled by `clang-cl`, not `cl.exe`**, C and C++ dependencies
  included. `ctt-astcenc` needs `CXXFLAGS=-msse4.1 -mpopcnt` there, which applies to its
  SSE2 variant as well.
- **Not run on their own targets**: macOS (cross-compiled with `zig cc` only), a native
  Windows build, and the release jobs on GitHub.
